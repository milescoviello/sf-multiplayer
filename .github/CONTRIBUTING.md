# Contributing to Stick Fight Online

Thanks for helping. Be respectful: see the [Code of Conduct](CODE_OF_CONDUCT.md).

- **Where things are:** "For developers" in the [README](../README.md#for-developers) lists the folders and how to build a
  player plugin. [`docs/DEVELOPMENT.md`](../docs/DEVELOPMENT.md) has the tests and tools,
  [`docs/ARCHITECTURE.md`](../docs/ARCHITECTURE.md) how it all works.
- **What to work on:** the [issues](https://github.com/milescoviello/sf-multiplayer/issues). `needs-players` marks what
  only people can test.
- **Rules** for code, tests, issues and pull requests: [`AGENTS.md`](../AGENTS.md).

## Pull requests

1. One topic per pull request, on a branch off `main`, with the issue it fixes.
2. Run `./check.sh`. CI runs the same; it can't build the C# plugins, because the game files they need can't be on a
   public runner. For those, run `tools/check-mono2-landmines.sh` too.
3. If you touch the installer or a player plugin, test it on Windows: install, play, uninstall.
4. Fix the docs your change makes wrong, in the same commit.
5. `main` is protected: the maintainer reviews and merges.

## Building the online patcher

`sf-online-patcher/` has its own [README](../sf-online-patcher/README.md). Never commit an `Assembly-CSharp*.dll`: CI
fails on it.

## Reporting

Use the issue templates for bugs and ideas. For security problems don't open a public issue: see
[SECURITY.md](SECURITY.md).
