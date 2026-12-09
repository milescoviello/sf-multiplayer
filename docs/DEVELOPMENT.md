# Development

How the project is put together and shipped. Changes: [`WHATS_NEW.md`](../WHATS_NEW.md) (newest first). Playing:
[`README.md`](../README.md). Open work and bugs are in the issue tracker.

## Components and server

**Open beta.** Players install with the [1-click installer](../sf-multiplayer-StickFight-Installer.zip) (Windows; Linux / Steam Deck in beta) and connect to `sf.milescoviello.com:1338`. The "Stick Fight Online" shortcut updates the mod from [`1-click-install/manifest.json`](../1-click-install/manifest.json) before every start. Starting the game from Steam stays the normal game.

| Part | Version | Where it ships |
|---|---|---|
| SFClientRecon (player plugin) | 0.7.16 | `1-click-install/files/`, auto-update |
| SFServerBrowser (player plugin) | 0.6.2 | `1-click-install/files/`, auto-update |
| SFOnlinePatcher + SFOnline.donor (player) | 1.1 | `1-click-install/files/`, auto-update; builds the online game code in memory from the player's own game file (the current 64-bit Steam build and the older 32-bit one) |
| SFHeadlessHost (server plugin) | 0.5.7 | `dist/`, live on the server |
| SFBoxFix (server plugin) | 0.3.3 | `dist/`, live on the server |
| sf-router | no version | built from `sf-router/` |

**Server:** a Proxmox VM on the LAN (Debian 13, 6 vCPU, 8 GB) running headless Stick Fight under Proton. The systemd units in [`deploy/`](../deploy): `sf-router` (the public UDP port, 1338), `sf-oracle` (MAIN), `sf-lobby@COMP`, `sf-lobby@CASUAL`, `sf-lobby@REPLAY`, `sf-lobbies` (lobby list, create and restart), `sf-monitor`, and the `sf-oracle-watchdog` timer. Each lobby takes about 650 MB; an empty one idles at 15 fps (about a third of a core).

**Lobbies:**
- **MAIN, CASUAL:** stock rules, up to 4 players.
- **COMP:** 1v1 on DSF rules.
  - 100 HP, no regen, high weapon spawn rate, the DSF weapon and map pool, random spawns.
  - Two sets of first to 25.
  - The round winner is ping-compensated, so there are no draws.
  - A mid-round disconnect replays the round.
  - 2 spectator slots.
  - Ping equalizer: the round start, weapon drops and pickup races are timed as if both players had the higher ping (`SF_PING_EQUALIZE=0` turns it off, `SF_PING_EQUALIZE_MAX_MS` caps it, default 100 ms).
  - Impossible damage and packet floods are dropped.
- **REPLAY:** plays recorded COMP matches. Every lobby records its matches.

## Working on it

- **Build a plugin:** `dotnet build -c Release` in its folder. It needs a `refs/` folder first; see the [README](../README.md#for-developers).
- **Ship to players:** run `1-click-install/build.sh`, commit, push to `main`.
- **Server plugins:** copy the new DLL next to the live one in `~/sf-oracle/install/BepInEx/plugins/` on the server and `mv` it into place (never overwrite a loaded DLL in place). Then restart `sf-oracle` and the `sf-lobby@` units. Details: [`docs/DEPLOY.md`](DEPLOY.md).
- **Smoothness test bench:** [`tools/smoothness/`](../tools/smoothness).
- **Code map:**
  - Server: [`sf-headless-host/`](../sf-headless-host), one `Plugin.<Area>.cs` file per area (Net, Session, Rigs, Nso, MatchFlow, CompMatch, Replay, Chat, Anticheat, ...).
  - Player: [`sf-client-recon/`](../sf-client-recon) (connection in `SfOracleLobbyConnect.cs` and `SfGameSocketRx.cs`, remote players in `SfRemoteSmoothing.cs`, crates in `SfNsoClientPush.cs`).
  - Lobby list: [`sf-server-browser/`](../sf-server-browser).
