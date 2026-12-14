//! Static require-by-string diagnostics over the same instance names used by sync.
//! Parse literal config tables, never evaluate project code on the host.
use super::{check::Diagnostic, plan};
use full_moon::{
    ast::{
        Call, Expression, Field, FunctionArgs, FunctionCall, LastStmt, Prefix, Suffix,
        TableConstructor,
    },
    tokenizer::{TokenReference, TokenType},
    visitors::Visitor,
};
use std::collections::{HashMap, HashSet};
use std::path::Path;

fn literal(token: &TokenReference) -> Option<&str> {
    match token.token_type() {
        TokenType::StringLiteral { literal, .. } if !literal.contains('\\') => {
            Some(literal.as_str())
        }
        _ => None,
    }
}

fn field_pair(field: &Field) -> Option<(&str, &Expression)> {
    match field {
        Field::NameKey { key, value, .. } => match key.token_type() {
            TokenType::Identifier { identifier } => Some((identifier.as_str(), value)),
            _ => None,
        },
        Field::ExpressionKey { key, value, .. } => match key.as_ref() {
            Expression::String(s) => Some((literal(s)?, value)),
            _ => None,
        },
        _ => None,
    }
}

fn subtable<'a>(table: &'a TableConstructor, name: &str) -> Option<&'a TableConstructor> {
    table
        .fields()
        .iter()
        .filter_map(field_pair)
        .find_map(|(k, v)| match v {
            Expression::TableConstructor(t) if k == name => Some(t.as_ref()),
            _ => None,
        })
}

fn aliases(source: &str) -> Option<HashMap<String, String>> {
    let ast = full_moon::parse(source).ok()?;
    let LastStmt::Return(ret) = ast.nodes().last_stmt()? else {
        return None;
    };
    let Expression::TableConstructor(root) = ret.returns().iter().next()? else {
        return None;
    };
    let mut result = HashMap::new();
    if let Some(table) = subtable(root, "luau").and_then(|t| subtable(t, "aliases")) {
        for field in table.fields().iter() {
            let (k, v) = field_pair(field)?;
            let Expression::String(token) = v else {
                return None;
            };
            result.insert(k.to_ascii_lowercase(), literal(token)?.to_owned());
        }
    }
    Some(result)
}

#[derive(Default)]
struct Requires(Vec<(String, u32, u32)>);

impl Visitor for Requires {
    fn visit_function_call(&mut self, call: &FunctionCall) {
        let Prefix::Name(name) = call.prefix() else {
            return;
        };
        if !matches!(name.token_type(), TokenType::Identifier { identifier } if identifier.as_str() == "require")
        {
            return;
        }
        let Some(Suffix::Call(Call::AnonymousCall(args))) = call.suffixes().next() else {
            return;
        };
        let token = match args.as_ref() {
            FunctionArgs::String(token) => token,
            FunctionArgs::Parentheses { arguments, .. } if arguments.len() == 1 => {
                match arguments.iter().next() {
                    Some(Expression::String(token)) => token,
                    _ => return,
                }
            }
            _ => return,
        };
        if let Some(path) = literal(token).filter(|s| s.starts_with('@')) {
            let pos = token.token().start_position();
            self.0
                .push((path.to_owned(), pos.line() as u32, pos.character() as u32));
        }
    }
}

/// Work only in the logical tree. A path from a config never becomes a host file lookup.
fn instance_path(file: &str) -> Option<(Vec<String>, bool)> {
    let mut parts: Vec<_> = file.split('/').collect();
    let script = plan::class_from_file(parts.pop()?)?;
    let mut nodes: Vec<_> = parts.into_iter().map(plan::decode_name).collect();
    if !script.init {
        nodes.push(plan::decode_name(&script.stem));
    }
    Some((nodes, script.class_name == "ModuleScript"))
}

fn resolve(base: &[String], target: &str, suffix: &str) -> Option<Vec<String>> {
    if !target.starts_with("./") && !target.starts_with("../") && target != "." && target != ".." {
        return None;
    }
    let mut path = base.to_owned();
    for piece in target.split('/').chain(suffix.split('/')) {
        match piece {
            "" | "." => (),
            ".." => {
                path.pop()?;
            }
            name => path.push(name.to_owned()),
        }
    }
    Some(path)
}

pub async fn diagnose(
    dir: &Path,
    disk: &HashMap<String, String>,
    sources: &HashMap<String, String>,
) -> Vec<Diagnostic> {
    let mut modules = HashSet::new();
    let mut configs = HashMap::new();
    for file in disk.keys() {
        let Some((mut nodes, true)) = instance_path(file) else {
            continue;
        };
        modules.insert(nodes.clone());
        if nodes.last().is_some_and(|n| n == ".config") {
            nodes.pop();
            let text = match sources.get(file) {
                Some(t) => Some(t.clone()),
                None => tokio::fs::read_to_string(dir.join(file)).await.ok(),
            };
            configs.insert(nodes, (file, text.as_deref().and_then(aliases)));
        }
    }
    let mut diagnostics = Vec::new();
    if configs.is_empty() {
        return diagnostics;
    }
    for (file, source) in sources {
        if !source.contains("require") || !source.contains('@') {
            continue;
        }
        let Some((nodes, _)) = instance_path(file) else {
            continue;
        };
        let Ok(ast) = full_moon::parse(source) else {
            continue;
        };
        let mut calls = Requires::default();
        calls.visit_ast(&ast);
        for (request, line, col) in calls.0 {
            let (alias, suffix) = request[1..].split_once('/').unwrap_or((&request[1..], ""));
            let alias = alias.to_ascii_lowercase();
            for depth in (0..=nodes.len()).rev() {
                let base = &nodes[..depth];
                let Some((config, bindings)) = configs.get(base) else {
                    continue;
                };
                let Some(bindings) = bindings else { break };
                let Some(target) = bindings.get(&alias) else {
                    continue;
                };
                if let Some(path) = resolve(base, target, suffix)
                    && !modules.contains(&path)
                {
                    diagnostics.push(Diagnostic {
                        file: file.clone(),
                        line,
                        col,
                        end_col: col + request.len() as u32,
                        rule: "UnresolvedAlias".into(),
                        message: format!(
                            "{request} uses {config}; no synced ModuleScript at {}",
                            path.join("/")
                        ),
                        href: None,
                    });
                }
                break;
            }
        }
    }
    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn nearest_declaring_config_and_real_calls_only() {
        let config = |path: &str| {
            format!(r#"return {{ luau = {{ aliases = {{ ["Shared"] = "{path}" }} }} }}"#)
        };
        let files: HashMap<String, String> = [
            ("Root/%2Econfig.luau",config("./Outer")),
            ("Root/Sub/.config.luau",config("./Inner")),
            ("Root/Sub/Inner/Good/init.luau", "return {}".into()),
            ("Root/Sub/Main.server.luau", "-- require('@Shared/Comment')\nlocal example = \"require('@Shared/String')\"\nlocal good = require('@Shared/Good')\nlocal bad = require(\n'@Shared/Gone')".into())
        ].into_iter().map(|(f,s)|(f.into(),s)).collect();
        let found = diagnose(Path::new("."), &files, &files).await;
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].line, 5);
        assert!(found[0].message.contains("Root/Sub/.config.luau"));
        assert!(found[0].message.ends_with("Root/Sub/Inner/Gone"));
    }
}
