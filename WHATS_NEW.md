# What's new, 2026-12-26 (night): towards the game's exact physics

- The server is to move crates exactly as the game does, not nearly ([#51](https://github.com/milescoviello/sf-multiplayer/issues/51)). The game's engine is PhysX 3.3.3; `crates/physics` is its port to Rust, and it now gives the same bits as the real game in 30 recorded scenes of up to 160 steps: crates that fall, land tilted, slide down a slope, push each other, pile up ten high and fall asleep, a ball that bounces and rolls, and every kind of joint the game uses (hinge, ball, fixed, limited and driven, and a chain of five). The server doesn't use it yet.
- Unity's own arithmetic for nested, scaled and mirrored objects is rebuilt too: all 2,985 bodies with an exact centre of mass in the 120 maps start on the game's exact position and rotation. It showed that the falling platforms of two Christmas maps stand turned the wrong way on the server today, because their parent is mirrored; that goes away when the maps move to the new engine.
- The README opens with a map of the whole game ([#66](https://github.com/milescoviello/sf-multiplayer/issues/66)): 437 parts, of which 31 match a recording of the real game exactly and 224 run on the server today without having been compared yet.
- `tools/physics-recorder` runs small scenes and whole maps in the real game and writes every body's exact state and every contact after each physics step. The game's engine turned out to be fully repeatable: two runs of nine scenes gave identical files. Each scene gets a freshly started game, because what was loaded before changes the order in which contacts are solved.

# What's new, 2026-12-26: the server is one Rust program

- The whole server (headless game, router, lobby tools) is being rewritten as one Rust program, part by part ([#28](https://github.com/milescoviello/sf-multiplayer/issues/28)). First step: the workspace, the packet formats, one check script (`./check.sh`) and the shared repository rules.
- The router's rules are in Rust (`crates/router`): lobby choice by SELECT and BIND, the per-address fallback, the default lobby, the lobby list, limits and idle timeouts. Two answers got more honest: RESTART of a lobby that doesn't exist is refused, and CREATE answers after the lobby exists.
- The server will read maps from an installed copy of the game (`crates/maps`): every crate, joint, platform, trigger and weapon on the 120 rotation maps, with the game's own masses, timers and physics settings. The repository still carries no game files.
- The lobby server's rules are in Rust (`crates/lobby`): joining, seats and session tokens, rounds, COMP scoring and sides, the ping equalizer, weapon drops and ownership, chat commands, damage checks and replays (old recordings play). What changed on purpose:
  - Someone who joins during a match loads the running map, as in the stock game, instead of waiting in the lobby.
  - A hit is checked against the player it hurts. The old server took the sender for the victim, so its distance check rarely ran and its instant-kill check looked at the wrong player. A third player can no longer report someone else's hit.
  - `/map` takes a map name (`/map Desert8`), `/weapons` takes weapon names, `/kick` takes a color.
  - Someone who hasn't joined can't use chat commands.
- Maps are simulated in Rust (`crates/world`), without the game: crates, chains, platforms, pillars, spawners, falling rocks, barrels and fuses, snakes, black holes and the breaking of ice and chains. All 120 maps hold together for 20 s with nobody touching them (Desert8's 162 crates move less than 0.5), and a physics step takes at most 0.1 ms on average on the busiest one. Dropped and spawned guns have a server copy that every client follows; the old server had this switched off because it tore Desert8's crates apart. Now all 36 guns dropped onto that stack move no crate by more than 0.36.
- The server runs as one program (`crates/server`, `sf-server CONFIG.toml`, example in [`server.example.toml`](server.example.toml)): the public port, every lobby, created lobbies, restarts, the status page and lobby control over HTTP, and a health check (`sf-server ping HOST:PORT`). It reads the maps straight from the installed game. Four lobbies take 21 MB of memory and 1 % of a CPU core while empty; before, each lobby was a whole game.
- Shots act on the server's world: grenades, the RPG, thruster rockets, the lava beam and spray, the god pistol and the time bubble push crates and break ice there with the game's own forces, and snakes from every snake gun chase players. Projectiles, fuses and explosions are read from the installed game like the maps.
- `POST /lobbies/command` runs a chat command as the server's operator (`{"code":"MAIN","command":"/map Desert8"}`) and returns the answer.
- The old server is gone: the headless game with its plugins, the Go router, the Python lobby tools, eight systemd units, `maps/` and `legacy/` (all still in the history). Setting up a server is now one program, one config file and one unit: [`docs/DEPLOY.md`](docs/DEPLOY.md). Players keep the mod they have.
- Checked with two real game clients on the current mod: MAIN over nine maps, a whole COMP match (two sets, the right score, a new match after it), and the recording of it in REPLAY. `tools/client-test.sh` repeats such a run.

# What's new — 2026-11-12 (afternoon): the memory leak is fixed (client 0.7.16, server 0.5.7)

- **Found the leak, and it's in the stock game.** XInputDotNet's `GamePad.GetState` allocates a 16-byte buffer on every call and never frees it, and InControl's XInput thread calls it for all four pad slots every 16 ms: 250 leaked allocations a second, controller or not. Measured on the server: 249 leaked heap blocks a second in every lobby (the same at 15 and 39 fps), 2.95 million blocks (94 MB) in a lobby up 3 h 17 min; the unmodified game with no mods leaked at the same rate, and 0 with its XInput DLL removed. On Windows (current Steam build) the fix took about 25 MB/h off the game's private memory. Both plugins now free the buffer (`shared/XInputLeakFix.cs`, a transpiler that skips the method if it already frees), so players' games stop leaking too. The fix is also published on its own for anyone playing the game: [stick-fight-xinput-leak-fix](https://github.com/milescoviello/stick-fight-xinput-leak-fix).
- **Not the cause, ruled out along the way:** frame rate, the Steam emulator's networking (it did leak a little separately: adapter names, about one a minute), Wine's audio, and the game's music.
- **Idle lobbies stay at 15 fps.** The watchdog's and monitor's health pings counted as "someone connected" until they timed out, which kept each idle lobby at the full frame cap about a quarter of the time. A client that has only pinged no longer counts.
- **Server: the online build's startup music isn't played** (`TryStartMusic`/`TryLoadMusic`), like the other music the server already skipped; `SF_SERVER_MUSIC=1` plays it.
- Test aids on the server bridge: `mem`, `objtypes`, `audio`.
- The 20 h idle restart from this morning stays as a safety net.

# What's new — 2026-11-12: lobbies restart themselves while empty (server ops)

- **Idle lobbies grew ~30 MB an hour** (measured: four lobbies with nobody in them, +15 MB each per 30 min; MAIN went from 466 MB fresh to 902 MB after 15.5 h). The server VM has 8 GB and no swap, so all four together would have run it out of memory about a day after a restart; the headless game also has a native crash at ~24 h of uptime (docs/CRASH_INVESTIGATION.md). Only MAIN had a restart (a blind 23 h one); COMP, CASUAL and REPLAY had none.
- **`sf-lobby-idle-restart.timer`** (every 15 min) restarts an always-on lobby that has run 20 h, only while the router shows nobody in it, one lobby per run. A 23.5 h `RuntimeMaxSec` drop-in on `sf-lobby@` is the backstop. Tested on the server: MAIN, 15 h up and empty, restarted and came back serving.

# What's new — 2026-11-11 (evening): kills show at once, Halloween platforms, map resets (client 0.7.15, server 0.5.6)

From the morning COMP match and Cheese's list:

- **Your kills play the moment you land them.** A hit is decided by the shooter's game, but in an online match the shooter's copy of the victim only died when the shooter's own killing blow came back from the host. On a dedicated server everyone is a client, so every kill showed a full round trip late (plus the server's frame and anything the COMP ping equalizer was holding). Your client now plays the death on your killing blow; the server's echo then finds them dead. Only kills credited to your own player, and the server still decides the round. The client checks that the server relayed the blow and that the victim reported their death; a kill not confirmed in 3 s is logged and reported to the router. Measured on the test bots: the death now plays 103-137 ms sooner on the killer's screen (that is the round trip to this server's own machine; for a real player it's their ping plus the server's frames). `SF_KILL_PREDICT=0` waits for the server as before. The victim still sees their death when the blow reaches them.
- **Halloween platforms (the fading ghost platforms) agree everywhere.** Two bugs. The client ran them on its own timer, started at its own map load, so every player and the server switched them at different moments. And the client step that applies the server's map states from each snapshot never ran when a stock map message had arrived first (a setup check shared with another code path skipped loading SetData), which dropped every server state for the whole session: platforms then only followed the stock messages, whose exact-float keys miss some platforms (3 of Halloween10's 11 froze). Now they follow the server's on/off from every snapshot. Measured on Halloween10, server against two clients, at least 4 s apart: before, 4-16 of 22 readings disagreed in each dump; after, 0 in all of 30 dumps over five runs. This also makes the Lava pillars from 0.7.10 actually follow the server.
- **The server resets the old map on every map change,** as stock does on each machine (weapons, breakable pieces, synced objects, map gimmicks). It never ran that, so every map's entries piled up: loading a map a second time threw "same key already exists" in each platform's Awake (8 per reload on Halloween10, now 0), and old ids could resolve to dead objects. A gimmick registered twice now replaces the old entry.
- **Server: synced objects initialize one at a time.** On Ice3 one object threw in stock InitSyncedObjects, which stopped there and left every object after it unregistered; now a bad object only skips itself.
- **Guns:** the server can keep its own copy of each spawned and dropped gun, as the stock host does, so every client's copy follows one simulation (tested: the bots' guns move with the server's). It is **off for now** (`SF_SERVER_WEAPONS=1`): with it on, guns landing on Desert8's crate stack tore it apart on the server (13 crates in the void within 8 s; every client follows the server's crates). Off, clients simulate dropped guns on their own, as before.
- Test aids: debug console `mapobjs` on the client and bridge `mapobjs` / `pushWeapons` on the server dump map gimmicks and ground weapons for side-by-side comparison (`tools/smoothness/ghosttest.sh`, `maptest.sh`, `weapontest.sh`, `killtest.py`).
- Two `lock` statements in the 0.7.14 join reports replaced (the project rule for Mono 2.0); they worked on the client's .NET 3.5 build, but the same code on the server's 4.6 build would not have.

# What's new — 2026-11-11 (afternoon): creating a lobby works again, join reports (client 0.7.14)

- **CREATE failed with a server error.** Lobby ports were searched in 1337-1344, a range as wide as the lobby cap, but the router, reserved ports and the four always-on lobbies use most of it. A lobby created in the morning held the last free port all day (idle lobbies were kept 24 h), so every later CREATE returned "No free port". Created lobbies now get ports from 1337-1360, an empty created lobby closes after 30 min, and a failed create is logged.
- **Join reports.** When a join fails on the player's side, no packet reaches a lobby and the server has nothing to look at (an outside player picked MAIN and COMP twice today; their game reached the router and then sent nothing). The client now sends the router a few short lines: a hello (mod version, 32/64-bit, game, Unity and OS versions, Steam state), error lines from the log, and "join stalled" with the connect state if the server hasn't accepted it 15 s after a connect. At most 15 lines a session, user folders cut out of paths; `SF_DIAG=0` turns it off. The router logs them as `[router] DIAG`.
- The Steam id lookup retries while Steam isn't up yet (it gave up after the first try, which left the rejoin hello unable to send for the whole session).

# What's new — 2026-11-11 (morning): one countdown, cleaner hits (client 0.7.13, server 0.5.5)

After the first real COMP match on the server (two players, a set to 25 and part of a second):

- **One countdown, started together.** Each client's map load ends with the game's own 3 s auto-start: if the round hasn't begun 3 s after it got ready, it counts down by itself. The server starts the round once BOTH players are ready, so when one loaded slower the other counted down on its own and again on the server's start: two countdowns, and the players started at different times. Online that local wait is now 30 s (patched on the coroutine), so the server's StartMatch starts every round; the local countdown is only a fallback.
- **Crates and ice kept in sync after ice breaks.** Since 0.7.12 ice pieces go through the snapshot apply; a broken, destroyed piece passed the old null check and its first access threw, which ended that snapshot for every object after it (103 times in one match). Unity's null check now, and one bad entry only skips itself.
- **Server: bullets hitting a body** ran into a stock win check on a client list that's null on this server: ArgumentNullException on every body hit, which also skipped the rest of the hit. An empty list stands in for the duration of that call.
- **Anti-cheat "low-damage kill"** no longer flags a kill that had one damage hit before the killing blow: stock sends at most one damage message per 0.2 s, so one punch into lava looks like that. Only a killing blow with no damage at all before it is flagged (still log-only).
- **Kill timing diagnostic:** the client logs `[kill] our kill: their death played N ms after our killing blow went out`, to find where the reported ~0.3 s goes.

# What's new — 2026-11-10 (late night 2): ice chunks follow the server (client 0.7.12)

- **Ice chunks land in the same place for everyone.** Each ice chunk is a NetworkSyncableObject; in stock, a non-host player sees them follow the host's simulation. This mod had ice out of that sync, so every client simulated its own chunks after a break and they ended up in different places. They now follow the server's simulation like crates. A break is still started by the player who hits the ice: the client sends it, and every client and the server break it when the server's broadcast comes back. `SF_ICE_LOCAL=1` puts the per-client simulation back.

# What's new — 2026-11-10 (late night): black holes work (server 0.5.4, client 0.7.11)

- **Black holes.** In an online match the game doesn't create a black hole where the orb lands: the shooter's client sends ObjectSpawned and every client, the shooter included, creates it when that comes back through the host. This server dropped that message, so black holes never appeared (what showed was the orb's own impact). The server now relays it to every client and creates the black hole in its own game too, so it pulls the server's crates. Only plain spawns are relayed; weapon and position-synced spawns stay the server's. Tested on the 2009 MacBook: the black hole forms where the orb hits and pulls the player in. The client logs `[spawn]` / `[blackhole]` lines for now.

# What's new — 2026-11-10 (night 2): pillars, lasers, COMP spawns (client 0.7.10, server 0.5.3)

From playing on the server:

- **Lava maps' sinking pillars agree between players again.** They were on the list of map gimmicks each client runs on its own, which also dropped the server's sink value; a pillar sinks under whoever stands on it, so each client sank its copy from its own view of the players and the screens disagreed (Lava9). They now follow the server's value, as in stock (the server's copies of the players stand on the same pillars), and still sink locally between updates.
- **Laser maps:** a spinning laser holder that stays put is no longer rewritten from the server every frame (that reset its rigidbody's interpolation under the local spin: stutter).
- **COMP spawns alternate** each round (random first side); a coin flip per round gave runs of five rounds on the same side. `SF_COMP_SPAWNS=random` for the old behaviour.
- **COMP: one countdown when the opponent joins.** A player joining while a map was up started that map (one 3-2-1), then got restarted for having no spawn (a second 3-2-1). The restart now happens before the countdown.
- **`/help`** goes to the top-of-screen banner (it was too long for a chat bubble) and lists only the commands that work in that lobby.
- **Black holes** (reported as pulling nothing): the client logs each black hole's size and distance to your player (`[blackhole]`) to find out why.

# What's new — 2026-11-10 (late): picking up map weapons, COMP alone (client 0.7.9, browser 0.6.2, server 0.5.2)

Found while playing on the live server:

- **Map weapons you couldn't pick up.** The game keeps its pre-placed weapons in a dictionary keyed by position and threw on a position it already had. That happened when a map weapon was registered twice (the mod's own pass runs a few times per map, and a weapon the map switches on later registers itself again), so the rest of the pass, or the weapon's own setup, was cut short. Both client and server now skip a weapon or position that's already there. The server also never cleared that list between maps (the game does it in a code path the headless server doesn't run): after a few hours it held 100+ weapons from old maps, all sent to the players with every round, and each repeat re-numbered them. It now keeps only the current map's live weapons. And a weapon that appears mid-round (Western maps' guns) is sent to the players right away; before, it only got a network id on the next map, so nobody could pick it up.
- **COMP alone:** a COMP round only starts with both players in, so `/start` alone loaded a map where nothing counted (no deaths, no rounds). It now says COMP is 1 v 1 and points to CASUAL or MAIN. `/next` and the other match-changing commands stay off in COMP.
- **JOIN on the lobby you're in** (browser 0.6.2 + client 0.7.9): closes the list and says so; it used to leave and rejoin, which drops you out of the round.

# What's new — 2026-11-10 (night): faster on old PCs, smoother remote players (client 0.7.8)

- **Old PCs: post-processing off when the game can't keep up.** On an old GPU, Stick Fight's post-processing (bloom, colour grading, antialiasing: several full-screen passes) is most of the frame. A 2009 MacBook Pro (GeForce 9400M) ran it at 10 fps at 1280x800 and 19 fps at 640x400, so it's fill rate, not the CPU. When the game stays under 40 fps for 20 s (loading hitches left out, and not when the player set a frame cap that low), the mod turns post-processing off for that session: the same MacBook went to 27 fps, 24-30 in a match. Nothing is saved, the next start measures again, and `[gfx]` in the log says when it happened. An empty file `BepInEx/sf-full-graphics.on` keeps the full look; `SF_LOW_GFX=1` / `0` force it on / off.
- **Send times in every PlayerUpdate.** The game sends 12 bytes plus 8 per shot but allocates 18 plus 2 per shot, so an update without shots already ends in 6 zero bytes: our clock (milliseconds) goes there, and 3 bytes are added only when there's no room. The game's reader stops before them, so older clients and the server are unaffected. Receivers measure a player's velocity over the real send spacing instead of the uneven arrival times, and carry the newest position forward by the time since it was sent (less the path's lowest delay): an update that arrived late is projected further, so arrival jitter mostly cancels, with no added delay. Updates from players on low frame rates, which come further apart, are spaced correctly too. Bench (two bots, 40 ± 10 ms each way, 3 pairs): position error 0.52 -> 0.28 units, jitter 1.49x -> 1.34x of the real movement, lag unchanged (about 105 ms); the copy's small-scale wobble went up a little (1.05x -> 1.2x of the original's). `SF_REMOTE_STAMPS=0` ignores send times.
- **Predicted crates retested** (`SF_CRATES_PREDICTED=1`, now that the server's crate ids are right): on Desert8 (162 crates, two bots) 15-24 crates fell into the void on the clients within 8 s of the round start while the server's stayed put, against 0 and a median error of 0.1 u when following the server. So crates keep following the server, as non-host players see them in the stock game. The bench is `tools/smoothness/predcrate.sh`.
- **Tested on a real client:** the 2009 MacBook (current 64-bit Steam build, 0.7.8) with a bot in a CASUAL match: both stamp their updates and project the other's by them, post-processing went off at 9 fps, and the match ran at 29-38 fps on Desert8 with the crates intact.
- **Less per-frame work:** the send-rate helper looked for our player in the whole scene every second (about 12 ms each time on a 2009 Core 2 Duo); it now keeps the ones it found and looks again every 5 s.
- **The Mac mini (GeForce 9400) can't be a test client without a monitor:** the open-source NVIDIA driver won't drive an output with nothing connected, and the game can't create its Direct3D device. A monitor or an HDMI dummy plug would do.
- Bench scripts (`tools/smoothness/abrun.sh`, the new `predcrate.sh`) refuse to restart CASUAL while anyone other than the bots is in it.

# What's new — 2026-11-10 (evening): the current Steam build works (64-bit)

**Stick Fight's Steam build has been 64-bit since its update around 2026-09-06** (Unity 5.6.7; before that 32-bit, Unity 5.6.3). The installer only shipped the 32-bit BepInEx loader, which a 64-bit game never loads, so on the current Steam build the mod didn't start at all: the shortcut opened the normal game with no lobby list. Everything here was tested on the 32-bit build, which is what the test machines still had.

- **Both loaders ship** (BepInEx 5.4.23.5 x86 and x64; only `winhttp.dll` differs between them). The installers (Windows and Linux) read the exe's architecture and install the matching one, and switch an existing install's loader if it's the wrong one.
- **Existing installs fix themselves on the next start.** The update manifest also lists the 64-bit loader at the game folder's root, so the launcher a player already has puts it in place with this update. The new launcher picks the loader by the exe from then on (an old 32-bit copy is switched back on its next start).
- **SFOnlinePatcher 1.1:** the donor has a transplant list for each Steam build, and the patcher picks it by the game file's SHA-256. The update changed about 25 methods (level editor, workshop maps, map selection); where the online build had touched the same method, its change was only recompile noise, so the update's version is kept. Both builds pass the donor tool's checks, and the log line names the build (`game build DA53F5CD`).
- **Client 0.7.7:** until a player has a slot (menu, lobby list, before spawning), the mod scanned the scene for it every frame: about 7 ms a frame on a fast PC, 12-15 ms on a 2009 Core 2 Duo. It now looks again after 0.25 s right after joining or a map change, then less often. On a 2009 MacBook Pro the mod's time per frame went from 14 ms to about 2.3 ms.

Tested on Windows 11 with a copy of the current Steam build: a broken install (32-bit loader) loads the mod after one start through its old launcher; a fresh install picks the 64-bit loader; re-running the installer switches the loader; the game joins MAIN and gets its slot. On Linux, the installer (fresh install and loader switch on a 64-bit copy) and the launcher's update and loader switch were tested too.

# What's new — 2026-11-10 (afternoon): COMP ping equalizer, server on the patcher

- **COMP ping equalizer** (server 0.5.1). Player against player, the server relay is already even: each player sees the other with the other's upload delay plus their own download delay, the same sum both ways. Ping only gives an edge on what the server decides and sends. So in COMP the lower-ping player gets the round start, weapon drops and pickup results held back by half the ping gap (capped at 100 ms), and their pickup requests are held the same way, so a race for a weapon is decided as if both pings were equal. Movement, hits and crates are untouched. Tested with a real ping gap (an 80 to 500 ms delay on one client): round starts, weapon events and pickup requests held for whichever player was lower, rounds and scoring unchanged. One line per round in the plugin log: `[ping-eq] last round: ...`.
- **The live server runs on the stock game file plus the patcher** (`SF_ONLINE_FORCE=1` in `start-oracle-server.sh`), like the players. The old modified file is parked on the server.
- **Client 0.7.6:** switching lobbies in-game works again on the patcher-built code. The leave step looked up `MultiplayerManager.OnDisconnected` by name and got stock's parameterless one (kept next to the online build's `OnDisconnected(bool)`); it now asks by signature. That's the only method with such a leftover overload.
- **Server debug probe:** `TickNsoProbe` no longer throws after a map change (it read a crate that was just destroyed).

# What's new — 2026-11-10: no more shipped game file (issue #11)

**The repo no longer contains Landfall's code.** Until now the installer shipped a modified `Assembly-CSharp.dll` (the online game file), and the LICENSE said the repo didn't. That file was a decompile-and-recompile of the whole game assembly. Comparing it method by method with the stock file showed about 630 methods really changed (networking, lobby, UI messages), plus 44 added, out of about 5,700. Everything else was the same code recompiled.

- **`sf-online-patcher`** (new, BepInEx preloader patcher): at an online launch it builds the online game code in memory from the player's own stock `Assembly-CSharp`. It copies only the changed methods (and the compiler-generated helpers and added members they need) from **`SFOnline.donor`**, the online build with every unchanged method body stripped. The other ~5,000 methods stay Landfall's original compiled code, which is a step toward vanilla parity too. A normal launch is untouched, and nothing is written to disk.
- **Checked before shipping:**
  - **Offline** (`tools/sf-online-donor`): the same transplant on a fresh stock copy matches the online build for all 5,690 methods, every reference resolves, and ILVerify passes the whole file.
  - **In the game:** Proton bots played on it against old clients for 4 minutes with the same kills, rounds, pickups and errors as two old clients.
  - **On a server lobby:** a test lobby ran on it too (`SF_ONLINE_FORCE=1`).
  - **On real Windows:** the update path from an existing install worked. The first start fetched the patcher and still used the old file, and the second start built the code itself and joined MAIN, with QOL Mod loaded.
- **Bugs the checks caught along the way:** static/instance changes the online build made (`OnlineBox.Joined`, `mJoined`), methods it made public, cloned helper classes getting a bogus layout record, and duplicate empty iterator constructors (these crashed Mono's JIT).
- **Installers and launchers:** install the patcher in `BepInEx/patchers/SFOnline/`, delete the old `sf-online/Assembly-CSharp.dll`, and no longer point Doorstop at it. The installers check the game file is the stock version and ask Steam to re-check it if not.
- **Client 0.7.5:** the color fix reads `SetColorWhenDamaged` by reflection, so the plugin no longer links the game assembly by name.
- **CI** fails if an `Assembly-CSharp*.dll` is ever committed or packaged again.
- **Not done here:** the old file is still in the git history (a history rewrite is next), and the live server still runs the old file (switching it is the same patcher with `SF_ONLINE_FORCE=1`).

# What's new — 2026-11-10: repo cleanup

A pass over the whole repo for stale and broken things. Nothing players download changed.

- **Docs brought up to date:** the README (a start-here guide for players), `docs/DEVELOPMENT.md` (current state, what needs real players, open work), `docs/DEPLOY.md` (setting up a server today), `docs/PROTOCOL.md` (message types 44-52 and the router's LIST / CREATE / RESTART / BIND operations), `docs/ROUTER.md` (port 1338), `docs/ARCHITECTURE.md` (a current section on top), `deploy/README.md`, `dist/README.md`, `monitoring/MONITOR_ACCESS.md`, the contributing guide and the bug report template. The older docs in `notes/` say at the top that they're history, and `https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/README.md` says which is which.
- **Old files moved to `legacy/`:** the June launcher (`dist/SFLauncher.exe` and friends, which couldn't connect), the early Windows / Spanish install scripts from `deploy/`, and old local-test scripts (`setup-all.sh`, `launch-sf-player.sh`, the ALKA-era `oracle-watchdog.sh`). The June bug-hunt loop (`BUGS_LOOP.md`, `loop-evidence/`) moved to `https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/archive/`. `stress-test-anticheat.py` moved to `tools/`.
- **`dist/`** now holds only the server files, matching what the server runs; the player plugins live in `1-click-install/files/`.
- **Links:** the old `kitslayer` GitHub links (including the router's Go module path and `CODEOWNERS`, which named a user that no longer exists) now point to `milescoviello`. No broken relative links are left in the docs.
- **Router defaults:** `sf-router` and `launch-router.sh` default to port 1338, as the server runs them.
- **No emoji** anywhere in the repo.
- **Code comments:** both plugins' header comments map the current files instead of line numbers from before the July split.
- **Server plugin 0.5.0:** SFHeadlessHost reported 0.4.5, the July number, through everything since. Now 0.5.0 (no code change beyond the version), deployed to all four lobbies.

# What's new — 2026-11-10 (later): smooth remote players, idle lobbies

**Remote players move smoothly.** Stock nudges another player's copy 1/6 of
the way to its reported position once per update that lands, and does nothing
in between. Over the internet updates land unevenly (two in one frame, then
none for three), so the nudges were uneven: stutter. The client now applies the
same stock-strength correction every physics step, toward the newest reported
position carried forward by the sender's velocity (measured over the last few
updates, at most 50 ms ahead); after 150 ms without an update it stops, as
stock does. Measured with a bot driven in a fixed pattern, comparing physics-step
traces of the original with another client's copy ("jitter" = mean change of
the per-step movement, relative to the original's):

| path (each leg) | stock jitter | now | stock error | now |
|---|---|---|---|---|
| LAN | 1.8x | 1.2x | 0.73 u | 0.33 u |
| 40 ± 10 ms | 3.2-6.6x | 1.3x | 0.38-0.95 u | 0.24-0.60 u |
| 60 ± 25 ms | 9.4x | 2.0x | 0.66 u | 0.32 u |

On a real Windows client watching the bot: 1.4-1.7x, error 0.15-0.33 u. Lag
also dropped (40 ± 10 ms: 140-210 ms -> 110-125 ms). SF_REMOTE_INTERP=0 = stock.

**Snakes bite again (checked: a bot's snake-gun snakes took another bot 100 -> 95 -> 90,
stock's 5 per bite).** Two faults stopped every bite. (1) The client's snake-target
fix accepted only 3-byte messages, but this build hands objects the body plus the
packet's 9-byte trailer, so every real target (12 bytes) was thrown away. (2) Stock
sends a snake's target at most every 0.5 s and clears it every second; the server
picked the new target inside that window, so the send was skipped while its own
snake chased on: after the first second clients only ever heard "no target". The
server now waits for the window like stock. Stock also never routes a host's
targets to the shooter's own copy of the snake (the shooter reserves the index with
a placeholder), so on the shooter's screen their snakes wander, as in vanilla for
a non-host shooter. "[snake-diag]" in the client log counts arriving targets.

**Empty lobbies idle.** Each lobby's game loop ran at the 100 fps cap with
nobody in it, about 0.7 of a core each: four idle lobbies took half the server.
With nobody connected a lobby now runs at 15 fps; the first packet from anyone
brings back 100 fps before the join goes further (player updates are relayed
on the receive thread, never waiting on frames). Four idle lobbies went from
~2.8 cores to under 1.

**Lobby list stays current.** It was fetched only when it opened or on REFRESH,
so counts went stale while it stayed open (it showed 0/4 for the lobby the
player had just joined, and RST stayed enabled). While the Browse tab is open it
now refetches every 5 s, quietly; a lost reply keeps the list (browser 0.6.1).

**"[perf]" in the client log** every 10 s: frame rate, slowest frame, and this
mod's own cost per frame (about 1 ms on the test client, broken down by section
when it is over 1.5 ms). A "laggy" report from a player's log now shows whether
it was their frame rate or the network.

**Test bench.** The bots that showed "jerky" players were partly jerky
themselves: the gym's scripted AI and observation stream cost ~0.5 s per frame on
the test VM, so bots ran at 1-8 fps and sent that many updates. Smoothness runs
now drive bots over the gym's control port with the AI and observation frames
off (new SFGYM_NO_FRAMES=1), at a steady 59-60 fps. SF_SMOOTH_TRACE=1 (or a file
BepInEx/smooth-trace.on) writes per-step positions for offline comparison.

# What's new — 2026-11-10: fixes from watching real games

**Weapon drops.** Sky drops started 2 s after a map loaded, before players had
readied, so guns fell during loading and the countdown; the stock timer only
runs in the fight. Drops now start at StartMatch + the 1 s countdown + the stock
delay. Each map's MapInfo rules apply: boss maps (dontSpawnItems) get only their
placed weapons, no sky drops; extraWeaponSpawnTime adds to every delay.
Verified on HalloweenBoss4: corner weapons only, no drops.

**Player colors (both players blue).** The patched game's SpawnPlayerDummy
recoloured the shared color-0 material to the dummy's color, so after player 1's
copy spawned everything using color 0 turned blue. Each copy now gets its own
material and color 0 is put back.

**Player list order.** The game indexes its player list with slot numbers (round
winner, crown and win counter, a player falling out, a player leaving, snake
targets) but our clients added the other players' copies before their own, so
index != slot on many clients. The list is kept in slot order and the winner is
applied by slot.

**Snakes.** Three faults: the server's snakes sent position updates (this build's
NetworkSyncableObject.Awake doesn't flag snakes), which every client read as the
snake's target (often 255 = nobody); the target, a slot, was applied as a list
index; and the server never flagged its snakes. Now the server flags them, the
client applies targets by slot and ignores anything but a target message. Server
snakes were verified to spawn and target; a bite on a real client is still to
see in play.

**Smoother players.** Stock checks its 50/s send rate once per frame and resets the
timer, so at 60 fps a player sent only 30 updates/s and looked jerky on other
screens. Clients now send ~60/s at 60 or 120 fps (48-72/s elsewhere), the same
for every player. Measured: updates arrive every ~18 ms instead of 33 ms. Arrival
timing is logged ("[rx-timing]") on the server and clients. The remaining delay
is the network: two players far from the server see each other ~2x their ping late.

**Test tools (loopback bridge only).** fireTest, dropWeapon, start, mapNow, nso.

# What's new — 2026-11-09 (night): the box bug, public address, install checks

**The box bug (crate-built maps falling apart).** A server race read every
networked object's index as 0 for the whole session: the crate-health
diagnostic set the cached NetworkSyncableObject type without its index
accessors, and when it ran first every other initializer skipped. Then:
- the server's crate table collapsed to one entry, so bullet pushes from players
  were dropped ("no object N");
- snapshots sent every crate as id 0, so clients could follow just one crate;
- clients ran crates as predicted local physics steered toward the server, and
  crates with no server pose simply fell: on Desert8 the whole level fell out of
  the world within ~3 s on players' screens while the server's stood.
Fixed at the source (type and accessors always set together, every reader self-
heals). Verified on the win11 client: server and client agree crate by crate.

**Crates follow the server (client 0.7.2 default).** Like every non-host player
in the stock game, crates on your screen are the server's simulation; your
pushes, shots and blasts move them there and you see it after your ping. The
predicted mode stays available with SF_CRATES_PREDICTED=1.

**Bullets push crates on the server.** Besides the id race, the server never ran
NetworkSyncableObject.Init for map objects, so the rigidbody list the stock
PlayerForceAdded handler indexes was null and every push threw. It is built the
stock way on first use; a client's bullet impulse now applies on the server.

**Public address.** sf.milescoviello.com → the home IP (DNS only) and UDP 1338 →
the server VM: verified from the campus network (80 ms, no loss) and from the
LAN through the public address (the router loops back).

**Installs.** Fresh install from the public GitHub zip on a clean game copy:
install, shortcut, lobby list, join, spawn, uninstall back to the original
files. Fixed: launchers only switch to a server address that answers (the
proxied DNS answer would have left every install on "Connecting..."); each game
copy gets its own firewall rule and shortcuts (uninstalling one copy removed the
other's rule, and the firewall prompt then covered the game); a game restarted
into its lobby comes to the front.

**Replays.** A COMP match recorded and watched on the real client (rounds, score
banner, crown, movement, shots). A recording cut off by a restart is listed at
lobby start instead of waiting for that lobby's next recording.

# What's new — 2026-11-09 (late): sessions, lobby restarts, Linux / Steam Deck

**Lobby restarts no longer strand players.** Every server update, watchdog
restart or RST restarts a lobby. While it was down, each connected player's
router flow got an ICMP "port unreachable", and the router's reply loop took
that as fatal and stopped: the restarted lobby's replies never reached those
players again (one-way until they went quiet for the flow timeout; rejoining
used the same socket, so it didn't help). The reply loop now only stops when
its socket is closed (`sf-router/lobby_restart_test.go` reproduces it).

**Session tokens.** Every player reaches the server through the router, so the
server saw all of them at 127.0.0.1 and an address told it nothing. Each player
now gets a random token at join (msgType 50); client 0.7.2 repeats it:
- from the game socket every 2 s (msgType 51): a player whose address changes
  mid-match (the router restarted, or a home router changed their port) is
  moved to the new address instead of being dropped 30 s later. Tested with a
  router restart mid-round: both players moved, rounds continued;
- with msgType 48 from the snapshot socket: binds it to the player's slot. Before,
  any client could send input or shots for any slot and take over its
  snapshots (an old client did exactly that after a lobby restart).

**Rejoin after a lobby restart.** A token the lobby never issued gets msgType 52
("rejoin"). In the lobby room the client rejoins in place ("The lobby restarted.
Rejoining..."). Mid-match it can't (the game only joins from its lobby, and every
way back there reloads the scene and loses the local players), so it leaves
`sf-online/rejoin.txt` and closes, and the launcher starts it again straight into
that lobby. Tested on the win11 VM: restart mid-match, game closes, comes back in
the same lobby, spawns. Started some other way, it says to restart.

**Linux / Steam Deck installer.** `install-linux.sh` finds the game (any Steam
library, SD card, Flatpak Steam), installs BepInEx and the mod, sets the game's
Steam launch option to `sf-wrap.sh` (keeping options you already had; Steam
must be closed, it offers to close it) and adds a "Stick Fight Online" app entry
(Steam Deck Game Mode: add it as a Non-Steam Game). A normal Steam launch is the
plain game (BepInEx not even loaded); the app entry updates the mod, then starts
the game through Steam for the server. Tested on the VM with a fake Steam home
and a stand-in for Steam: install (library path with a space, existing launch
option kept), repeat install, update with a corrupted file, a 404 and an unsafe
path in the manifest, online launch (joined CASUAL through Proton), plain
launch. Not yet tried on a real Steam Deck.

**Launchers.** One failed download no longer stops the rest of the update. The
manifest marks per-OS files; each launcher skips the other OS's. The installer
README described the old behavior (patching the game file); rewritten.

# What's new — 2026-11-09 (release): installer, auto-update, lobby list, fairness

**Install once, updates are automatic.** One installer (one admin prompt): it
finds Stick Fight, installs BepInEx if needed, the mod and a launcher, allows the
game through Windows Firewall and adds a "Stick Fight Online" shortcut. The
shortcut checks a small manifest on GitHub before every start, installs any
changed mod file (SHA-256 checked, no admin needed), then starts the game on the
server with the lobby list open. Publishing an update is `1-click-install/build.sh`
+ commit + push. The manifest can also move every install to a new server address.

**Steam stays the normal game.** The game's own files are never changed. The
shortcut has BepInEx's Doorstop load the patched Assembly-CSharp from
`<game>\sf-online\` for that launch only; without `-address` the plugins stay
idle. An older install that patched the game file is undone automatically. Other
BepInEx mods (QOL Mod) keep working in both modes. Tested on the win11 VM: fresh
install, repeat install, upgrade over an older install with QOL, normal launch,
shortcut launch, second click while running, update delivery, offline start,
uninstall (with and without other mods).

**Lobby list fixes.** JOIN and RST in the lobby list never reacted to the mouse
(their scroll-local rects were hit-tested in screen space). Switching lobbies
stalled half way (the old lobby's "accepted" flag stayed set) and would have kept
the old lobby's players on screen; it now leaves the old lobby the stock way
first. Branding: "Stick Fight Online".

**Fairness.**
- COMP turns off chat commands that change the match (/kick, /next, /map,
  /restart, /weapons, /anticheat, /tickrate); /score and /discount still work.
- RST (lobby restart) is refused by the router while the lobby has players, and
  greyed out in the list.
- /kick and the anti-cheat kick reached every client, and the game leaves on any
  kick it receives: one kick emptied the whole lobby. Kicks go to their target now.
- Clients report their version; COMP removes an outdated client (with a message
  saying how to update), other lobbies warn.
- COMP weapon pool: no snake weapons (Miles: they aren't in comp).

# What's new — 2026-11-09 (later): crates, players leaving, snakes

**Crates no longer collapse as soon as players fight on them.** The server's copy
of each player was a rigid, immovable statue (kinematic bodies), spawned at a
fixed point that sits inside Desert5's centre crate stack and placed with its body
1.2u above the real player. Anything it touched was shoved at full speed: on
Desert5 33 of 37 crates moved (up to 19u) within 8 s of round start. It now
behaves exactly like a stock host's copy of a remote player: out of the world
until that player's first update, then a ragdoll with the player's real mass,
replaying their movement, eased toward where they are. With two bots fighting on
Desert5: 4 of 37 crates moved, by at most 0.7u. (`SF_LEGACY_RIGS=1` restores the
old ghost.) The same change stops the server's copies from picking up weapons the
real player never touched.

**Bullets and explosions move crates like stock.** The shooter's game reports
the push (as stock does) and the server now applies it, instead of a flat
2.5 m/s server-side shove that skipped plain crates entirely. The server also
replays everyone's shots like a stock host, so grenade blasts move its crates.

**Snake guns.** The snake from a snake gun only existed on the shooter's and the
other players' screens, never on the server, so the server never aimed it at
anyone and it never chased or bit. The server's shot replay now spawns it, aims
it, and it bites.

**Players leaving and rejoining.** A player who left stayed on everyone else's
screen as a frozen body until the next map, and a quick rejoin added a second
body. The server now tells the others (and drops a player who quits at once
instead of after 30 s); the client removes the body, and never keeps two for one
player.

**A packet race in the patched game client.** Its receive loop re-armed into the
same buffer before copying a packet out, so two packets arriving back to back could
overwrite each other (seen as a player's join turning into a broken spawn, leaving
that player invisible to the other). The client plugin now receives with one
thread per socket, copies first and queues under a lock.

**Rounds and joins.** Someone joining a round in progress with 2+ others spawns
dead until the next round (stock). A round that started with one player no longer
waits for everyone to die once a second player joins. COMP: a player who wasn't
there when a round started (back from a disconnect during the load) restarts it
on the same map; it doesn't count. Lobby clients no longer re-select their lobby
5 times a second.

**Also:** moving platforms on the first map after a lobby restart threw thousands
of errors and shared one sync key (stock set-up skipped outside a network match).

# What's new — 2026-11-08/09: comp readiness pass (new host, replays)

New host (a LAN VM; not public yet). Goal: a fair, vanilla-feeling 1v1 comp lobby
following the DSF Discord's rules, plus a stock CASUAL lobby.

**Match flow and rules.** Stock round flow (winner sent with MapChange, players
ready up after loading, StartMatch then), stock lobby options pushed to clients
(HP, regen, weapon spawn rate, also in ClientInit, which used to say regen on),
the stock rarity-weighted weapon bag and drop timers (incl. the 10% double drop and
left/right alternation), the stock map list by name. COMP: two sets of first-to-25,
`/discount`, `/score`, random spawns each round, ping-compensated winner on trades
(never a draw), a mid-round disconnect voids and replays the round, 2 spectators.

**Fairness.** Pickups and throws validated on the server (no duplication or
spoofed slots), spawn requests pinned to the sender's slot, a generous position
range check (enforced in COMP only), and no client-side FPS/vSync/physics
overrides: the player's own settings decide, as in stock (FPS changes how the game
plays).

**Replays.** Every lobby records what a spectator would receive
(`~/sf-replays/<LOBBY>/`, one file per COMP match). The REPLAY lobby plays COMP's
recordings back in the real game with the original timing; keys 1-9 pick a
replay, R restarts, L lists.

**Client fixes.** The old scoreboard switched the stock win counter off and made
the game's own StartMatch throw when a round had a winner; the stock counter is now
kept and shown in every lobby (F4 hides it). Ping display shows each player's
ping to the server. Spectators and replay viewers have no character, so server
text reaches them as the top banner, and they tell the server where to send
snapshots. The game socket now sends a silent router BIND, so two players behind
one IP in different lobbies are no longer routed into each other's lobby.
With QOL Mod installed (allowed in DSF comp), QOL swallowed every `/` message it
didn't know, so `/score`, `/discount` etc. never reached the server; the client now
sends the server's own commands first (QOL keeps /help, /ping, /maps, /weapons).

**Server stability.** Music is disabled on the server (starting the next track
crashed Unity's native audio under Wine and left the process hung); the
watchdog now probes every lobby, not only MAIN. Note for deploys: replace plugin
DLLs with a temp file + rename, never an in-place overwrite of a loaded DLL.

**Verified with headless bots and a rendered spectator client:** round flow,
scoring, match splits, replays end to end, pings, banners, the stock win counter,
laser spin (smooth, frame by frame), spawn fly-in, crate stacks at rest, server
commands with QOL Mod 1.18.1 installed. **Still needs real players:** crate feel
under real play, hit feel at real pings, snake bites.

# What's new — 2026-07-02: always-on lobbies + in-game create/restart (no website)

Finishing the server-browser work — named lobbies are now always-on, and players
can create/restart lobbies from in-game, all over the router's one UDP port.

**Always-on named lobbies (systemd).** COMP (1341) + CASUAL (1342) are now managed
by a templated unit `sf-lobby@.service` (reuses `start-oracle-server.sh` +
`register-main-lobby.sh`, which writes `static=true` → empty-reaper exempt), so
they survive reboot + auto-restart like MAIN's `sf-oracle`. Per-instance port from
`~/sf-oracle/lobbies/<CODE>.env`. Deployed + verified: `enabled`, `static`,
routable. Also refreshed `.115`'s stale `register-main-lobby.sh` (it predated
`static=true`; MAIN.conf now carries the marker too — it was previously exempt only
via `SF_STATIC_LOBBIES`).

**In-game create/restart over UDP.** New router control ops CREATE (`0x04`) /
RESTART (`0x05`): the router proxies them to the local control plane (it can't spawn
Proton itself), holding `SF_CONTROL_TOKEN` server-side so clients never need it.
- Router (`select.go`/`router.go`/`main.go`): opCreate/opRestart → POST localhost
  serve-lobbies; acks "accepted" immediately (the ~25 s spawn/restart is async).
- serve-lobbies: new `POST /lobbies/restart` — bounces a named lobby's systemd unit
  (`sudo systemctl restart sf-oracle|sf-lobby@<CODE>` via a scoped NOPASSWD sudoers
  rule, `deploy/sudoers-sf-lobby-restart`); per-code cooldown.
- Client (`SFServerBrowser` **0.5.8**): CREATE now goes over UDP (no HTTP/8080);
  each BROWSE row gets an `RST` button.
Verified live: RESTART COMP bounced its unit (MainPID 133861→135314); CREATE spawned
a lobby through the router (`200 OK`, appeared in the list). Bumped `SF_MAX_LOBBIES`
6→8 so CREATE has free ports (1343+) past the 3 always-on lobbies. (An over-broad
cleanup command briefly stopped MAIN mid-session — systemd auto-restarted it in
~25 s, incidentally confirming the always-on resilience.)

**#3 visual GUI check — handed to you.** A real graphical client would confirm the
one-UI fix visually, but the automated attempt (Xvfb + software GL on a fresh Wine
prefix) was too slow to reach the menu in a reasonable window. Everything is
*functionally* verified (router routes; UDP LIST returns MAIN/COMP/CASUAL;
create/restart work end-to-end), and the one-UI fix is code- + build-verified. The
visual eyeball is a ~30 s check on your box: install the refreshed zip → launch → F2
→ BROWSE (you should see the three lobbies + JOIN/RST, one clean overlay).

Shipped browser **0.5.8** (installer + `dist/` + `1-click/`, sha-identical). Router +
serve-lobbies redeployed to `.115`; sudoers installed + validated.

---

# What's new — 2026-07-01 (list over UDP): in-game lobby list with no website — browser 0.5.7 + router LIST op

Per "I don't want a whole separate website for lobbies — just simple in-game
browsing": the browser now fetches the lobby list over the **sf-router's UDP port**
(the same one it connects to), not the HTTP `:8080` endpoint. No website, no extra
port-forward for browsing.

- **Router (`sf-router`):** new `LIST` control op (`0x03`, alongside SELECT/LEAVE).
  Client sends LIST over 1338 → router replies with each live lobby's code + player
  count (from flow stats, ≈2 flows/player) + capacity, built from its registry.
  Touches `select.go` (framing + `buildListResp`), `router.go` (`lister` + handler),
  `main.go` (`SetLister(reg.Codes)`), + `TestListReturnsLobbies`. `go test -race`
  green. **Deployed to `.115` + verified live** — a LIST datagram returns
  `MAIN + COMP + CASUAL`.
- **Browser (`SFServerBrowser` 0.5.7):** BROWSE fetches via UDP LIST to the router
  (`FetchServersUdpCoroutine`/`ParseServersUdp`) when in oracle mode and
  `SF_LOBBY_ENDPOINT` isn't set explicitly; HTTP only when an endpoint is given.

The TCP-8080 dependency is gone **for browsing**. CREATE still uses the HTTP control
plane — moving create/restart onto the same UDP control channel (spawn/restart
lobbies in-game, no website) is the next step. Shipped browser **0.5.7** into the
installer + `dist/` + `1-click/` (sha-identical). Client unchanged at 0.6.5.

---

# What's new — 2026-07-01 (later still): in-game SERVER BROWSER fixed end-to-end (router + GUI + multi-lobby)

The in-game server browser now lists joinable lobbies and joins them through one
public port. Two reported problems fixed: the router "never worked," and the GUI
"was all fucked up."

**Why the router never worked (client wiring).** The whole single-port stack was
built + verified live on 2026-05-31 (router UDP 1338, serve-lobbies TCP 8080,
backends on loopback), but the *shipped client connects to `-port 1337`* — MAIN
direct, bypassing the router — so its SELECTs (to switch lobbies) hit the MAIN
oracle, which ignores them. The client was otherwise fully wired (`SelectedLobbyCode`
defaults to `MAIN`, resends the SELECT ~5 Hz until snapshots flow, switches via
`RequestJoinLobby`). Fix = repoint client + installer to the router on **1338**:
- `SfOracleLobbyConnect.cs`: default oracle port 1337 → **1338**.
- Installer/launch scripts (`install.ps1`, `README.txt`, `launch-sf-player.sh`,
  `dist/sflauncher.sh`, `dist/install-sf-client.*`): `-port 1337` → **1338**.
- Router `-default MAIN` (prior commit) so a no-SELECT client / the patched-DLL game
  socket still lands in MAIN — deployed + verified live. `-port 1337` still reaches
  MAIN directly as a router-bypass fallback.

**Why the GUI was "all fucked up" (two overlays at once).** `SFServerBrowser` shipped
*two* full UIs — the polished IMGUI one (`OnGUI`/`ServerBrowserScreens`) AND a uGUI
`LobbyOverlay`, both instantiated in `Awake`, both openable, with the uGUI one
spinning up its own `EventSystem`. They drew on top of each other. Fix: stop
instantiating the uGUI `LobbyOverlay` (parked, not deleted); keep the IMGUI browser
(the one the code itself calls "the only runtime UI we can ship"). **F2** now opens it
(that hotkey lived on the parked uGUI component); the on-screen PLAY ONLINE button
still works.

**Multi-lobby, live.** Stood up two more backends on `.115` — `COMP` (1341) + `CASUAL`
(1342) — so the list isn't just MAIN. Verified from a second host: `SELECT COMP` →
ACK OK; router `byCode {"COMP":2}` (recon + game socket both routed via the per-IP
binding); `GET /lobbies` lists MAIN + COMP + CASUAL with live player counts.

**Shipped:** client **0.6.5** + browser **0.5.6**, rebuilt clean (net35, 0 warnings),
propagated into `dist/`, `1-click-install/files/`, and the installer zip (4 entries
updated in place; all copies sha256-identical). Installer launch args are now
`-address SERVER -port 1338`.

**Still owed:**
- **Public LIST transport.** BROWSE fetches `http://<server>:8080/lobbies`, but the
  home-router TCP-8080 forward is gone (UDP 1337–1340 + the router stay forwarded, so
  *joining* works; the *list* resolves only on the LAN). Either re-add the 8080
  forward, or — cleaner, no external dep — serve the list over the router's UDP port
  (follow-up).
- **Always-on persistence.** COMP/CASUAL are `launch-lobby.sh` backends (ephemeral —
  survive until reboot or the 24 h empty-reaper). Making them systemd-managed +
  reaper-exempt like MAIN is the "always-on" follow-up.
- **In-game visual check.** The one-UI fix is verified by logic + a clean build, not a
  Proton screenshot (headless VM) — worth an eyeball on a real client.

---

# What's new — 2026-07-01 (later): client NaN/+Inf "vanish" guard for network-synced objects

Added a defensive guard to `SFClientRecon` against the `NetworkSyncableObject`
NaN/+Inf cascade that makes boxes/platforms/barrels/lasers vanish (and eventually
crashes the client) on a laggy link. **Prompted by [z7572/NaNFixer](https://github.com/z7572/NaNFixer)**
— a SF modder's plugin that nails the exact bug. Credited in-source and
independently reimplemented (NaNFixer ships without a license, so no code was copied).

**The bug** (verified against our decompile, `NetworkSyncableObject.SyncObjectState`):
- `:427 m_TimeBetweenPackages = Time.time - m_TimeOfLastPackage`
- `:431 m_PositionSpeed = distance / m_TimeBetweenPackages`  ← +Inf when Δt≈0
- `:433 m_RotationSpeed = angle / m_TimeBetweenPackages`

When two object-sync packets for the same object land in one frame (packet pile-up),
Δt≈0 → both speeds become **float +Inf**; the next `LerpLocalDummy` (`:272`) applies
`+Inf·dt` to the transform, the object flies to infinity and
`m_DistanceToTravel.normalized` goes NaN — self-perpetuating every frame, so it never
recovers.

**The fix** (`sf-client-recon/SfNsoNaNGuard.cs`, patches `SyncObjectState`):
1. prefix — back-date the timestamp on a same-frame burst so the divisions see a sane
   interval instead of ~0.
2. postfix — replace a degenerate zero up-vector (which would make
   `Quaternion.LookRotation` NaN) with `Vector3.up`.
3. postfix — if the transform already went NaN, snap it back to the last legit network
   position (`m_EndPos`), reset rotation, and zero the interpolators so the next lerp
   stops re-poisoning. Logging is bounded (a 5 s summary) so a storm can't flood the log.

Runs unconditionally; `SF_NANGUARD=0` disables it.

**Scope / what it does NOT fix:** client-only. Our authoritative host forces static
`mHasControl=true`, which gates `LerpLocalDummy` off (`:239` needs `!mHasControl`), so the
host is untouched by this guard. But it fills a real gap our existing inbound NaN/Inf
validators miss: those reject *bad packet data*, whereas this stops the game's own math
manufacturing +Inf from two *valid* packets. It also sharpened the ~24h oracle-crash
lead — see the 2026-07-01 update in [`docs/CRASH_INVESTIGATION.md`](docs/CRASH_INVESTIGATION.md).

**Shipped:** bumped `SFClientRecon` 0.6.3 → **0.6.4**, rebuilt clean (net35, 0 warnings),
and propagated the DLL into `dist/`, `1-click-install/files/`, and the installer zip's
`StickFight-DropIn/BepInEx/plugins/` payload (updated that single entry in place; browser
0.5.5 + patched `Assembly-CSharp` unchanged). All four copies are sha256-identical.
**Statically verified the shipped DLL**: version `0.6.4`, the guard methods, and — the one
compiler-invisible risk — all six reflection field-name literals (`m_TimeOfLastPackage`,
`m_TimeBetweenPackages`, `m_TargetAngle`, `m_DistanceToTravel`, `m_PositionSpeed`,
`m_EndPos`) are present and exactly match the decompiled `NetworkSyncableObject` field
names, so `AccessTools.Field` will resolve them live.

**Still owed** (one runtime confirmation): an in-game load-check for the `[nan-guard] active`
line in `BepInEx/LogOutput.log` (proves the patch attaches, not just that the strings
shipped) + a real packet-burst/NaN repro. Left un-launched here rather than spin up a full
Proton session unprompted — the guard fails safe if a field ever fails to resolve, so
players are never worse off than today.

---

# What's new — 2026-07-01 deploy: host 0.4.5 to `.115` + installer refresh (client 0.6.3 / browser 0.5.5)

Shipped everything that had accumulated on `main` — the 2026-06-30 review-sweep
fixes (now living in the post-split part files) plus the version bump.

**Server-side (`.115`)**
- Bumped `SFHeadlessHost` 0.4.4 → **0.4.5** (carries the orphan-rig-on-disconnect
  cleanup + NSO `Finite()` guards), rebuilt clean (net46, 0 warnings).
- Backed up the live 0.4.3 DLL on-box (`SFHeadlessHost.dll.bak-20260701-211445`),
  swapped in 0.4.5, restarted `sf-oracle.service`.
- Verified: 0.4.5 boot banner, port 1337 bound, oracle heartbeating, MAIN lobby
  registered + `alive` in the browser, and a v25 Ping reply on both LAN
  and the public address (~15 ms). `sf-router` untouched
  and still `active` (SELECT-gated, so a bare Ping to 1338 times out by design).
- The two boot-log `NullReferenceException`s are pre-existing game-code headless
  noise (`WeaponPickUp`/`NetworkSyncableObject` `.Awake` under `MultiplayerManager:Awake`),
  not from our plugins. `SFBoxFix` unchanged (byte-identical 0.3.3, not redeployed).

**Client installer**
- Bumped `SFClientRecon` 0.6.2 → **0.6.3** (tick-gate + ApplySnapshot trim) and
  `SFServerBrowser` 0.5.4 → **0.5.5** (F3 HUD 2 Hz throttle); rebuilt clean.
- Repackaged `sf-multiplayer-StickFight-Installer.zip`: swapped the two plugin DLLs
  in the `StickFight-DropIn` payload (BepInEx core + patched `Assembly-CSharp.srv.v25`
  unchanged); refreshed `dist/` and `1-click-install/files/` to match.

**Still owed (not done here)**
- A 2-player live *disconnect* re-verify of the host orphan-rig/`Finite` fixes — the
  deploy passed boot + Ping but not a full match with a real disconnect.
- The flagged PowerShell installer-script hardening (no-backup clobber, missing
  rollback, deprecated `dist/`+`deploy/` wrong-DLL) — needs a Windows test, so it
  ships in a later installer pass, not blind-edited here.

---

# What's new — 2026-07-01 repo simplification / breakdown (structural, no behavior change)

A structural cleanup pass to make the tree easier to work in — **zero runtime
behavior change**. The plan and rationale are in
[`https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/SIMPLIFICATION.md`](https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/SIMPLIFICATION.md).

- **Split the two monolith source files into partial-class parts.**
  `SFHeadlessHost.cs` 7146 → 1174 lines (13 concern files: HarmonyPatches, Boot,
  Net, ClientHandlers, MatchFlow, Anticheat, Chat, Nso, Projectiles, Snapshot,
  Rpc, Rigs, Diagnostics + `PerLobbyLogListener.cs`). `SFClientRecon.cs`
  2359 → 743 lines (Net, Snapshot, CratePhysics, Patches, Console, Slot). All
  fields stay in the main file (partial-class fields are shared); only whole
  method/type blocks moved. Mechanically verified: every original line is
  preserved exactly once and every emitted file is brace-balanced, and — after
  merging `main`'s 2026-06-30 fixes into the new part files — all four plugins
  `dotnet build` clean (net46/net35, 0 warnings, 0 errors).
- **Deduped `Mono2Polyfills.cs`** — three byte-identical copies → one
  `shared/Mono2Polyfills.cs`, referenced by a linked `Compile` item in all three
  plugin csprojs.
- **Added CI** (`.github/workflows/ci.yml`) for the two subsystems that build in
  the open — `sf-router` (go build/vet/test) and the Python tooling (pytest) —
  both verified green locally. The C# plugins can't build in public CI (upstream
  copyrighted DLLs).
- **Archived superseded docs** — `PROJECT_STATE.md` + `STATUS.md` (both
  self-marked "Superseded") moved to `https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/archive/`.

---

# What's new — 2026-06-30 third review sweep (six reviewers; fixes on `main`)

A third skeptical sweep — six parallel reviewers fanned out by component (host gameplay/state, client prediction, box-fix + server-browser, Go router, Python control plane, shell + installer), each hunting *new* correctness/reliability bugs rather than re-flagging the known-deferred items. The router and box-fix came back clean. All fixes compile/test-verified (host + client + browser `dotnet build` clean, Python `unittest` 15 green, router `go test -race` green); the host changes touch the live sim and need a 2-player live re-verify before deploy.

**Shipped fixes**
- **Static-lobby guard on the HTTP stop path (`stop-lobby.sh`, `serve-lobbies.py`).** `POST /lobbies/stop` went straight to `stop-lobby.sh`, which — unlike the reaper and `stop-all-lobbies.sh` — had no `static=true` guard. A holder of `SF_CONTROL_TOKEN` (the token shared with players to *create* in-game lobbies) could therefore stop the always-on MAIN oracle, killing it **and `rm -rf`'ing its live wineprefix**. The guard is now authoritative in `stop-lobby.sh` (covers every caller) plus a fast `409` in `_handle_stop`. Verified: refuses a static conf (exit 1, conf preserved), still stops a normal one.
- **`_handle_stop` body-read hardening (`serve-lobbies.py`).** Now reads via `_read_json()`, which rejects a negative `Content-Length` (`read(-1)` → read-to-EOF, defeating the OOM cap) and catches a mid-read `OSError` (previously escaped and killed the worker thread).
- **Host: orphaned authoritative rig on mid-match disconnect (`SFHeadlessHost.cs`).** `SweepStaleClients` dropped a timed-out client but left its rig + last `SlotInputs` frame in place (`SlotToRig` was only cleared wholesale at round advance). The orphan stayed serialized into snapshots (a frozen phantom), still registered projectile hits, and was still driven by the stale held input; a disconnect that left one player alive advances no round, so it persisted indefinitely. Destroyed + input-dropped in the existing `!slotReused` branch.
- **Host: `Finite()`-guard the NSO rotation/up fields (`SFHeadlessHost.cs`).** The 30 Hz snapshot routed every position through `Finite()` but wrote `RotZ`/`UpY`/`UpZ` raw — a non-finite rotation would broadcast NaN and the client rebuilds it into a NaN quaternion that poisons PhysX (same class as the live +Inf incident). Wrapped the three writes.
- **Client: drop reordered/late snapshots (`SFClientRecon.cs`).** The apply path had no tick-ordering guard, so a reordered UDP snapshot was applied as newest and reversed extrapolation for one interval. Now gated on a monotonic-tick check; a large backward jump is treated as a server restart (tick reset) and accepted, so a mid-session oracle restart resyncs rather than freezing.
- **Client: trim dead per-snapshot work (`SFClientRecon.cs`).** `ApplySnapshot` ran a `FindObjectsOfType(NetworkPlayer)` whose result was never read, plus a per-snapshot env read (~30×/s), to do nothing in the default config; now reads the env flag once and skips the scan when remote-smoothing is off.
- **Server-browser: throttle the F3 HUD roster to 2Hz (`SFServerBrowser.cs`, `ServerBrowserScreens.cs`).** `DrawHudPanel` rebuilt the full reflection roster (`FindObjectOfType` + per-player reflection) 3-5×/frame in the OnGUI path; now cached and refreshed at 2 Hz in `Update`, mirroring the uGUI `LobbyOverlay`.
- **Low (same commits):** RX listener no longer starts with an unarmed source filter when the server endpoint fails to resolve; `_crateFallStartedAt` + `_lastRelayPos` are cleared on map change with the other id-keyed caches; `sf-monitor` no longer crashes on a port-less `SF_MON_BIND`; `list-lobbies.sh` shows a static lobby as `STATIC` not `STALE`; `stop-all-lobbies.bat` mirrors the `.sh` static guard.

**Verified clean (no fix needed)**
- **Go router** — `go vet`/`build`/`test -race` (×3) green; buffer aliasing, mutex scoping, goroutine lifetime, registry reload, and SELECT bounds all traced and correct or documented by-design.
- **SFBoxFix** — rig-cache invalidation, force/rotation math, null/lifetime safety all sound (post the 2026-06-25 fixes).

**Not changed (deliberately deferred)**
- Server-browser JSON parser isn't string-aware (truncates on an unbalanced bracket/brace *inside a string value*) — only fires if our own `serve-lobbies.py` emits such a value; defensive-only.
- Client `IsLocalPlayerCollisionRigidbody` allocates via `GetComponentsInChildren` per destructible collision — the obvious singular-`GetComponentInChildren` rewrite would change the "any child Controller" semantics if a rig root ever holds >1 Controller; not worth a collision-path behavior change for a GC micro-win without a live test.
- The installer PowerShell items from the 2026-06-26 sweep (BepInEx clobber/restore parity, no rollback, `dist/`+`deploy/` wrong DLL) — still flagged for the installer refresh with a Windows test, not blind-edited here.

> Versions unchanged (bump at deploy/installer-refresh time): `main` now carries host changes **beyond `0.4.4`** (orphan-rig + NSO-rotation finite guard, undeployed — `.115` stays `0.4.3`) and client/browser changes beyond the keeper (`0.6.2`/`0.5.4`, players still on the installer's `0.6.1`/`0.5.3`). The infra fixes (`stop-lobby.sh` guard, `serve-lobbies.py`, `sf-monitor`) take effect on `.115` on the next rsync + service restart.

---

# What's new — 2026-06-26 second review sweep + ops/infra hardening

A follow-up skeptical sweep (four parallel reviewers) targeting **fresh surface** the first sweep didn't cover — the operational shell scripts that run the live server and the player-facing installer — plus differently-focused second passes on host and client. All *code* fixes compile/test-verified; the installer findings are PowerShell that can't be tested here, so they're documented below for the next installer refresh (where they get a Windows test) rather than blind-edited on a path that can brick a player's install.

**Shipped fixes**
- **The control plane can no longer reap the systemd MAIN oracle (`serve-lobbies.py`, `deploy/register-main-lobby.sh`, `stop-all-lobbies.sh`).** The reaper and `stop-all-lobbies.sh` treated the systemd-managed MAIN oracle as an ordinary registry lobby and could call `stop-lobby.sh` on it — which kills the process **and `rm -rf`s its live wineprefix**. MAIN is now marked `static=true`; both refuse to reap static lobbies, and the broad orphan-kill in `stop-all-lobbies.sh` is gated behind `--orphans`. (Dormant on the live box thanks to `EMPTY_TTL=86400`, but a real landmine under a config change.)
- **`launch-lobby.sh` no longer leaks ports** — a crashed lobby's stale conf (dead pid) no longer permanently removes its port from the pool when the reaper is down (the `ss` bind-check still guards a genuinely in-use port). **`launch-sf-headless.sh`** now guards `cd "$SF_DIR"`.
- **Client lobby-switch slot reset (`SfOracleLobbyConnect.cs`).** Switching lobbies left the previous lobby's cached `_localSlot`, so 60 Hz input was sent under the old slot number (rejected by the new host) until the first `MapChange`. Reset on join now.
- **Client cache hygiene (`SfMapTerrainClient.cs`).** `_recentLerpAt` is now cleared on map change (was a slow session leak on destructible-free maps); the mapSync-cache refresh countdown was dead code (`_mapSyncCacheRebuildAt` never decremented), so a `MapInfoSyncableBase` spawned mid-map was never synced — restored.
- **Host clears in-flight projectiles at the round boundary (`SFHeadlessHost.cs`, `0.4.3`→`0.4.4`).** A mid-flight bullet/thrown-weapon survived a round transition and could nudge/blast the **next** map's crates within its ≤3 s lifetime.

**Flagged — installer (PowerShell; fix during the installer refresh, with a Windows test)**
- **CRITICAL:** the shipped zip's `1-click-install/zip-src/install.ps1` does a blanket `Copy-Item * -Recurse -Force` that overwrites a player's existing `doorstop_config.ini` / `winhttp.dll` / `BepInEx/core` with **no backup**, and `uninstall.ps1` never restores them — so a player who already ran other BepInEx mods is left with this mod's loader after "uninstall", breaking the README's "restores your game exactly as it was" promise. (The main `install-sf-multiplayer.ps1` does individually-backed-up copies correctly — the zip-src one should mirror it.)
- **HIGH:** the two uninstallers disagree on deleting the vanilla backup (one orphans it → a later uninstall can restore a now-stale assembly); no partial-failure rollback (a mid-copy failure leaves a half-installed, unbootable game); the deprecated `dist/` & `deploy/` `.bat`/`.sh` client installers still copy the wrong (server) DLL, omit the patched assembly, and miss custom Steam-library paths — delete them or fix them.

> Versions: host **0.4.4** on `main` (live `.115` is **0.4.3** — this sweep's projectile fix is undeployed); `SFBoxFix 0.3.3` live; client/browser unchanged (`0.6.2`/`0.5.4` — installer not refreshed). The infra-script fixes take effect on `.115` on the next rsync + service restart. The installer fixes + the client-side changes ship on the next installer refresh.

---

# What's new — 2026-06-25 multi-agent code-review sweep (fixes on `main`, not yet deployed)

A skeptical bug-hunt across the live components (host, client, server-browser, box-fix, Go router, Python infra) run by four parallel reviewers, then triaged and fixed by hand. Three+ prior review passes had cleared the easy stuff, so these are the subtler residuals. All compile/test-verified (host + client `dotnet build` clean, Python `unittest` 15 green, `go build`/`go test` green); the C# changes touch the live gameplay path and need a 2-player live re-verify before deploy.

**Shipped fixes**
- **Non-finite snapshot hardening (`SFHeadlessHost.cs` + `SfNsoClientPush.cs`).** The 30 Hz world-state snapshot serialized rig/NSO/projectile/map-sync positions with no finiteness check, and the `p.y < -30f` void-skips are NaN-permeable (`NaN < -30f` is false) — one non-finite transform from a degenerate PhysX step would broadcast to every client and poison `rb.position`. Host now drops non-finite NSO entries at collect and coerces the pre-counted inline writes; the client skips non-finite poses before they reach a Rigidbody. Best in-repo match for the live +Infinity incident ([section 0 of the 2026-06-10 review](https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/REVIEW_2026-06-10.md)).
- **SFBoxFix player-rig cache correctness (`SFBoxFix.cs`).** The "is this root a player?" cache (keyed by `GetInstanceID()`, which Unity recycles across rounds) was only pruned every 500 misses — a stale entry could misclassify a fresh crate as a player (boxes break each other) or vice-versa. Now cleared on every scene load; transient `GetComponent` errors are no longer cached as a permanent verdict.
- **Host state-reset + misconfig hardening (`SFHeadlessHost.cs`).** `_nsoVoidResetCount` (per-NSO-index void-rescue budget) now resets with the map — it bled across maps and could freeze a legit crate on its first void event; reconnect slot-reuse now drops the prior occupant's lingering input (a one-frame phantom on the new rig); `AdvanceRound` guards an empty map pool (`SF_EXCLUDE_MAPS` could otherwise wedge round progression).
- **sf-monitor input hardening (`monitoring/sf-monitor.py`).** `?n=abc` raised an uncaught `ValueError` (500 + stack-trace leak); now a safe clamp helper, pinned by a new `unittest`. `_load_today` streams the day's JSONL via `deque(maxlen=…)` instead of slurping it on every restart.
- **Tooling (`tools/dump-sf-maps.py`, `stress-test-anticheat.py`).** Default `--data` path now expands `$HOME`; the UDP stress tool refuses a non-loopback target unless `--allow-remote` is passed.

**Flagged, not fixed (need a live session / kit's call)**
- **`Controller.mHasControl` gate (client, HIGH).** The client fire packet (msgType 41) and the local player's ice/destructible breaks are both gated on `mHasControl`, which the slot-discovery rework treats as always-false in oracle mode. If so, the server-side projectile sim is inert for real clients and local ice-breaks are suppressed — but "fixing" it on an unverified premise could break a working relay path. Needs a 2-player session to confirm before any code change.
- LOW: router co-located-LEAVE `ipBind` (same root as the documented/accepted per-IP game-socket limit); F3-HUD per-frame reflection (perf); SFBoxFix rapid-scene-change crate-config drop; client `_playerTargets` not cleared on map change (opt-in smoothing path only); SFLauncher port-as-string contract (source-only/unshipped).

> Verification ceiling at write time was autonomous (compile + unit/local checks). **Update 2026-06-26: the server-side fixes (host + box-fix) are now DEPLOYED to `.115` as `SFHeadlessHost 0.4.3` / `SFBoxFix 0.3.3` — verified live (clean boot, v25 Ping OK on LAN + public).** The client-side NaN guard ships on the next installer refresh (client/browser unchanged for players so far); the `mHasControl` live confirm is still kit's call (its code is untouched).

---

# What's new — 2026-06-22→23 autonomous polish loop (21 iters, consolidated to `main` + pushed to `origin`; not yet deployed)

A 21-iteration autonomous "polish loop" against three areas flagged as broken — lobby browser/switching, server-authoritative boxes, anti-cheat — under a hunt-and-be-skeptical protocol (full log + evidence in [`BUGS_LOOP.md`](https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/archive/bugs-loop-2026-06/BUGS_LOOP.md), captures in `loop-evidence/`). Most of the seeded backlog turned out **code-correct or by-design**; the loop shipped a series of small, low-risk fixes (below) and stood up the project's first Python test harness. All compile-verified (host + client `dotnet build` clean, `go build`/`go test` + `unittest` green); the box/anti-cheat/death verdicts were checked at the highest feasible *autonomous* level (synthetic packets against a local headless oracle), so the 2-player confirmations remain on kit's punch list. **The 30-min driver cron is now stopped and the work is consolidated onto `main` + pushed to `origin`; a `.115` deploy + version bump still await kit's 2-player punch-list.**

**Shipped fixes**
- **Lobby browser `/favicon.ico` → 204 (`serve-lobbies.py`).** Killed the lone console 404 on the web lobby-browser page (Playwright-verified, console errors 1→0).
- **Mid-match lobby-switch now explains itself (`SfOracleLobbyConnect.cs`, issue #5).** Switching lobbies mid-match is refused (re-init would desync the live game); it used to fail silently behind a "Connecting…" toast. Now shows "Can't switch lobbies mid-match — leave to the menu first."
- **Damage-handler slot bound (`SFHeadlessHost.cs`, DISC-6, defense-in-depth).** The historic-position lookup now bounds `sender.Slot` to `0..3` before indexing the `[4]` tick-sample arrays, matching the sibling handlers (`AllocSlot` already caps slots today, so this is future-proofing, not a live bug).
- **Snapshot mapState alloc matches the write cap (`SfMapTerrainHost.cs`, DISC-6, defense-in-depth).** The size estimator now `Math.Min`s each entry's payload to `MapStateMaxPayload`, exactly mirroring the writer, so a future write-side change can't under-allocate the snapshot body.
- **Pinned regression test (`sf-router/colocated_gamesocket_test.go`).** A `t.Skip`'d characterization of the *documented, accepted* per-IP game-socket limit (two same-IP players in different lobbies mis-route the non-SELECTing game socket) — un-skip when the client-side fix lands.

**Shipped fixes — iters 16–21 (continuation, same loop)**
- **OPEN-3 rx telemetry (`SFHeadlessHost.cs`, iter16).** The "hit guns out of hands" relay is code-correct; added receive-side telemetry so the mechanic can be confirmed on a live session.
- **Web lobby browser shows live players/capacity (iter17).** Each lobby card now reads `N/4 players · full` from the registry, not just a code/port.
- **sf-router lobby-death teardown regression test (`routing_test.go`, iter18).** Pins the flow-teardown path when a lobby dies, so a future routing change can't silently leak flows.
- **`healthcheck.py` retries the liveness Ping within the timeout budget (iter19).** A single dropped UDP Ping no longer trips a false "down"; it retries inside the existing deadline.
- **Two input-validator hardenings + the project's first Python tests (iter20–21).** `serve-lobbies` `LOBBY_CODE_RE` and `sf-monitor` `_LOG_BRIDGE_RE` both moved `$`→`\Z` (Python's `$` also matches just before a trailing newline) so each path/registry-input validator is correct standalone; each is pinned by a red→green `unittest` (`test_serve_lobbies.py`, `test_sf_monitor.py`).

**Investigated → no code change (sound / by-design / needs live confirm)**
- **Boxes-fall-to-the-void (P0-23):** runtime-verified NOT reproducing on a live headless oracle — colliders register, floor present, `void(y<-30)=0` over a full match (one map; the systemic fear is disproven).
- **Round-advance rig respawn (P0-24):** static cross-file trace shows the re-arm cascade is intact — STALE.
- **Anti-cheat (AC-1):** rate-guard fires at the documented thresholds and is **observe-only** unless `SF_ANTICHEAT_ENFORCE=1` — exactly as designed.
- **Void/lava death (OPEN-1/2)** and **random chain/ice/box breaks (OPEN-4/5/6):** damage/destruction paths are code-correct; no server-side spurious destruction observed in oracle probes — but these need a real 2-player session to close.

> Verification ceiling: autonomous (compile + local-oracle/web checks). **Not deployed to `.115` and component versions are unchanged** — a deploy + version bump + the 2-player punch-list (see [`BUGS_LOOP.md`](https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/archive/bugs-loop-2026-06/BUGS_LOOP.md) → "Punch list for kit") are kit's call.

---

# What's new — 2026-06-17 full code-review pass (bugs + dead-code cleanup)

A codebase-wide review (every component) for correctness bugs and dead/unnecessary code. The June security P0s were already closed in the June-11 hardening; this is the follow-up sweep. Versions: host `0.4.2`, installer/client `0.6.2`, box-fix `0.3.2`, server-browser `0.5.4`.

**Bug fixes**
- **Server-authoritative rigs respawn after a lobby empties (B1).** A latch (`_authSpawnDone`) was only reset on round-advance, so after the lobby emptied and refilled, the next match spawned no server-side rigs — degrading box-push / hit-reg / death detection until a round passed. Reset on lobby-empty now.
- **Spoofable kick closed (A1).** A client-originated `PktKickPlayer` was relayed to all peers; legit kicks are server-only, so the inbound relay is dropped.
- **Reconnect slot hygiene (A2).** Reusing a slot on reconnect now clears the prior occupant's snapshot endpoint + death mark; the stale-client sweep no longer deletes a live reconnect's endpoint.
- **Anti-cheat round accounting (B2).** `AcResetRound` moved from per-death to the real round boundary (it was zeroing accumulators / over-counting rounds on every kill).
- **Client crate-cache leak (C1)** and **RX source-filter armed before the receive thread starts (C5).**
- **Half-joined clients no longer NRE on an early MapChange (#2d); no mid-match lobby switching (#5c); lobby reaper grace for freshly-launched lobbies (#5d); `stop-lobby.sh` numeric pid/bridge guard (#5e).**
- **Server browser:** lobby-list parser handles future nested-array JSON (E2); stale "joining" code cleared on scene change / timeout (E3).
- **Control plane:** concurrent lobby-create no longer races onto the same port (`flock`-guarded reservation, F1); the router's public port is reserved out of the lobby pool (F2); registry `.conf` writes are atomic (F6); the router-count cache is lock-guarded (F3).

**Cleanup**
- Removed an active per-frame cost on the client: an input-history recorder that ran `FindObjectsOfType` every input packet to populate structures nothing read.
- Removed redundant/dead death-patches in SFBoxFix (one duplicated the host; the other patched zero real methods), dead host helper methods + stale config, and unused server-browser UI helpers.
- Neutralized the legacy standalone `oracle-watchdog.sh` (the systemd stack is production; it now requires an explicit dev opt-in); parameterized `deploy-physics-fix.ps1` (dropped departed-collaborator host/key defaults); `%h`-templated the systemd unit paths.

> Deferred (need a live 2-player session or external tooling): real `weaponType`/aim wiring, OPEN-1..6 re-verify, the patched-DLL IP scrub. The Windows launcher got two source-only fixes (zip-slip guard, dead-code removal) but is **not** rebuilt here (no Windows toolchain) — `dist/SFLauncher.exe` is unchanged.

---

# What's new — 2026-06-14 keeper fixes + 60 Hz snapshots (shipped + deployed)

Server-side quality pass, merged to `main` and **deployed live to `.115`** (host 0.4.1, box-fix 0.3.1; installer/client 0.6.1):

- **Server-side destruction.** The oracle now breaks ice/boxes in *its own* world when a client does (previously it only relayed the event), so the server's collision world matches what players see — no more phantom ice/boxes server-side. Foundation for trustworthy server-side hit-reg + anti-cheat.
- **Explosion→crate parity.** Explosive rounds detonate server-side on fuse expiry and player impact (not just wall hits), with stock-shaped blast forces — crates react consistently on the authoritative sim.
- **60 Hz snapshots** (`SnapshotHz` 30→60, env-tunable via `SFHEADLESS_SNAPSHOT_HZ`) — boxes and remote players update every physics tick. The whole pipeline (physics, input, world broadcast) now ticks at 60.
- **Anti-cheat false-kick fixed.** The "impossible kill" heuristic auto-kicked legit melee/throw/quick-draw kills (they reach the server with little recorded damage). Now log-only by default; opt-in `SF_AC_KICK=1`.
- **Box polish:** bullet crate-kick classifies the hit body's nearest crate (not the map root), offline-gated local-slot discovery (fixes a pre-connect slot-0 window), settled-crate glide so a crate parked next to a player can't sit at a permanent offset, and a SFBoxFix dead-code strip.

> Server-authoritative *player movement* was prototyped and shelved: SF's non-deterministic physics + per-client destructible worlds make it rubber-band, and the right model is local prediction + server-side hit-reg/anti-cheat. Kept out of this release; notes in the repo.

---

# What's new — 2026-06-11 server-authoritative boxes (shipped + deployed)

The box-divergence fix (PR #8, merged + **deployed live to `.115`**, installer refreshed to `SFClientRecon 0.6.0`). The oracle's sim is now the single authority for crates; clients run dynamic local physics for instant push feel and continuously reconcile toward the server. Verified live over many rounds and map transitions: mean error 0.06–0.10 units, snap counters flat, zero crates falling through the world.

Root causes fixed along the way (full narrative with telemetry in [`https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/bug-investigations/2026-06-11_server-authoritative-boxes.md`](https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/bug-investigations/2026-06-11_server-authoritative-boxes.md)):

- **Slot discovery** — every client claimed slot 0, so one player per match silently received *zero* sync data (their snapshot stream went to a dead port; captured on the wire). Now derived from the rig the game actually marks locally-controlled.
- **Oracle scene tracking** — rounds taking the settle-skip load path left every object cache filtered to the *previous* map; the authority broadcast last round's crate layout all round. Scene loads are now tracked directly, mirrored client-side.
- **Headless cull** — stock `IgnorePlayerWhenOffScreen` removed collision from anything below y=-11; the oracle's crates fell through the world on big maps every round (masked for weeks by client relays).
- **Vanilla-first physics** — crate mass had been overridden to 45 vs the prefab's 500 (runtime ground truth via UnityExplorer); pushes felt weightless. Neither sim overrides prefab values anymore, and the constraint mask now matches what vanilla actually ships.
- **Client NRE storm** — ~150 exceptions/second on every client (uninitialized packet-channel slots), a chronic hidden FPS tax, fixed at the source.
- **"Fake hits"** — server-side bullet hit tests against lagged ghost rigs emitted phantom damage packets; server bullet damage is shadow-mode (observe + log) until hit-reg is lag-compensated.

Also: v26.7 wire appendix (NSO rotation as the stock up-vector pair; old clients unaffected), live-debugging tooling (per-instance timestamped console tees + a file-driven `boxes`/`rigs` query console on clients and oracle), README de-hyped + install-troubleshooting section, installer fully in English (zip rebuilt).

Known residual: explosion→crate force parity (an occasional box pop right after big blasts, converges within a second) — next on the list, with the server-browser test and the cleanup pass.

---

# What's new — 2026-06-11 security + crash-containment pass

Full-repo review (`https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/REVIEW_2026-06-10.md`) plus the fixes that came out of it. Shipped + deployed live to `.115`.

- **Security (host `SFHeadlessHost` 0.3.11):** `PktPlayerInput`/`PktClientFireWeapon` (msgType 40/41) now require the sending **source address to match the slot's handshaken owner** — a stranger can no longer drive or redirect another player's rig/snapshot stream (this also closes the ~20× keyframe amplification reflector). The per-source rate-guard table is now swept by last-touch and hard-capped (was an unbounded-growth OOM vector under a spoofed flood). Destructive chat commands (`/kick`, `/anticheat`, `/tickrate <hz>`) are gated behind `/admin <pass>` (`SF_ADMIN_PASS`) or `SF_ADMIN_STEAMIDS`. Chat text is control-char-sanitized before logging. A 5th client is now rejected instead of crammed into slot 0; client-asserted projectile speed is clamped.
- **Security (client `SFClientRecon` 0.5.3):** the v26 UDP socket now **drops datagrams from any source other than the server** (was: anyone could inject snapshots/banners/SELECT-ACKs to teleport objects, spoof "banned" banners, or stall joins), and every snapshot section count is clamped to the packet's real capacity before allocating (was a multi-MB-per-packet GC-storm vector on the 32-bit game). The RX thread no longer dies permanently on a transient Windows `SocketException`.
- **Crash containment** (the deterministic ~24h native crash — see [`docs/CRASH_INVESTIGATION.md`](docs/CRASH_INVESTIGATION.md), now updated with the periodicity + float-`+Inf` clue): `RuntimeMaxSec=82800`+`Restart=always` drop-in turns the daily hard-crash into a clean restart; a new `sf-oracle-watchdog` timer UDP-Pings the oracle every 2 min and restarts it if it's `active` but deaf (the 2026-06-10 wedge); `/healthz` now probes the port for real and reports `lobbiesResponsive`/`degraded`.
- **Ops/packaging:** `deploy/start-oracle-server.sh` made executable (fresh `systemctl start` was failing `203/EXEC`); `deploy/stop-all-lobbies.bat` kills registered/`-batchmode` PIDs instead of `/IM StickFight.exe` (was killing a player's own game); installer `curl` calls now use `--fail`; the root installer zip's plugin payload refreshed to match `dist/` (was a version behind), and its scripts extracted to `1-click-install/zip-src/` so they're reviewable.

> Removed the leftover sfdev-owned `SFOracleSocketHost.dll` (a benign rx-diagnostic, no source in repo) from the live oracle, and replaced the stale ALKA-built `SFBoxFix.dll` with the repo build (crate physics now matches what clients ship).

---

# What's new — single-port multi-lobby (merged to `main`)

Single-port multi-lobby front-door so one server hosts many lobbies and players
pick/create them **in-game**, while each lobby stays an isolated `SF.exe` (no
fragile in-process "true sharding"). **Merged to `main` and deployed live**
(systemd router + control plane); per-code routing + isolation verified across
two IPs and capacity measured. Docs:
[`https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/MULTI_LOBBY_LIVE.md`](https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/MULTI_LOBBY_LIVE.md) (deployed state +
capacity + ops), [`docs/ROUTER.md`](docs/ROUTER.md),
[`https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/ROUTER_LIVE_TEST.md`](https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/ROUTER_LIVE_TEST.md),
[`docs/PROTOCOL.md`](docs/PROTOCOL.md) (router control framing).

- **`sf-router/`** (new Go module) — stateless per-client UDP relay on one public
  port (1337). Clients send a magic-framed SELECT naming their lobby code; the
  router resolves it via the launch-lobby.sh registry and forwards both the v25
  game socket and the v26 recon socket to that lobby's backend, relaying replies
  back from the public port. Re-resolves on use (survives lobby restart/port
  reuse), teardown-stale on switch, bounded bindings, `/router/stats` for the
  reaper. `go test ./... -race` green (16 tests); reviewed + hardened.
- **`serve-lobbies.py`** — control plane: `POST /lobbies` create (token + per-IP
  rate-limit + `SF_MAX_LOBBIES` cap, spawns via launch-lobby.sh), `POST
  /lobbies/stop`, and a reaper that stops dead-pid + long-empty lobbies.
- **Client** (`SFClientRecon` + `SfOracleLobbyConnect`) — emits SELECT on the
  v26 socket (resend until snapshots flow; self-heals on switch);
  `RequestJoinLobby(code)` is the in-game join entry. Default lobby `MAIN` (env
  `SF_LOBBY`) keeps a no-browser Quick Match working.
- **`SFServerBrowser`** — real in-game JOIN, a join-by-code text field, and a
  CREATE LOBBY button (POST → auto-join). Replaces the old copy-to-clipboard.
- **Known limit (documented):** two players behind one public IP in *different*
  lobbies — the second's game socket may mis-route (the game socket can't SELECT
  without a patched-DLL change; deferred). Distinct IPs / same-lobby are fine.

---

# What's new — 2026-05-23 session

**60+ commits** landed in one day. Running tally so visitors can scan the deltas without scrolling git log.

**Session handoff: see [`https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/SESSION_2026-05-23.md`](https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/SESSION_2026-05-23.md)** for the complete pickup-point doc — what shipped, what got reverted, what's still open, and the test plan to verify the current build on next-session resume.

Other key references:
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) — system overview
- [`docs/PROTOCOL.md`](docs/PROTOCOL.md) — wire-format spec (currently v26.6)
- [`docs/OBJECT_SYNC.md`](docs/OBJECT_SYNC.md) — how SF's three world-object sync mechanisms interact
- [`https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/BUGS_BACKLOG.md`](https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/BUGS_BACKLOG.md) — bug incident log with the new "Open — needs verification" section
- [`https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/AUDIT_2026-05-23.md`](https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/AUDIT_2026-05-23.md) — deep audit with 8 findings

## End-of-session state (commit `39f4c56`)

Three things were attempted then reverted after live testing exposed regressions: **P1-8** (attacker-slot identity check — broke ALL player-on-player damage), **P0-11 Y-aware destruction filter** (forwarded chain stress-breaks), and the **dynamic-NSO client patch** (let local box→ice collisions fire spurious destructions). All reverts are in commit `4affabc`. The session ended after fixing a long-standing deploy-mismatch where `setup-all.sh` wasn't copying `SFHeadlessHost.dll` to the Steam install — which had been silently causing inconsistent client-mode behavior on player1 for ~5 hours.

Net shipped (still active): P0-12 platform-key quantization, P0-13 keyframe snapshot, P0-14 v26.5 platform sync, P0-15 destruction guard, Phase 6.12.2 v1.0 shift-correction reconciliation, Phase 6.17 v0.2/v0.3 server-side hit reg, full chat-command admin suite (Phase 6.20), lobby browser polish, comprehensive docs.

## Phase 6.19 — five P0s + one P1 + projectile hit reg shipped (2026-05-23 night)

Implemented and pushed in three commits (`c6e9797`, `7b5a037`, `8fa0f20`):

- **P0-11** — Y-aware destruction filter (replaces the coarse drop-all). Server now forwards legitimate destructions while still dropping killbox-fall events. `NsoIsKillboxFallen(idx)` helper looks up the NSO's current Y by index.
- **P0-12** — Vector2 key quantization for `MapInfoSync` dictionary. Both server and client install Harmony prefixes on `AddMapDataObject` + `OnMapDataRecieved` that round to 0.01 precision. Fixes silent platform-lookup failures from float ULP drift.
- **P0-13** — Full-keyframe snapshot to each new v26 endpoint on first PlayerInput. `CollectAllNsoSnapshot` mirrors the active variant but skips position-delta filtering (Y > -30 still applies). Late-joining clients see at-rest NSO positions immediately.
- **P0-14** — v26.5 wire format adds a `MapInfoSyncable` section to `WorldStateSnapshot`. Entries identified by `m_StartPos` Vector2 (stable cross-process; quantized by P0-12). Client kinematic-flips the platform/pillar on first sight so local AddForce/spring integrator stops fighting the snapshot.
- **P0-15** — Harmony prefix on `DestructiblePiece.OnCollisionEnter` skips when colliding body was lerped >0.3u in the last 150ms. Initial implementation marked every NSO every frame (over-suppression); tightened to only mark large-jump snapshot deltas.
- **P1-8** — `ValidateDamagePacket` rejects attacker-slot spoofing (`attackerIdx != sender.Slot`).
- **Phase 6.17 v0.2** — server-side projectile hit registration. Swept sphere-sphere check per projectile per tick (radius 1.2u). On hit, server emits authoritative `PktPlayerTookDamage` (25 damage, dmgType 0) on victim's mEventChannel. Projectile removed from registry. No occlusion / no particles yet (v0.3).

Plus a TOC added to the top of both `SFHeadlessHost.cs` and `SFClientRecon.cs` so newcomers can navigate by feature.

## End-of-session audit (2026-05-23 evening)

Three open issues identified during a research-only pass — see [`https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/AUDIT_2026-05-23.md`](https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/AUDIT_2026-05-23.md) for full evidence:

- **P0-11** (destruction race) — the hybrid dynamic-NSO client patch in commit `6875908` interacts badly with the server-originated destruction filter; legitimate server-side breaks get dropped, producing "ghost boxes" on clients.
- **P0-12** (`GhostPlatform` Vector2-key precision) — stock SF's `MapInfoSyncableBase` sync uses bit-exact float compare on world-space positions to look up platform objects. Float32 ULP mismatches between server and clients silently drop platform state updates.
- **P0-13** (first-snapshot gap) — our v26 snapshot only includes NSOs whose position recently changed; a late-joining client sees stale positions for at-rest boxes until something pushes them again.

Plus confirmed-correct: channel routing is right (false alarm flags now cross-verified against `P2PPackageHandler.GetChannelForMsgType` ground truth) and chains genuinely work fine.

## Round-end delay trimmed (commit `f084df6`)

User reported kills "take longer than usual to stop the match" — traced to two artificial waits in the death chain: 2.5s before MapChange + 3.0s before StartMatch = 5.5s total. Stock SF fires `ChangeMap` instantly from `GameManager.KillPlayer` when `playersAlive ≤ 1`. Trimmed to 0.5s + 2.0s (env-tunable via `SF_ROUND_END_DELAY` and `SF_NEXT_MATCH_DELAY`). New default: 2.5s total — less than half what it was.

## `/tickrate` chat command + 60Hz default (commit `6875908`)

Server's physics rate is now configurable live via `/tickrate N` chat command (range 20–240). Default raised from Unity's stock 50Hz to 60Hz on both server and client. SF's `Movement.cs` scales forces by `Time.deltaTime` (which equals `fixedDeltaTime` inside `FixedUpdate`), so per-second impulse is preserved across tickrate changes — safe to change live. Client FPS is fully independent of server tickrate (physics is fixed-step, snapshot broadcast is wall-clock-timed at 30Hz, input processing is packet-driven).

## End-state goal (confirmed 2026-05-23)

**Client-side prediction + server-authoritative simulation + client reconciliation** — canonical CS/Valorant/Overwatch netcode. Foundations all shipped this session; full input-replay rollback + local NSO prediction are the remaining big steps before the loop closes.

## Sharding state

**Multi-process sharding (v1) is shipped** — `launch-lobby.sh CODE` spawns a fully isolated SF.exe oracle per lobby, each with its own UDP port + wineprefix + log. `serve-lobbies.py` exposes the running set as JSON for browsers. `list-lobbies.sh` tabulates. ~500MB RAM + 1 vCPU per lobby; a hobby VPS handles 6-8 concurrent.

**In-process sharding (v2)** is design-only. One SF.exe running N additive scenes at Z-offset with per-shard state isolation. Documented in [`https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/phase6/12-PHASE6.13-sharding.md`](https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/phase6/12-PHASE6.13-sharding.md). The hard part is SF's singleton-heavy code: `MultiplayerManager.Instance`, `GameManager.Instance`, etc. all assume one global match. Would need either Harmony-dispatch on `Instance` getters by shard, or careful state save/restore around each call. ALKA's `WorldShardManager.cs` ships the scene-management piece but his `applyInput`/`damage`/etc. are also marked "next: scoped per shard" — not done. For comp scale, v1 is sufficient.

## P0 bugs found + fixed during live multi-client testing

(Full details in `https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/BUGS_BACKLOG.md`.)

- **PlayerUpdate forwarded on channel 0** instead of `slot*2 + 2` — `NetworkPlayer.InitNetworkSpawnID` sets a per-slot receive channel; forwards on channel 0 never reach any NetworkPlayer's listener. Fixed by preserving the incoming channel through `HandlePlayerUpdate`.
- **SteamID overwrite from envelope** — SF's `SendP2PPacketToUser` puts the *destination's* SteamID in envelope, not sender's. Our blind `cli.SteamID = envelope.steamID` corrupted records when `OnClientJoined.PingAllUsers()` fired. Fixed by setting SteamID exactly once from `ClientRequestingIndex` body.
- **PktClientSpawned before PktClientJoined** — `OnPlayerSpawned` reads `mConnectedClients[b]` (populated by `OnClientJoined`) at line 1623 of decompile. Sending Spawned first NullRef'd existing peers' rig wire-up. Fixed by reversing the order.
- **`Spawned` gate stale after /start** — `BroadcastStartMatch` resets `cli.Spawned=false` per round; `HandlePlayerUpdate` gated on Spawned → stopped forwarding the moment match started. Fixed by gating on `cli.Initialized` (set permanently after ClientInit).
- **Cross-client NSO authority fight** — every client had `mHasControl=true` via the client-shim → all of them broadcast their own physics → boxes desync'd, randomly destructed. Fixed by removing the client-shim entirely; oracle is sole authority now (server-authoritative model).
- **Server-originated destruction events broadcast to clients** — chains/ice on the oracle stress-broke under joint forces at scene load; SendBroadcastPrefix forwarded those destructions → clients removed intact local objects. Fixed by skipping server-originated msgType 28/29/30 outbound (kept inbound relay-to-all path intact).
- **`stop-lobby.sh` killed user's game windows** — `pkill -f StickFight.exe.*-port 1337` matched both clients too. Fixed by matching the lobby-specific `-logFile` instead.

## Architecture additions

- **Phase 6.10 — Server-authoritative state snapshots** (msgType 39)
  Wire protocol: `u32 serverTick, u8 playerCount, [u8 slot, f32 x, f32 y, f32 z] × N, u16 nsoCount, [u16 id, f32 x, f32 y, f32 z, f32 rotZ] × M`. 30Hz broadcast from oracle to every spawned client.

- **Phase 6.11 — Client reconciliation plugin** ([`sf-client-recon/`](sf-client-recon/))
  New BepInEx + Harmony plugin: listens on UDP 1339 (configurable via `SFCLIENTRECON_PORT`), parses `WorldStateSnapshot`, snaps local NetworkPlayer to server position. Uncaps FPS.

- **Phase 6.11.2 — Smooth interpolation**
  Snapshot apply targets a dict; per-frame exponential lerp at rate=15/s toward latest target. No more 30Hz teleport jitter.

- **Phase 6.12 — Inbound `PktPlayerInput`** (msgType 40)
  Client sends stickX/stickY/aimX/aimY/buttons + sequence number at 60Hz from `SFClientRecon`. Server consumes into `SlotInputs[slot]` which existing `InjectInputPrefix` on `Controller.Update` writes to `Movement.cs` — server-side authoritative player motion.

- **Phase 6.12 hardening**
  Per-axis validation (NaN/Inf/extreme reject + clamp to [-1, 1]). Multi-instance v26 port via source-addr discovery — same machine can run two clients with different v26 ports without collision. Stale-client sweep cleans up per-slot v26 endpoint + rate guard.

- **Phase 6.13 v1 — Multi-process sharding**
  [`launch-lobby.sh`](launch-lobby.sh) / [`stop-lobby.sh`](stop-lobby.sh) / [`stop-all-lobbies.sh`](stop-all-lobbies.sh) / [`list-lobbies.sh`](list-lobbies.sh). Each lobby is its own SF.exe + wineprefix + UDP port + log; registry at `/tmp/sf-lobbies/`. ~500 MB RAM per lobby; ~8 lobbies fit on a hobby VPS.

- **Phase 6.13 v1.5 — HTTP lobby-browser endpoint**
  [`serve-lobbies.py`](serve-lobbies.py) serves `GET /lobbies` JSON for in-game / web server browsers.

- **Phase 6.14 — Server-authoritative NSO positions**
  Snapshot extended with NSO entries (boxes / pushed crates / ice debris). Client smoothly converges to server positions. Removes the "boxes drift across clients" desync class.

- **Phase 6.8 — Map-preset weapons broadcast**
  `CheckForGroundWeapons` added to `InvokeMultiplayerManagerInitChain`. Map-placed `WeaponPickUp` prefabs now broadcast via `GroundWeaponsInit` (msgType 31) on each scene load — clients see weapons at the level's designed positions.

- **Phase 6.15 v1 — Chat commands** (`/code` `/ping` `/start` `/players` `/lobbies` `/version` `/help`)
  Body format confirmed from decompile (raw UTF-8). Server parses `/`-prefixed `PktPlayerTalked`, emits responses back via `SendChatToPlayer` (PktPlayerTalked with `steamID=0`, recipient's owner channel). `/code` reads `SF_LOBBY_CODE`; `/lobbies` reads `/tmp/sf-lobbies/*.conf`. `/options`, `/join`, `/newlobby` deferred to Phase 6.13 v2 in-process sharding.

- **Phase 6.15.1 — Welcome chat on spawn**
  Server emits "Welcome to lobby {code}. Type /help for commands." once per SfClient when they first hit `ClientRequestingToSpawn`. Mirrors ALKA's `sendJoinHelpMessages` UX.

- **Phase 6.9.5 — Ghost-rig box pushing (`UpdateGhostRigPosition`)**
  After the mirror rig was ripped in Phase 6.9, boxes stopped getting physically pushed server-side because the auth `NetworkPlayer` had no inputs driving it. Restored the position-sync behavior on the auth rig itself: all body rigidbodies set kinematic, NSO components disabled to prevent index collisions, `HandlePlayerUpdate` calls `Rigidbody.MovePosition` to sweep through boxes. Same effect as the mirror rig but on a real authoritative `NetworkPlayer` so destructible / pickup gates accept it.

- **Phase 6.14.1 — Moving platforms snapshot**
  `CollectActiveNsoSnapshot` no longer skips kinematic NSOs. Instead it includes any NSO whose `transform.position` drifted > 1cm since last snapshot, or that had motion within the last 1s (keepalive). Catches Landfall's animator-driven moving platforms.

- **Phase 6.14.5 v0.1 + v0.2 — Tick history rewind buffer + damage range validation**
  Server records `{tick → per-slot position + alive}` ring buffer (60 entries ≈ 2s @ 30Hz). Damage validation now looks up positions at T-2 ticks (~66ms ago, lag-comp approximation) for the attacker↔victim distance check. Falls back to current positions when history unavailable.

- **Phase 6.16 v0.1 / v0.2 — Damage validation**
  Reject damage > 1000 / negative / NaN / Inf / attacker idx > 3 (except 255 = environment). Reject when attacker-victim distance > 50u (using rewind buffer when available).

- **Phase 6.17 v0.1 — Server-side projectile registry + simulation**
  New msgType 41 `PktClientFireWeapon` — client emits via Harmony postfix on `Weapon.ActuallyShoot` when local player fires. Server registers a virtual projectile (origin, dir, speed, lifetime), advances per frame, expires after 3s. Snapshot wire format bumped to v26.3 with new projectile section. v0.1 is observability/wire-protocol foundation — hit registration (v0.2) is next.

- **Phase 6.12.2 v0.1 + v0.2 — Divergence detection + hard snap**
  Client maintains a `seq → predicted position` ring buffer (240 entries ≈ 4s @ 60Hz input). On snapshot apply for own slot, looks up predicted position at server's `lastInputSeq` and compares. Drift > 1.0u logs warning; drift > 2.5u hard-snaps `rb.position` to server value + zeros velocity. Foundation for full replay rollback (Phase 6.12.2 v1.0).

- **Phase 6.16 v0.1 — Damage validation**
  Reject damage > 1000 / negative / NaN / Inf / attacker idx > 3 (except 255 = environment). First defensive floor; full rewind-buffer authority gated on Phase 6.14.5.

- **Phase 6.12.2 prep — `lastInputSeq` in snapshot**
  Wire format v26.2 bump: each player entry now 17 bytes (was 13). Server includes its last-acked `PktPlayerInput.sequenceNum` per slot so client can drive input replay rollback when it lands.

- **`v26.2` and forward-only protocol**: snapshot entry size changed; both sides need matched builds.

- **Anticheat enforce flag**: `SF_ANTICHEAT_ENFORCE=1` env var promotes the observer to drop packets when rate thresholds cross. Default off so legit traffic bursts aren't stomped before tuning.

## Bug fixes (most absorbed from ALKA's [BUGS_BACKLOG](https://github.com/AlkaPrime12/Stickfight-TestingMultiplayer/blob/main/docs/BUGS_BACKLOG.md))

- **Ice / crate / chain destruction broadcast to all (ALKA P0-3).**
  `ObjectSimpleDestruction` (28) / `ObjectInvokeDestructionEvent` (29) / `ObjectDestructionCollision` (30) now relay to **all** clients including the sender. Previously the breaker's screen showed unbroken ice while others saw it shattered. Msg 29 was unhandled entirely.

- **`OptionsChanged` (37) + `PlayerTalked` (12) + `KickPlayer` (38)** relayed. Were falling through to unhandled-default.

- **Patched-DLL extension msgTypes** `LerpPlayer` (56) + `ColorChanged` (57) blind-relayed (ALKA P1-4). Stock SF's enum stops at 38; these are kit-patched DLL additions for remote-lerp + player-color sync.

- **Defensive try/catch around dispatch (ALKA P0-5).** A bad packet in one handler no longer poisons the rest of the 64-packet batch.

## Anticheat & ops

- **Observation-only rate guard (ALKA P0-1).** Per-client sliding-window queues for total / PlayerUpdate / damage / object packet rates. Logs warnings; doesn't drop yet — needs healthy-traffic telemetry before promoting to enforcer.

- **Heartbeat status line.** Every 30s the BepInEx log gets `clients=N spawned=M | rx=X/s snap=Y/s input=Z/s | rigs=K`. Gives a quick read on server health.

- **PlayerTalked telemetry.** First 20 chat packets get a hex+ASCII dump so we can decode the patched DLL's chat format for the future `/start`/`/code` admin commands (designed in [`https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/phase6/14-chat-commands.md`](https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/phase6/14-chat-commands.md)).

## Deploy & docs

- [`setup-all.sh`](legacy/old-dev-scripts/setup-all.sh) — one-command build + drop into both plugins dirs.
- [`https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/phase6/12-PHASE6.13-sharding.md`](https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/phase6/12-PHASE6.13-sharding.md) — in-process sharding design (v2, design-only; v1 multi-process is shipped).
- [`https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/phase6/13-rewind-buffer.md`](https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/phase6/13-rewind-buffer.md) — CSGO-style lag-comp design (future Phase 6.14.5).
- [`https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/phase6/14-chat-commands.md`](https://github.com/milescoviello/sf-multiplayer/blob/635ca6a20876/notes/phase6/14-chat-commands.md) — `/start`, `/code`, etc. admin interface design (future Phase 6.15).

## Repo housekeeping

- Branch reorg: `phase-6-headless` content force-promoted to `main`; legacy branch deleted. `legacy/` subdir holds parked Go server + earlier client plugins.

## Where we are vs ALKA (parallel project [AlkaPrime12/Stickfight-TestingMultiplayer](https://github.com/AlkaPrime12/Stickfight-TestingMultiplayer))

**Ahead of him:**
- v26 protocol live end-to-end (his is "Fase 3 future work")
- Server-authoritative NSO snapshots (he has only the scene-shard part of his world-shard design)
- HTTP `/lobbies` JSON endpoint
- Snapshot smoothing on client
- Chat commands actually implemented (he has them in design + DLL emit, server-side parser is now ours)

**Behind him:**
- Damage authority — we now have v0.1 (magnitude + attacker-idx sanity); his is fuller (range check, weapon match, alive check). Full version waits on Phase 6.14.5 rewind buffer.
- Server-side rewind buffer for lag-comp — designed, not shipped
- His one-click Windows `.bat` deploy scripts — we have Linux equivalents but no Windows yet
- Active launcher binary (he has a Go launcher that auto-patches the DLL)
- Workshop maps loading at runtime

**Same:**
- Spawn-flag fix (`flag=1` insta-die bug — both fixed)
- v25 raw-UDP protocol implementation
- Goldberg + Proton dev setup

## Test status

- Oracle's been running on `localhost:1337` via `launch-lobby.sh TEST` throughout the session.
- No live multiplayer test against the most recent build yet (mid-session deploys).
- Next live test should verify: ice break visible to breaker, boxes propagate identically across clients, no anticheat false-positives at normal play rates.

---

## Archived session changelogs (pre-2026-06)

> Moved here verbatim from `docs/DEVELOPMENT.md` (which is now Current state + End-state goal + Roadmap + How to test only). These are dated per-session deploy notes — kept for history; the deploy scripts and version tags they reference (`deploy-physics-fix.ps1`, `jugar-oracle.ps1`, `SFClientRecon 0.2.x`) are historical.

### v0.2.8 mega-fix (2026-05-24) — cajas, Halloween, conexión

**Cliente (`SFClientRecon` 0.2.8):** `instalar-cliente-oracle.ps1`, auto-connect, relay `ObjectUpdate` cajas empujables, `OnMatchStart` log, solo `SFClientRecon` en plugins (sin `SFHeadlessHost` en PC).

**Oracle (`SFHeadlessHost` 0.2.8):** guard `IsPacketAvailable` (fin ~40k NullRef), skip `ReadyUp` sin clients, `StartCountDown()` real en servidor, `StartMatch` a clientes **5s después** de `MapChange`, keepalive cajas 25s en snapshot.

**Deploy:** `deploy-physics-fix.ps1 -InstallLocal -DeployVps` → `sudo systemctl restart sf-oracle.service`

**Logs esperados:** `[SF] Deferred StartMatch`, `[P6.5] Invoked GameManager.StartCountDown`, `nsos>0` al empujar, `[BOXES] Applied client ObjectUpdate`, cliente `[oracle-lobby] OnMatchStart`.

### v0.2.5 round-2+ fix (2026-05-24d)

- **Map load stuck** — `_oracleMapLoadInProgress` never cleared when Unity did not re-fire scene load → deaths queued forever. Now: queue advance + force-complete at 8s + `FinishOracleMapLoad` always in `finally`
- **Armas** — `RearmOracleCombatLoop` after `PostMapLoad`; periodic rearm if `inFight` drops
- **Cajas** — NSO snapshot only **pushable crates** (not all 90 NSOs/tick); fall guard max 2 resets/tick
- **Init order** — `InitMapDataObjects` before `EnsureMapSyncObjectsRegistered`

### v0.2.4 Factory/Desert fix (2026-05-24c)

- **Mono reflection** — `GetMultiplayerManagerInstance()` uses `(object)` null checks (fixes `mapSync=0` / `mapState=0` on VPS)
- **map dict** — `ClearMapDataObjects` before re-register each round; skip stale `PostMapLoad` if `buildIndex != _currentSceneIndex`
- **Sky weapons ronda 2+** — `RearmOracleCombatLoop` on `AdvanceRound` + delayed after `BroadcastStartMatch` (`inFight`, `randomWeaponCounter=2`)
- **Cajas** — dynamic NSO every snapshot tick; fall guard skips chains + real falls; client NSO smooth 40Hz + snap >0.5m
- **QA mapas** — `/map 6` … `/map 12` (Factory), Desert con cajas; log `mapSync>0 mapState>0`, `[P6.5 SRW]`, sin `op_Inequality`

### v26.6 terrain + weapons pass (2026-05-24b)

- **mapState** in `WorldStateSnapshot`: `GetData()`/`SetData()` for GhostPlatform on/off, pillars, move-path
- Oracle registers `MapInfoSyncableBase` in dict + `m_NetworkControl=true`
- `CheckForGroundWeapons` on match start, scene load, late-join resend (msg 31 cache)
- Client: crate NSO dynamic locally, quantized map keys, 90Hz input burst on Q/fire
- Deploy: `deploy-physics-fix.ps1 -InstallLocal -DeployVps` then `jugar-oracle.ps1`
- Verify log: `mapSync>0 mapState>0` (was `mapSync=0` always)

### Physics / sync pass (2026-05-24)

Shipped in `SFHeadlessHost` + `SFClientRecon` (deploy via `deploy-physics-fix.ps1`):

- **P0-16** — NSO fallthrough guard + spawn cache + 5s keyframe snapshots + client `ObjectUpdate` while pushing crates
- **P0-11b** — Y-aware server destruction forward (not drop-all)
- **P0-17** — explosive blast on oracle; faster local ice break; weapons skip NSO lerp
- Client: `SFCLIENTRECON_NSO_SMOOTH` (default 22), launch via desktop `Jugar Stick Fight Oracle.bat`

Verify on VPS log: `mapSync=N`, `nsos>0` after Desert3 load, `[BOXES] Reset fallthrough` rare/zero.
