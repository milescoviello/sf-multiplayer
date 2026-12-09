# AGENTS.md

**Reread this file often and never drop a rule from it.** This repository is public: write everything (code,
comments, docs, commits, issues, PRs) as neutral project text for any reader. No personal names, private hosts or
IPs, tokens, local setup details, or "you" addressed to a maintainer. Player-facing text (README, installer) may
address players.

Stick Fight Online: dedicated servers for Stick Fight: The Game. See [README.md](README.md) and
[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md); reference docs are in [docs/](docs/).

## Check before every push

CI builds and tests the Go router and the Python tooling on every PR. The C# plugins build locally with
`dotnet build -c Release` against a `refs/` folder (never committed). Server changes are checked with bots before a
release, and anything bots cannot judge becomes a `needs-players` issue.

## Rules

- Never commit or ship Landfall's game files (`Assembly-CSharp*.dll`) or other copyrighted DLLs; the patcher builds
  the online game code on each PC. `1-click-install/build.sh` refuses to package them.
- Ship to players only through `1-click-install/build.sh` and a push to `main`; the shortcut auto-updates from the
  manifest.
- Never overwrite a loaded server DLL in place: copy beside it and `mv` into place, then restart the units.
- Starting the game from Steam stays the normal game.
- Bugs and open work live in issues (milestone "Open beta"), not in docs. Investigations and logs go in the issue or
  PR.

## Code

- Every function does what it says or fails with a clear error. No fake success, no silent fallback.
- Short functions and files, clear names, comments only where useful. No dead code. No TODOs: open an issue.

## GitHub workflow

- An issue for every task and bug. One branch per topic, one PR per branch with `Fixes #N`.
- Label every issue and PR (type, area, priority p0-p2) and put it in a milestone.
- Conventional Commits for commits and PR titles. PR body: What, Tested, checklist.
- Merge your own PR once CI passes and the diff review is clean.
- Docs change in the same commit as the code. Few, short markdown files.
- Author `milescoviello`. No emojis.
