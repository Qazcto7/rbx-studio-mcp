# Changelog

What changed in each release, written for people using the server rather than for people reading the diff.

## Unreleased

Fixes for running Studio under Wine/Vinegar on Linux, found while using the server there day to day.

This fork is merged with upstream 1.4.0 (native Rust server) and **keeps the `animation` tool** (36 tools total), which upstream removed in 0.8.0: `read`, `build`, `preview`, `play` and `stop`, along with all Wine/Vinegar Linux reliability fixes ported into the Rust server (`server/src/`) and Luau plugin (`plugin/src/`).

### Fixed
- **Stale plugin on Linux.** `--install-plugin` now finds Studio's plugins folder under Vinegar (native and Flatpak) and Wine prefixes and installs into every one it finds, instead of exiting on Linux. `STUDIO_MCP_PLUGINS_DIR` overrides the search. `doctor` checks each folder against this package's build id and flags a stale or truncated file.
- The stale-plugin advice no longer says to click into the Studio window: that does not reload a plugin. It says to reinstall and quit Studio completely.
- `animation op="preview"` no longer times out on single-keyframe (zero-length) animations. `build` pads an animation whose keyframes are all at time 0 with a repeat of the last one 0.1s later (and says so), and `preview` does the same to a zero-length id it is handed.
- `input`: a `click` with `action="release"` used to press and then release the button; it now only releases. A press on a button that is already down (`duplicate button state`) is repaired instead of failing the step, and a tap is always released even if the relay is torn down mid-step.
- `execute_luau target="client"` with the new `settleSeconds` failed on every call: the variable was used without being declared. Fixed, and covered by a test that drives the client path.
- Bridge failover: `probeOwner` reused a keep-alive connection to a bridge that had just gone away and read the dead socket as "nobody home", so a takeover would sometimes not happen (the failover test failed about half the time). A refused or reset connection is now retried once; a timeout or an actual answer is judged as it stands.
- `FailoverBridge.close()` now waits for a takeover already in progress, so a bridge closed while promoting no longer ends up holding the port with nothing to close it.
- The panel's size-saving guard read an undeclared `unloading`, so it never guarded anything and a collapsing widget could overwrite the saved size. It is now declared and set when the plugin unloads.
- `doctor` compares installed plugins with the hash of the plugin sources, as `studio_status` does, instead of `build/plugin-build-id.txt`, which is stale after a pull that has not been rebuilt.
- `playtest`: a `play` whose start never returned left the plugin "pending" forever, so every later `play` was refused with ALREADY_RUNNING for a test that did not exist (and `list_studios` showed none). `stop` now clears a start that has been pending for 2+ minutes with Studio in edit mode, and the ALREADY_RUNNING error says how long it has been pending and whether to poll or `stop`. A launch that was cleared and returns late can no longer clear its replacement's state.
- `input`: a right (or middle) click was reported as "the client read no pointer event, so it did not register at all" even though it had been delivered and read. The watcher that reports where a click landed only listened for the left button and touch. It now reads every pointer button, and a plan that only releases buttons no longer gets the warning (a release produces nothing to read).
- Installing on a Vinegar prefix that redirects `Local AppData`: Vinegar writes `User Shell Folders\Local AppData` into the prefixes it creates, pointing Studio's `%LOCALAPPDATA%` at `~/.local/share/vinegar/appdata` (outside the prefix), so plugins are read from there and the folder inside the prefix is never used. The installer and `doctor` now read the prefix's `user.reg` and include that folder first, instead of finding nothing (or an unused folder) on such a prefix.
- `check:plugin` (and so `build:plugin` and `npm test`) now fails on any name that is neither declared nor a Roblox global; this is how the two undeclared-variable bugs above went unnoticed.
- `screenshot`: a `CaptureService:CaptureScreenshot` callback that never fires -- measured under Wine, an occasional one-off -- used to fail the call outright as `CAPTURE_REFUSED`/`CAPTURE_TIMEOUT` on the very first miss. Both the editor-side capture and the playtest-client relay now retry once (a short pause, then one more try) before giving up, and report both attempts' failures when they do. The client relay's own capture deadline is generated from the same `CAPTURE_TIMEOUT` constant the editor path uses, instead of a second hardcoded number that could drift from it, and `CLIENT_TIMEOUT` (the server's wait for the client's answer) is raised from 25s to 30s to comfortably fit two attempts.
- `doctor`: on a machine with more than one plugin install (native + Flatpak Vinegar, several prefixes), a connected Studio's report now says which installed copy its build id matches -- `Loaded from: <label> (<dir>)` -- instead of only saying whether it is current. Narrows to a list when several installs share the same build id, and says so plainly when none of them match.
- `input`: a button left down by an earlier call whose own cleanup never ran (Studio force-closed, the relay's process killed) used to stay stuck until the next plan happened to press it -- a stuck right button turns the camera on every pointer move. Every relay now releases the mouse buttons before its own plan runs, with three exceptions that the first version of this change got wrong: a button an earlier call deliberately left down with `press` is left alone (the server remembers holds per player and per playtest, so a drag or held fire split across two calls works again, and the reply lists them as `held`); a plan containing `release_all` is left to report what it finds itself, instead of every button reading "already up"; and a button is only reported as "left down from an earlier call" when `UserInputService:IsMouseButtonPressed` confirms it was down, so an engine that silently accepts releasing an up button does not produce three false warnings on every call.
- A tool call that times out while a `playtest` start or stop is already in flight on the same session (a genuinely slow transition under Wine, not a hang) now says so specifically -- "Studio is currently starting a playtest (that call has been waiting Ns)" -- and the hint says not to resend the call and to poll `playtest state` instead, rather than the previous generic "usually compiling, mid-playtest transition, or blocked on a modal" guess. That guess still applies, unchanged, when nothing more specific is known.
- `playtest`: a pending `play`/`run` start that has been slow for a while and one that is actually stuck read identically -- both just said "keep polling". Past 120s (the same threshold `stop` itself uses to recognize an abandoned launch) the note now says this is stuck, not slow, and that `stop` will clear it. Both notes apply only while Studio is still in edit mode: `testPending` stays true for the whole test, so without that check a healthy test running for 2+ minutes was told it was stuck and to `stop` it (introduced by the first version of this change, fixed before release). The "stuck" advice is only given when edit mode is positively confirmed, never when it cannot be read.
- `create` never showed the preview-only-id warning: it checked the request after property typing had rewritten `AnimationId` into `{ value, type }`, a shape the check did not recognise, so creating an Animation with a bare `build` hash -- the T-pose trap -- went through silently (`modify` was unaffected). It now checks the request as sent, and recognises the typed `{ type, value }` form a caller can also send directly.
- `screenshot`: a playtest-client capture's description now says that local-only rendering (a script hiding the character via `LocalTransparencyModifier`, a manually driven `CurrentCamera`) shows up in the picture too -- so an empty or unexpected shot from a playtest client is not automatically a capture failure.

- `input` `release_all`: a button whose release failed was reported as "Every button was already up" -- the agent was told nothing was stuck exactly when a release had not happened. Failures are now named ("COULD NOT RELEASE MouseButton2"). A `key` given to `release_all` was always reported as "sent" (so "something had it held"), even when it was up; keys now report "sent" / "already up" like buttons.
- `animation op="play"`: repeated plays stacked -- every call started a new track and nothing stopped the old ones, so five plays of a looping animation ran five tracks at full weight. Tracks `play` starts are now tagged, and each `play` stops and destroys the previous ones on that rig first (reported as `replaced`); the game's own animations are never touched.
- `animation op="stop"` could not stop what `play` started, although the reply said it could: it runs in the session it is sent to and resets the rig's joints, which never reaches a track playing on a client's Animator. Sent to a playtest's studioId it now stops the tagged tracks on the client (`rig` optional, defaults to the player's character); sent to the editor it clears a preview, as before.
- `animation op="play"` failed at once if the character had not spawned yet or its Humanoid had not replicated, despite a timeout sized "for a character that has not finished spawning". It now waits for them (8s / 5s), and waits briefly for the server's Animator before creating its own -- a second, client-made Animator stops the animation replicating to other players.
- `animation`: `parent` suggested `ServerStorage`, where `play` -- which runs on the client -- can never find the sequence. It now suggests `ReplicatedStorage` or the rig/Tool and says why. A `build` whose `parent` could not be kept now says NOTHING WAS KEPT and why, instead of "Pass `parent`". `assetId` is documented for `preview` too, and the panel shows `anim.read` as a read.
- `animation op="build"` with a custom `rig` (a Blender import whose root part is "Root", a weapon) nested every pose under a "HumanoidRootPart" pose the rig does not have, so the animation played and moved nothing, with no warning. The root is now read from the rig's own joints (the part that moves others and is moved by none; `HumanoidRootPart` or the `PrimaryPart` when there are several), `root` still overrides it, and the reply says which root was used. Joints whose chain never reaches that root are listed as `unrootedJoints`. A rig whose joints loop no longer crashes the build with a stack overflow.
- `animation op="preview"` added an Animator to a rig that had none outside any undo recording, so it stayed in the place (and was saved with it) with no Ctrl+Z; `stop` even created one on a rig that had never been previewed. The Animator is now added as an undoable step, marked as preview's own, and `stop` removes it again (a rig's own Animator is left alone); `stop` on a rig with no Animator changes nothing. A preview that timed out also left its track on the Animator; it is destroyed now. `stop` on a rig with no Animator still resets its joints, since a preview's pose outlives an Animator whose creation was undone.
- Finding Studio's plugins folder under Wine: a Vinegar `Local AppData` redirect to a path with any non-ASCII letter (a Turkish or accented home folder name) was silently lost, because Wine's `\x` escapes in `user.reg` were read as literal text; they are now decoded as Wine decodes them (hex, octal and control escapes). A `%USERPROFILE%` value in `User Shell Folders` now falls through to the resolved `Shell Folders` value instead of ending the search. A redirect only counts when Studio has run there (a `Roblox` folder inside), the same test the in-prefix folders already had, so an unrelated prefix is not installed into. One install reached through a symlink is listed once, not twice. The default, already-expanded `Shell Folders` value Wine writes in every prefix (the profile folder itself) is not mistaken for a redirect.
- `check:plugin` now also analyses the client relays -- the Luau inside `[==[ ... ]==]` strings in Input, Capture, animation play, exec and debug -- which it had never seen a line of, so a mistyped name in a branch their tests do not drive would have shipped (it found one shadowed local straight away, now renamed). It also requires every plugin file to be `--!strict`: in a non-strict file the analyser does not report a global that is written in one function and read in another, which is the exact shape of the two undeclared-variable bugs this check was added for. It also no longer passes in silence when it could not analyse anything: a missing `luau-analyze` is a loud warning locally and a failure in CI, and an analyser that cannot run fails the check.
- `playtest op="stop"`'s clearing of a start that never returned now needs Studio's edit mode to be confirmed, not merely not contradicted: when `EditModeActive` could not be read, a healthy test running for 2+ minutes looked like an abandoned start and was cleared, letting the next `play` start a second test on top of it. A cleared launch that returns late can no longer write its result into state.
- A timeout while a playtest start is in flight used to replace the "never reached Studio -- the window may have lost its connection" advice outright with "Studio is busy, poll `playtest state`". When the command was never delivered both are possible, and a `state` poll would sit in the same queue, so the busy advice now leads and the lost-connection one follows it.
- `--install-plugin` stages its copy under a per-process name, so two installs at once cannot move each other's half-written file into place. The package and README say 36 tools (upstream's 35, plus `animation`, which this fork keeps).
- Tool notes were cut silently at 450 characters (upstream 0.8.5's bounded replies), which removed exactly the part to act on: the end of the animation `build` note (how to use the animation in a real game) and `input`'s "COULD NOT RELEASE". Notes are now bounded at 2,000 characters and say so when clipped.
### Added
- `animation op="play"`: loads and plays a kept KeyframeSequence (from a prior `build` called with `parent`) on a running playtest's client in one call -- registers it, finds the right Animator (creating one if the rig has never played anything), loads, and plays, with a specific reason on failure at each step. This replaces the four lines of client Luau the `build` reply used to hand back for the agent to paste into `execute_luau target="client"`, which was real friction: shipping an animation that actually plays in a playtest was the one thing this server could describe but not do.
- `input` step `kind="release_all"`: releases every mouse button (and an optional `key`) and reports what it found, as the way out of a stuck button.
- `animation op="build"` takes `parent`, which keeps the built KeyframeSequence in the place as a real instance so the client can register it with `KeyframeSequenceProvider:RegisterKeyframeSequence`. This is the way to ship an animation to a real playtest.
- `execute_luau target="client"` takes `settleSeconds`, which keeps the relay alive after the chunk returns so `task.spawn` threads can finish, and warns when code spawns threads without it.
- `create`/`modify` warn when a bare-hash id from `animation op="build"` is written to an `AnimationId`: those ids are preview-only, and loading one in a playtest breaks the character's whole Animator.
- `playtest op="multiplayer"` (and upstream 0.8.2's `op="addPlayers"`, which starts extra clients the same way) is refused on Linux unless `force: true` (or `STUDIO_MCP_ALLOW_MULTIPLAYER=1`); it is unreliable under Wine and has crashed Studio. A `play` that is slow to start now says to poll `state` rather than send it again.

## 1.4.0

- Corona is the new default console theme: an ivory eclipse chart with solar arcs that respond to tool calls. Select it with `theme corona`.

- Inspect a named live MemoryStore hash map with `datastore`: list a page of keys and values or get one key.
- Sync checks report literal alias imports that point to a missing module, including the defining config and the resolved path.

## 1.3.0

### Added

- Cancelling a tool call now stops it in Studio too: the command ends at its next step with `CANCELLED`. Covers queued edits, `debug watch`, collision recording and `execute_luau` code that yields. `sync` still runs to the end, and long-poll sessions are not told.

### Fixed

- A cancelled call kept sending progress notifications for as long as the server ran.
- A call whose caller went away stayed in the in-flight list.
- A replaced SSE stream stayed open and kept being pinged.
- `sync` crashed on a hand-named file with `%` before an accented character (e.g. `50%aé.luau`); the same in data store keys.
- Two `sync op="watch"` calls at once for one folder started two watches, one of them unstoppable.

### Changed

- `RBX_MCP_BINARY` also points `test-native.mjs` at another server build.

## 1.2.6

### Added

- `screenshot frames=N intervalMs=…`: a timed sequence of up to 12 shots as one contact sheet, to check motion. Works in playtests.
- Studio's "Copy as JSON" format: `inspect format="studio-json"` writes it, `create json=` and `modify json=` read it.

### Changed

- Releases before 1.0 moved to `docs/CHANGELOG-0.x.md`.
- `test-live-v090.mjs` is now `test-live-client.mjs`; `RBX_MCP_BINARY` points the live tests at another server build.

## 1.2.5

### Added

- `sync` checks Luau before pushing (luau-lsp with Roblox types). A file with a syntax error is held back; type errors are reported.
- Deprecated API warnings: classes, properties and functions, with the replacement. Typos get a "did you mean".
- Findings show in Studio's Script Analysis window and as underlines, without repeating what Studio already flags.
- `sync op="check"` checks the folder without syncing; `check: "strict" | "off"` sets how much is reported.

### Changed

- Dependencies updated; Rust 1.100.0.

## 1.2.2

### Fixed

- The toolbar icon loads.
- `npm publish` in the repository publishes the platform packages first.

## 1.2.1

### Added

- New panel design with six animated themes: Nebula, Ember, Tide, Galaxy, Aurora, Monolith. Pick one with the header dots or `theme <name>`; `background off` stops the animation.
- The background reacts to calls and clicks.
- Grouped rows: command output, agent steps, call bursts and reconnects fold under one row.
- Per-game Open Cloud permissions: only reading is on until you run `allow <group>` (`assets`, `data`, `edit`, `money`, `players`).
- `playpanel on|off|left|right|bottom|float`: show the panel during playtests, docked or floating.
- Refused calls show in the panel as a red row.
- New plugin icon.

### Changed

- **Breaking:** uploads, data store writes, publishing, products and bans now need `allow <group>` once per game.
- Server rewritten in Rust: one native binary per platform, installed through npm as before. Starts in ~25 ms (was 450 ms), uses ~14 MB (was 95 MB).
- The plugin is built into the server; `--install-plugin` no longer needs Node.
- Agent replies read as one block, tool calls as short phrases.
- Test Teleports: agents no longer ask which place to use, and calls to the old server name the new one.

### Fixed

- The playtest panel no longer undocks or shrinks on every test after the first.
- Stopping a playtest no longer fills the panel with "Wait for the playtest to stop" rows.
- Typed lines no longer replay their animation.
- Switching theme no longer cuts off running animations.
- Monolith clicks add a beam instead of restarting the running one.
- `api describe` finds plugin-only classes such as `DockWidgetPluginGui`.
- Command menu and hover fixes; the saved theme is fully applied after a Studio reload.

### Removed

- The previous themes, the `visuals` command and the activity band.

## 1.0.6

### Changed

- Shorter README. Install commands now register the server as `rbx-studio`, the name the rest of the project uses.

### Fixed

- Copilot CLI's allow flag used the wrong tool format. It now allows the server by name, as `rbx-studio` or `roblox-studio`.
- `doctor` suggested an install command without the package's `@el4cteo/` scope.
- `cloud` help described the key as for uploads only.

## 1.0.5

### Added

- Hyperline, this month's special theme: the band becomes a live tunnel where every call is a light trail. Pick it from the amber-ringed dot or with `theme hyperline`.
- `performance op="microprofile"`: captures MicroProfiler frames and ranks engine scopes on every thread, with frame times and what filled the worst frame. `export` saves a file for the MicroProfiler viewer. Uses Roblox's LibMP.
- `collision op="cast"`: `shape="part"`, `margin`, `sizeGradient` and `visualize`.
- A send button on the prompt.

### Changed

- Calls in a turn now show as stations on the thread, coloured by kind of work, and a finished turn ends with a cap. Latency bars match.
- The status dot pulses while connected.
- Writes refuse an ambiguous path with `AMBIGUOUS_PATH`, instead of changing the first of several same-named siblings. Reads still accept it.

### Removed

- Electro theme. A saved Electro or Sonar choice switches to Hyperline.

### Fixed

- `theme <unknown name>` switched to Lattice instead of reporting an error.
- Block and sphere casts reported distance to the contact point rather than how far the shape travelled.
- `execute_luau` with `resultFields` returned non-empty arrays as `[]`.
- `api` said a class didn't exist and then suggested the same name. It now says the class isn't enabled in this Studio.
- Union and other geometry results listed wrong paths for consumed same-named parts.
- `viewport op="focus"` returned unrounded numbers.

### Performance

- Resizing the panel no longer rewrites the settings file on every pixel.
- Live sync polls no longer pile up while Studio is busy.

## 1.0.0

### Added

- New panel design, Threadline. A line you type opens a thread, and every call and reply it causes hangs under it. Each call row shows a small latency bar. The activity band is one row, 18px shorter, and shows a live timer for the running call. The header uses icon buttons, and a row of theme dots replaces the theme drawer on the right edge.
- Electro theme, which replaces Sonar: a charged core with lightning arcs that strike faster as the session works. A saved Sonar choice switches to Electro.
- 18 more agents for `chat on`: Kimi Code, Cline, Kilo Code, Auggie, Qoder, Continue, Kiro, Mistral Vibe, Grok CLI, OpenHands, Hermes, OpenClaw, Warp Oz, Rovo Dev, Forge, pi, Letta Code and Trae Agent. That makes 31. The new adapters follow each vendor's documentation and haven't all been run yet, so please report any that misbehave.
- `terrain op="materials"` lists, sets and resets custom terrain material slots (Custom Terrain Materials, launched Oct 2026).
- `audio op="speech"` turns text into voice-line audio assets (Studio beta, Oct 2026).
- `universe op="logs"` shows server stack frames as script paths and line numbers that `script_read` can open, when Roblox provides them.

### Changed

- History bars slide in and grow in every theme, instead of jumping.
- The activity band stops redrawing while the panel is closed, and redraws at 15fps once the session has gone quiet.
- Dependencies updated (MCP SDK 1.32.2), with 4 security fixes in transitive dependencies.

### Fixed

- Long log lines no longer run past the panel's right edge, under the scrollbar.

Releases before 1.0 are in [docs/CHANGELOG-0.x.md](docs/CHANGELOG-0.x.md).
