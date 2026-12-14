# Development

How to run Doryani from source, how the repository is laid out, and how releases, game data and the calculation engine work. For using the app, see the [user guide](guide/README.md).

## Run from source

Prerequisites: Rust (MSVC toolchain on Windows) with `rustup target add wasm32-unknown-unknown`, Node 20+, and the upstream repo cloned next to this one at `../PathOfBuilding-PoE2` (it's also the calculation engine; set `DORYANI_POB` to use a checkout elsewhere).

```sh
npm install
npm run tauri dev        # desktop app
npm run dev              # in a browser at http://localhost:1420: pob-core as WebAssembly, plus PoB's engine as a local process
cargo test -p pob-core   # rules and calculation tests against the real game data
cargo test --release -p pob-engine -p doryani   # engine and desktop tests against Path of Building (CI's Engine workflow; a test skipped without it prints SKIPPED)
npm run update-data      # pull upstream PoB, re-extract, test, check parity, and write data/UPDATE-REPORT.md
npm run parity           # run real Path of Building on parity/builds and compare (parity/REPORT.md)
npm run bundle-pob       # stage PoB's engine for the installer (src-tauri/pob; `-- --verify` checks it)
npm run extract          # just re-extract data/ and public/tree/ from ../PathOfBuilding-PoE2/src
npm run extract-art -- "E:/SteamLibrary/steamapps/common/Path of Exile 2"   # refresh item and gem pictures (public/items/) from a game install
```

## Layout

| Path | What it is |
|---|---|
| `crates/pob-core` | Everything about builds, in pure Rust (also compiles to WebAssembly): passive tree (pathing, removal, ascendancies, point budget), items (clipboard parsing, mod pool, tiers, local stats), skills and supports, the fallback estimate used when PoB's engine isn't running (`calc.rs` defences, `damage.rs` hits), PoB import/export, and `session`: the command layer every frontend calls. |
| `crates/pob-bundle` | Embeds the generated game data into the app. |
| `crates/pob-wasm` | pob-core compiled to WebAssembly for the browser build. Tiny C ABI, no wasm-bindgen. |
| `crates/pob-data` | Converts upstream PoB's Lua game data to JSON (LuaJIT via `mlua`) and decodes the tree art (DDS texture arrays) into WebP sheets. A library (the desktop app runs it when it syncs a newer PoB) and the `pob-data` command (`npm run extract`). |
| `crates/pob-engine` | The calculation engine: upstream Path of Building run headless through LuaJIT. `calculate` (a build's numbers and the modifiers behind them) and `preview` (PoB's "what if" for nodes and items). `pob-engine-server` serves it over local HTTP for the browser build. |
| `crates/pob-oracle` | Runs pob-engine on build XML files and records PoB's numbers (`parity/golden/`); with `--generated-uniques`, writes the uniques PoB builds in code when it loads to `data/pob-generated-uniques.lua`. |
| `crates/pob-parity` | Compares Doryani with Path of Building: `seed`, `compare`, `roundtrip`, `explain`, and `samples` (writes `examples/`). |
| `src-tauri/` | Tauri 2 desktop shell: a `call` command into pob-core's Session, autosave, downloading shared build links, PoB's engine on its own thread (`pob_calc`, `pob_preview`), and game data updates (`gamedata.rs`, `sync.rs`). The commands the frontend invokes are in `src/commands/`. The installer ships PoB from `src-tauri/pob/`. |
| `src/` | Svelte 5 frontend: the passive tree and its planner (`lib/tree/`), Items (`lib/items/`) and Skills (`lib/skills/`) tabs, and the shared panels, state and API layer directly in `lib/`. |
| `data/` | Generated JSON: `tree-<version>.json`, `items.json` (bases, mods, uniques, quest rewards, art index), `skills.json`; and `game-bases.lua`, the item bases the game has and Path of Building lacks yet, read from a game install by `scripts/game-bases.mjs`; `game-uniques.lua`, the uniques it lacks, written by `scripts/game-uniques.mjs` from a game install and `game-uniques.json` (each unique's mod lines as poe2db.tw lists them, with the game mod row each was matched to). Don't hand-edit; regenerate. |
| `public/tree/<version>/` | Generated tree art. `public/items/<version>/` holds item and gem pictures, extracted from a game install with `npm run extract-art`. Game art © Grinding Gear Games. |
| `parity/` | Builds for the PoB comparison (`builds/`) and PoB's results for them (`golden/`). |
| `examples/` | Example characters as PoB codes and XML. |
| `scripts/` | `test-builds.mjs` and `test-builds-collect.js` (the test builds, below), `update-data.mjs`, `game-bases.mjs` and `game-uniques.mjs` (both word the game's mods with `game-stats.mjs`), `parity.mjs`, `bundle-pob.mjs`, `extract-item-art.mjs`, `drive-app.mjs` and `proof.mjs` (see [Testing in the built app](#testing-in-the-built-app)). |

## Making an installer

Before tagging a release, pull the latest game data from Path of Building: run `npm run update-data` (which runs `npm run parity` too) and merge the result first (see [Game patches](#game-patches-eg-10)). The installer ships the data it was built with, so a release built on current data doesn't ask people to sync as soon as they install it. They only need the in-app sync when Path of Building changes after the release.

To make a new installer, bump the version (`package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`), then push a tag: `git tag v0.2.0 && git push origin v0.2.0`. A newer installer upgrades an installed Doryani in place (same per-user install; your builds are kept), so keep the identifier and install mode unchanged. The **Release** workflow builds it on Windows and attaches it to a *draft* release to check and publish (Actions → Release → Run workflow builds one without a release). It bundles Path of Building at the commit in `data/pob-upstream.txt` (kept current by `npm run update-data`) and the item pictures in `public/items/`. Locally, `npm run tauri build -- --bundles nsis` → `target/release/bundle/nsis/`: it signs the installer for the in-app updater, so set `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` first (the key is the owner's; the Release workflow has it as repository secrets), or add `--no-sign` for an unsigned installer that the updater won't offer.

## Game patches (e.g. 1.0)

Run `npm run update-data` when upstream PoB ships the patch data. It pulls `../PathOfBuilding-PoE2`, re-extracts every tree version Doryani ships (and adds a newer one upstream has), items and gems, runs the tests, rebuilds the web build, runs `npm run parity` against the Path of Building it extracted from (which rewrites `parity/golden/`, to be committed with the data), and writes `data/UPDATE-REPORT.md`: new tree versions, notables/keystones added, removed or reworded, gems, bases, uniques and mods that changed. Extraction is deterministic, so the report only lists real changes. With `POE2_DIR` set it first reads the item bases the game has and Path of Building lacks yet (`scripts/game-bases.mjs`, into `data/game-bases.lua`): the extractor adds them to `items.json`, and the engine to Path of Building's own data when it starts, so a new base works before Path of Building exports it; once it does, its own copy wins. It then does the same for uniques (`scripts/game-uniques.mjs`, into `data/game-uniques.lua`), and writes the uniques Path of Building builds in code when it loads (`Data/Uniques/Special/Generated.lua`: Megalomaniac, Loreweave and others), which its Uniques files don't hold, from a headless Path of Building into `data/pob-generated-uniques.lua` (`cargo run -p pob-oracle -- --generated-uniques`), for the extractor to add. The game files hold every unique's name, picture and flavor text and every unique mod with its value ranges, but not which mods a unique has: that list alone comes from the unique's poe2db.tw page, kept in `data/game-uniques.json`. poe2db fills its pages in after a league starts, so this step reads the page again for each unique not listed yet or not written last time (its page showed no mods, or a line matched no single row), one at a time, three seconds apart; `--no-fetch` keeps to what is kept. Each poe2db line is matched to a game mod row by its wording, and the numbers always come from the game row (poe2db shows one roll); where rows of different ranges word a line, rows other items use are ruled out, the shown value must be in the range, and then the drop level the unique's other rows share decides, and a line worded a word apart from a row takes the game's wording. A unique goes in only when every one of its lines is matched; the rest are reported with the lines left unresolved, never guessed. `node scripts/game-uniques.mjs "<game>" --fetch` does that on its own (`--refetch` reads every page again), keeping the pages in `.cache/poe2db`. It also runs `scripts/game-gems.mjs`, which reads the gems the game has and Path of Building doesn't yet into `data/game-gems.json` (with their pictures in `public/items/`); pob-data adds them to `skills.json` on every extract (and the in-app sync does too), marked `calculated: false`, and leaves out any that Path of Building has by then. Add `--art` (with `POE2_DIR` set) after the game itself patches to refresh item pictures, or `--no-pull` to re-extract the checkout as it is. It fails, and the report says so, when the tests fail or parity finds a number that drifted.

On patch day, in this order:

1. **Check that Path of Building has shipped the patch.** Its game data lands on the `dev` branch of PathOfBuilding-PoE2 (its releases are snapshots of it), usually a few days after the game patches. `../PathOfBuilding-PoE2` must be on `dev` (`git -C ../PathOfBuilding-PoE2 status -sb` shows `## dev...origin/dev`): parked on a single commit, `git pull` can't update it and `npm run update-data` stops at its first step.
2. **`npm run update-data`**, then read `data/UPDATE-REPORT.md`: a new tree version (picked up on its own; builds on the old tree keep working and offer to move), passives, gems, bases, uniques, mods, and the **Campaign rewards** section.
3. **If a test failed**, read its message. `tests/campaign.rs` names the constant in `crates/pob-core/src/build.rs` that no longer matches Path of Building's quest data (the passive-point quest levels, the quest points, the quest Spirit) and the value to set.
4. **`npm run parity`**: Doryani's numbers against Path of Building's, on the builds in `parity/builds/`. A reshuffled tree can leave a parity build's passives disconnected; that's noise, not a bug.
5. **Item pictures, once the game itself has patched:** `npm run update-data -- --art` with `POE2_DIR` set (or `npm run extract-art -- "<game folder>"`, which extracts from `DORYANI_POB` if set). If `poe_data_tools` can't read the new game files, update it (`cargo install poe_data_tools-cli`, built with `RUSTC_BOOTSTRAP=1`); until then new items show without pictures.
6. **Look at it in the built app:** the new tree, a few new uniques and bases, a build from before the patch.
7. **Release:** a version bump in its own issue and pull request, and the tag pushed only when the owner asks (see [Making an installer](#making-an-installer)).

## Game data updates: internals

What the in-app update does, from the user's side, is in the [user guide](guide/game-data.md).

Synced sets live in the app's data folder (`%APPDATA%\dev.doryani.app\gamedata\`): `state.json`, and `sets/<commit>/` with PoB's engine files (`pob/`, with `VERSION` and `INDEX`), the extracted JSON (`data/`, with `MADE_BY`, the Doryani version that extracted it: a set another version made is read again at start, `sync::reread`) and tree art only when it differs from the installer's. Deleting the folder returns to the installed data. Code: `src-tauri/src/gamedata.rs` (sets, loading, fallback), `src-tauri/src/sync.rs` (check, download, extract, on-device checks), `src/lib/GameData.svelte` (the panel). To test a sync without the network, set `DORYANI_POB_SOURCE` to a git checkout of PoB: it stands in for GitHub.

Installers still ship a tested baseline: `npm run update-data` and the release workflow are unchanged.

## The calculation engine

Doryani doesn't reimplement Path of Building's maths: it runs PoB itself. After every change the app exports the build as PoB XML, PoB (headless, LuaJIT) calculates it, and the Character panel shows PoB's numbers with the modifiers behind each one. Hovering a star or editing an item asks PoB's misc calculator what the change would do (the same thing PoB's own tooltips use; ~10 ms).

- **Desktop app:** the engine runs on its own thread. Installed, it uses the copy of PoB shipped with the app (`npm run tauri build` stages it with `npm run bundle-pob`: PoB's Lua and game data, ~50 MB, without images). From source, it uses `../PathOfBuilding-PoE2`. The title bar says which Doryani and which PoB are running, for example `Doryani 0.1.0 · Path of Building 0.23.1 (601768bd1, 2026-11-10)`: PoB's release number, then the commit and its date, because Doryani follows PoB's development branch, which is ahead of that release. The same PoB version is in the tooltip of the "Calculated by Path of Building" line in the character panel.
- **Browser (`npm run dev`):** pob-core runs as WebAssembly, which can't host Lua, so the dev server starts `pob-engine-server` on 127.0.0.1:1427 and proxies `/pob` to it (restarting it if it exits).
- **No engine** (it failed to start, or the page is served without one): the panel says "Rough estimate" and shows Doryani's own calculation, which only covers plain modifiers.

Keeping PoB current is `npm run update-data`, as for the rest of the game data.

## Checking calculations against Path of Building

`npm run parity` runs Path of Building on every build in `parity/builds/` (`parity/golden/`: its numbers and every modifier's source), then checks two things:

1. **Round trip** (`parity/roundtrip/`): each build is imported into Doryani and exported again, and PoB must calculate the export exactly as it did the original, every one of its ~700 outputs. This is what makes Doryani's numbers PoB's: anything Doryani's build model lost would show up here.
2. **What the app shows** (`parity/REPORT.md`): the headline numbers as the Character panel displays them, against PoB's.

It exits 1 when either check finds a difference, so a script can tell (`pob-parity compare` and `roundtrip compare` do the same on their own; an error exits 2).

Current state: all builds round-trip with no differences, and 98 of 98 headline numbers match, including a level 100 Flicker Strike Martial Artist (1,016,031 hit DPS, Chaos Inoculation, radius jewels, Kalandra's Touch, Mageblood). Add any PoB build XML to `parity/builds/` to include it; `npm run parity -- --seed` regenerates the built-in test builds.

A third check reads the builds themselves, not their numbers, so it also sees a loss that moves no number (notes, for example). `cargo test -p pob-core --test nothing_lost` imports and exports every build in `parity/builds/` and `examples/` and fails on any attribute or piece of text of the original that the export lacks. What is left out on purpose is listed in the test, each entry with its reason.

## Testing in the built app

A change is tried in the desktop app: the built app, or for a change only to `src/` its development copy (below). `scripts/drive-app.mjs` does it from the command line, for people and for the `reviewer`, `playtester` and `designer` agents (`.claude/agents/`):

```sh
npx tauri build --no-bundle            # the app as it is checked out, without an installer
node scripts/drive-app.mjs start       # opens the app on a copy of your data
node scripts/drive-app.mjs click "Skills"
node scripts/drive-app.mjs text        # the words on screen
node scripts/drive-app.mjs shot out/skills.png
node scripts/drive-app.mjs errors      # console errors since the last look
node scripts/drive-app.mjs stop        # closes the app, deletes the run's copy
```

A run never opens your own data: `start` copies the app's two folders (`%APPDATA%\dev.doryani.app`, `%LOCALAPPDATA%\dev.doryani.app`, less the webview's caches) into the run's own folder in `%TEMP%` and points the app at the copy (`DORYANI_DATA_DIR`, `WEBVIEW2_USER_DATA_FOLDER`), and `stop` deletes it. The copy keeps your layout too: when you keep the stat index (which holds the Character panel) or gear and skills hidden, `start` says so with a HIDDEN line naming the button that shows it. Your own Doryani can stay open meanwhile: a test run is exempt from the one-Doryani-at-a-time rule, which only guards the player's own data. To test that rule on a run, close your own Doryani first (the rule's lock is one per app, not per data folder, so with yours open the flagged run is itself the second copy and exits), start the run with `DORYANI_ONE_INSTANCE=1` and launch the same app again with it: the second copy exits at once. Each checkout or worktree has its own run, so each can have its copy open at once: the checkouts are numbered in `git worktree list` order (the main one is 0), and checkout N uses debugging port 9333+N, Vite port 1420+N for the development copy and the run folder `%TEMP%\doryani-drive` (`doryani-drive-N` past the first). The window's title ends in "test run" and the checkout's folder name. An app built before this (one without `DORYANI_DATA_DIR`) is refused, since it would use your own data: build it again.

While you are working on a change to `src/`, the development copy saves the rebuild between looks:

```sh
node scripts/drive-app.mjs build-dev   # once, and again after the Rust code changes (about 5 minutes the first time)
node scripts/drive-app.mjs start dev   # the same app, showing src/ as it is saved
node scripts/drive-app.mjs stop        # closes it and its Vite server, deletes the run's copy
```

It is the same app built without its pages, into `target/dev` so that it never replaces the built app, loading them from a Vite server that `start dev` runs. Every other command works the same. It runs on a copy of the same data folders and the same Path of Building as the built app, but its page has another address (`http://localhost:1420`, or this checkout's Vite port, not `http://tauri.localhost`), so it does not see the built app's saved theme, panel sizes and toggles and starts each run with the defaults. `start dev` refuses when the Rust code, the game data under `data/` or the example builds under `parity/builds/` changed after the last `build-dev` (which is quick when little changed), when the app bundles another Path of Building than the development copy has (`build-dev` copies the built app's whenever it is another one; a normal build alone, which stages the same one again, does not count), when `src/wasm/pob.wasm` is missing (`npm run wasm`), when it was built for another checkout's Vite port, or when something else already answers on this checkout's Vite port. Each checkout or worktree has a development copy of its own: about 1.7 GB and five minutes the first time. A change only to `src/` is reviewed, played and pictured in the development copy; a change to the Rust code or the game data in the built app (CLAUDE.md, "Which app"). Since it shows `src/` as saved, `shot` saves into the proof folder from the development copy only while `src/` has nothing uncommitted.

### Test builds

Playtests and design reviews start from real characters of the season being played, not the old `examples/` (which stay for the parity and round-trip checks): 20 picked at random from poe.ninja's Path of Exile 2 builds for the current season, kept in `doryani-test-builds` beside the main checkout (or wherever `DORYANI_TEST_BUILDS` points), so that every checkout uses the same set. Its `INDEX.md` lists each one's file, class, ascendancy, level, tree version, main skill and poe.ninja page; import one with `node scripts/drive-app.mjs paste @../doryani-test-builds/<file>.txt` and name the file in the report, so that a problem can be repeated. `test-builds/` in the repository keeps the few builds made for cases a random pick may not reach (jewels in item sockets, a third ring).

Refresh them each new season, or whenever wanted, by asking Claude Code to "refresh the test builds". It runs `scripts/test-builds-collect.js` in its Playwright browser, which takes 20 random characters from poe.ninja's builds page and copies each one's Path of Building code (a page a couple of seconds apart), then `npm run test-builds -- <the file that saved>`, which checks each code and replaces the last set. The collecting runs in the Playwright browser because poe.ninja's Cloudflare check stops a Chrome that a script launches on every page.

Several steps can go in one call: put them in a file, one a line as they would be typed after `drive-app.mjs`, and `node scripts/drive-app.mjs run steps.txt` does them in order and stops at the first that fails (`wait 500` pauses between two). `help` lists every command. Input is real mouse and keyboard input, sent through the webview's debugging port (9333+N for checkout N; `DORYANI_DEBUG_PORT` overrides it). Nothing a test run does to the build list is kept, since it works on a copy (above). Windows only.

### Proof pictures

The pictures that prove a change are kept outside the repository, in `doryani-proof` beside the main checkout (or wherever `DORYANI_PROOF_DIR` points), a folder for each issue; a worktree uses the same folder. `scripts/proof.mjs` looks after them:

```sh
node scripts/proof.mjs dir 86          # prints the folder for issue 86: save pictures in it
node scripts/proof.mjs add 86 a.png    # or move pictures in that were saved elsewhere
node scripts/proof.mjs note 86 01-build.png "The Build tab: every control has a visible edge" --theme dark --window 1442x880 --stage after --by playtester
node scripts/proof.mjs note 86 00-before.png "Before: the edges were too faint" --theme dark --window 1442x880 --stage before --by maker   # maker: whoever made the change
node scripts/proof.mjs about 86 --problem "Control edges were too faint to see" --fix "Every control has an edge at 3:1 or better"
node scripts/proof.mjs working 86,98 playtester   # the agent has been started: the gallery shows it at work
node scripts/proof.mjs working 86 playtester --done   # stopped without a verdict
node scripts/proof.mjs verdict 86,98 playtester "It worked"   # an agent's verdict on the change (ends its work)
node scripts/proof.mjs verdict 86 playtester "It partly worked" --note "The name still lies on gold at the far zoom (picture 04)"
node scripts/proof.mjs feedback 86 designer consider "Keep names put while zooming" --picture design-02.png
node scripts/proof.mjs feedback 86     # the issue's feedback, ticked ones marked [x]
node scripts/proof.mjs picked          # every item the owner has ticked, in every issue
node scripts/proof.mjs status          # every change: its pull request and what it still waits on
node scripts/proof.mjs open            # the gallery, in the browser, until stopped with Ctrl+C
node scripts/proof.mjs open --here     # the same, from this checkout's copy of the script
node scripts/proof.mjs list            # every issue's folder, how many pictures and how large
node scripts/proof.mjs clear 86        # delete an issue's pictures
node scripts/proof.test.mjs            # check the script itself, against a stand-in for gh
```

The gallery shows a change at a time: a pull request that closes an issue with pictures, with every issue it closes, sorted into **Ready for you**, **Not ready**, **No pull request** and **Merged**. For each it shows the pull request, CI and the reviewer's, playtester's and designer's recorded verdicts, each with its note under it, a line a paragraph, (any verdict but a clean pass, "Done and working", "It worked" or "Good as it is", is refused without one, so the owner always reads why; the note is also in the list of what the change waits on), or **Working** with since when for an agent that `working` says was started and that has given no verdict since (after three hours the line says it may have stopped; one started again after a verdict shows the verdict with "checking again since" beside it), then one **Feedback** section for the whole change, then each issue with its state and labels, what the problem was and what the fix is (from `about`), a link to its feedback in that section (with how many items it has and how many are ticked), and its pictures in the order of their names. Under its title each change has a bar that stays frozen at the top of the window while the change is on screen: which change it is, a link to where it stands, a link to its Feedback with how many items are ticked, and a link to each issue; the part being read (where it stands, the Feedback or an issue) is filled in gold, the only gold box in the bar, so any part of a long change is a click away, and `[` and `]` step back and forward through those links from the keyboard, and on from a change's last part to the next change or back from its first to the change above (two small key caps, `[` and `]`, after the change's name say so, and say more when hovered). Each PNG picture is drawn at its own width and height before it loads, so a link lands on its issue and not short of it (other kinds of picture get their size only as they load). A picture's note and details are printed above it, and a picture that lacks a note, theme, window size or taker is marked. The Feedback section gathers every issue's feedback in one place above the issues, each issue's list under the issue's number and title, with how many items there are and how many are ticked, so that what waits to be ticked is seen at once and none is missed among the pictures further down. It is from `feedback`: the designer's suggestions and ideas, then the playtester's dislikes and questions, each on a line of its own with its kind, a box to tick, and the picture of the spot as it is today (or the output it is about, or why it has none). A designer's mock-up sits beside the picture in a dashed frame, labeled as not built and not proof. Ticking a box records it at once, with the latest commit of the open pull request it was ticked on; `picked` lists the ticked items for whoever builds them. Feedback pictures are kept in the issue's `feedback` folder, apart from the proof pictures, and an issue with feedback stays in the gallery until its own button deletes it: **Delete all** for merged changes removes them whole: pictures, verdicts and feedback.

**Accept change** merges the pull request and deletes its branch on GitHub (a branch in a fork is left alone). If any feedback on the pull request was ticked on its latest commit (nothing has been pushed since, so what was ticked is likely still being built), the panel beside the button says so, and accepting asks one question that names the items: **OK** accepts now, and what was ticked is built in a later change; **Cancel** leaves the pull request open for it to be built there. A tick made in another window after the page loaded is asked about in a second question. It is offered only when the pull request is not a draft, CI is green and all three agents have a passing verdict recorded for every issue the pull request closes ("Not needed", with a reason, counts for the playtester and the designer), and every one of those issues that has pictures has its problem and its fix written; otherwise the page lists what the change waits on. Where the only thing short is the playtester's "It partly worked" (on one issue or more), the page lists what fell short, from the verdict's note, and offers **Accept with this limitation** in its place, which merges the same way once the owner confirms; `status` says so too. A verdict is recorded with the commit it was given on (`verdict --commit <sha>` names one other than the checkout's), and one given on another commit than the pull request's latest is marked, in its row and beside the button: it does not block accepting, since corrections and reworded commit messages move the commit after a pass, so read the mark. A folder that holds verdicts and no pictures brings nothing to the page (one with feedback shows it, under a change that says no proof pictures are saved and cannot be accepted); `status` lists an open pull request in that state as "No pictures yet", and adds a note to a ready change when a verdict is from another commit. **Send back** records a note against an open pull request, which `status` prints, and holds it until a new commit is pushed. **Delete these pictures** removes an issue's folder from the disk, its recorded verdicts included; each picture has a **Delete** of its own. **Delete all**, beside the Merged heading, removes the whole folder of every issue a merged pull request closes at once, feedback and verdict-only folders too, keeping any issue that an open pull request also closes.

`open` serves the script as it is merged on `main` (it fetches `origin/main` and runs that copy from a scratch folder when this checkout's differs), so the gallery the owner opens is the same whatever branch is checked out, and never shows a change to the script that is not merged. `open --here` serves the checkout's own copy, for working on the script; the test uses it.

The state of issues and pull requests comes from GitHub through `gh`, asked again each time the page loads; without it the pictures still show and nothing can be accepted. The gallery answers only on this machine, and deleting, accepting and sending back need a token made when it starts, so no other page in the browser can do them. `DORYANI_PROOF_GH` names a program (or a `.mjs` script) to ask in place of `gh`, for trying the gallery without merging anything.

## Tracking changes

Bugs and features are tracked as [GitHub issues](https://github.com/FrocketGaming/doryani/issues). Each user-visible bug or feature gets an issue, labeled `bug` or `enhancement`, and the commit that resolves it ends with `Fixes #<number>`, which closes the issue when it reaches `main`. Known work that isn't being done yet stays as an open issue. Chores such as wording changes need no issue.
