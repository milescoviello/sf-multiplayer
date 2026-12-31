# AGENTS.md

**Reread this file in full and often: work from the rules as written, never from memory of them, and never drop one.**
This repository is public: write everything (code, comments, docs, commits, issues, PRs) as neutral project text for any
reader. No personal names, home paths, private hosts or IPs, tokens, local setup details, or "you" addressed to a
maintainer. Paths and machine settings come from the config file, environment variables or arguments. Player-facing text
(README, installer) may address players.

Stick Fight Online: dedicated servers for Stick Fight: The Game. See [README.md](README.md) and
[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md); reference docs are in [docs/](docs/).

## Check before every push

`./check.sh` (`cargo fmt`, `cargo clippy` with warnings as errors, every test, and a scan for game files) must pass. CI
runs the same. The player plugins (C#) build locally with `dotnet build -c Release` against a `refs/` folder that is
never committed. Anything bots and tests cannot judge becomes a `needs-players` issue.

## Rules

- Never commit or ship Landfall's game files (`Assembly-CSharp*.dll`) or other copyrighted DLLs; the patcher builds
  the online game code on each PC. `1-click-install/build.sh` refuses to package them.
- Ship to players only through `1-click-install/build.sh` and a push to `main`; the shortcut auto-updates from the
  manifest.
- Clients that are already installed keep working: a message only grows at its end, and existing message and control
  layouts never change.
- Never overwrite a running server binary in place: copy beside it, `mv` into place, then restart the unit.
- Starting the game from Steam stays the normal game.
- Bugs and open work live in issues, not in docs. Investigations and logs go in the issue or PR.

## Code

- The server is Rust. The player plugins are C# because they load into the game's own Mono runtime.
- The server never needs the game running, only its files. A rule of the game is written the way the game does it; where
  the server differs on purpose, WHATS_NEW says so.
- Every function does what it says or fails with a clear error. No fake success, no silent fallback, no special-casing
  one input.
- rustfmt decides the format and warnings are errors. No `unsafe`.
- Short functions, clear names without cryptic abbreviations. Split a file before it passes 1,000 lines.
- Comments only for a why the code cannot show: a quirk of the game or its protocol, a measured choice, a non-obvious
  invariant, the issue a workaround is for. Most code needs none. Not a why: what a field, parameter, return value or
  file is, a unit (put it in the name), usage text, section banners. Never narrate a change or address a reader. In
  every file a change touches, delete the old comments that break this.
- No dead or commented-out code. No TODOs: open an issue.
- Few dependencies.
- The bots have rules and findings of their own: [crates/trainer/AGENTS.md](crates/trainer/AGENTS.md). Read them before any
  work on a bot, and add what a change taught.

## Progress map, port ledger and docs

The map in the README, the ledger and the docs change in the same pull request as the code. One that leaves any of them
stale is not ready to merge.

**Progress map.** `sf-progress` counts it from the code, and CI publishes the picture in the README after every push to
`main`. Nobody edits or commits that picture.

- A comparison counts only for the exact code it ran with: `docs/compared/plays.toml` for `characters`, `physics`,
  `runtime` and `stage`, `maps.toml` for those and `world`, `matches.toml` for those and `game`, `pictures.toml` for
  `client` and `maps`, `frames.toml` for all of these but `world`. A pull request that changes `src/` of one of these
  crates runs the comparison again on its final, rebased code and commits the result, written by `sf-progress note`, never
  by hand. [DEVELOPMENT.md](docs/DEVELOPMENT.md) has the commands.
- Read the progress comment on the pull request before the merge. Nothing may stand under "Worse than before" except
  what the pull request makes worse on purpose and explains. "Drawn, not the same picture yet" for every map means the
  comparison did not run again.
- A part of the game that is missing from `docs/progress/` is added by whoever finds it, and a renamed test or file
  that proves a part is renamed there as well.
- After the merge the `Progress` workflow on `main` has to pass: when it fails, the README keeps showing the old map.
- The text above the map in the README and "Progress map" in DEVELOPMENT.md explain the colors and the rules. They change
  together with them.

**Port ledger.**

- `docs/ported/methods.tsv` is generated from `Assembly-CSharp.dll` and lists every class and method, including abstract,
  trivial, empty, and compiler-generated methods. No class or method is omitted or skipped.
- `docs/ported/*.tsv` verdict rows are `Class.method`, `verdict`, `where`, `note`, and optional `proof`, separated by tabs.
  Verdicts are `port`, `inline`, `missing`, and `own`. `port` and `inline` name an existing Rust function; `own` names an
  own version and remains open; `missing` remains open. There is no `skip` verdict and no `left_out` exclusion.
- Whoever ports, renames, moves or deletes a function changes its rows in the same commit. Afterwards
  `sf-progress todo CLASS` lists only what is really open.
- Automatic same-name matches are candidates, not bit-for-bit proof. `Done` requires a bit-for-bit comparison; `Runs` means
  a port, inline version, or name match without that proof; `Open` means missing, own, or unmatched. Every unfinished method
  stays open, also one that nothing in the game calls: it is ported like any other. There is no state beside these three.
  The final goal is every game method ported one-to-one and bit for bit.
- The tool judges what has no code of its own without a row: a method that is empty in the game is `Done`, what the compiler
  makes around a coroutine has the state of its `MoveNext`, and a type without methods is `Done` when ours has it beside
  the same class.
- The tool reports methods without verdicts, stale function rows, and the next methods to port. The progress map and history
  use the same rules.

**Docs.** Search them for every name, command, option and number a change touches (`git grep NAME -- '*.md'`), and fix
each line it makes wrong.

| What changes | Where it is written |
|---|---|
| What players or server owners notice | `WHATS_NEW.md`, a few lines per change |
| What the project is, installing, playing, the folders | `README.md` |
| Commands, tools, recorders, comparisons, the progress map | `docs/DEVELOPMENT.md` |
| Which crates and programs there are and how they work together | `docs/ARCHITECTURE.md` |
| Messages and their layout | `docs/PROTOCOL.md`, `docs/OBJECT_SYNC.md` |
| Running a server, its settings | `docs/DEPLOY.md`, `server.example.toml` |
| Replays | `docs/REPLAY.md` |
| Rules for working here | `AGENTS.md`, `.github/CONTRIBUTING.md` |
| How bots are changed and scored, how fights work, what was tried | `crates/trainer/AGENTS.md` |

Few, short markdown files: notes, reports and logs go in the pull request or the issue.

## Tests

- Every part has a test against its reference: recorded traffic, the game's own values, or the old implementation.
- Every fixed bug gets a regression test.
- Tests are fast, and run without the game or the network beyond loopback.
- Fixtures are invented or anonymised: no real Steam IDs, names or addresses.

## GitHub workflow

- An issue for every task and bug, one ask per issue. One branch per topic in its own worktree, one PR per branch with
  `Fixes #N`.
- Label every issue and PR (type, area, priority p0-p2), assign it and put it in a milestone; keep them current.
- Conventional Commits for commits and PR titles. A commit states what changed and its measured result.
- PR body: What, Tested (commands and numbers), checklist.
- Merge your own PR once CI passes, the progress comment shows nothing worse without a reason, and the diff review is
  clean. GitHub refuses a merge into `main` before both test jobs passed on a branch that is up to date with it, also
  for PRs that only change docs.
- Docs, ledger rows and comparison results change in the same commit as the code, as described above.
- Author `milescoviello`. No emojis.
