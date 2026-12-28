# Development

How the project is put together and shipped. Changes: [`WHATS_NEW.md`](../WHATS_NEW.md). Playing:
[`README.md`](../README.md). Open work and bugs are in the issue tracker.

## Parts

Players install with the [1-click installer](../sf-multiplayer-StickFight-Installer.zip) and connect to
`sf.milescoviello.com:1338`. The "Stick Fight Online" shortcut updates the mod from
[`1-click-install/manifest.json`](../1-click-install/manifest.json) before every start. Starting the game from Steam
stays the normal game.

| Part | Version | Where it ships |
|---|---|---|
| SFClientRecon (player plugin) | 0.7.16 | `1-click-install/files/`, auto-update |
| SFServerBrowser (player plugin) | 0.6.2 | `1-click-install/files/`, auto-update |
| SFOnlinePatcher + SFOnline.donor (player) | 1.1 | `1-click-install/files/`, auto-update |
| sf-server | 1.0.0 | built from [`crates/`](../crates), see [DEPLOY.md](DEPLOY.md) |

How the parts work together: [ARCHITECTURE.md](ARCHITECTURE.md).

**Lobbies:**
- **MAIN, CASUAL:** stock rules, up to 4 players.
- **COMP:** 1v1 on DSF rules: 100 HP, no regeneration, high weapon rate, the DSF weapon and map pool, two sets of first
  to 25, sides swapped every round, 2 spectator seats. A disconnect replays the round. The ping equalizer times round
  starts, weapon drops and pickup races as if both players had the higher ping. Impossible packets are dropped.
- **REPLAY:** plays recorded COMP matches ([REPLAY.md](REPLAY.md)).

## Working on it

- **Server:** `./check.sh` before every push. Tests that need the game's files are skipped unless asked for:
  `SF_GAME_DATA="<game folder>/StickFight_Data" cargo test --release -- --ignored`.
- **With real game clients:** `tools/client-test.sh TEST_DIR LOBBY SECONDS [MAP...]` runs a server and two hidden bot
  clients, plays, switches to the named maps, and prints the server's log and how smoothly one bot sees the other move
  (`shake` and `accel` are wobble compared with the original movement, `lag` is the delay).
- **Physics:** `crates/physics` has to give the same bits as the game's own engine (PhysX 3.3.3). The scenes in
  `crates/physics/tests/scenes` are recorded from the real game with `tools/physics-recorder/record.sh GAME_DIR
  SCENES_DIR OUT_DIR`, and the tests name the first step, body and number that differ. To compare a folder of new
  scenes, put them in its `scenes/`, the recordings in its `recordings/`, and run `SF_RECORDINGS=FOLDER cargo test
  --release -p sf-physics --test reference -- --ignored`. A scene file with `map 12` records that level of the game;
  such recordings hold game data and stay local. `cargo run --release -p sf-world --example compare_maps -- GAME_DATA
  RECORDINGS [MAP...]` compares them with the same map here. The game's scripts run in them, so record them with
  `frames 60`, which fixes the frame rate. With `arrives` and `objects` lines the game's own scripts bring the map in as
  at the start of a round (load, hide, slide in, let go, countdown), and the recording holds the place, size and switch
  of every object, also of those the map throws in, for `cargo run --release -p sf-world --example compare_objects --
  GAME_DATA RECORDINGS [--details] [MAP...]`. It prints how many steps of each map are the same bits (`--details` names
  the objects that differ), and for every script how many of the maps that have it are the same to the end. It leaves
  out where a canvas is, because the engine places those by the camera. With `| cargo run -p sf-progress -- note maps` the
  result goes to `docs/compared/maps.toml`. Run it before a merge that touches `characters`, `physics`, `stage` or
  `world`. If the scene threw something into the map, put its scene file beside the recording under the same name. `cargo run -p sf-maps --example scripts -- "<game
  folder>/StickFight_Data" LEVEL...` lists the scripts on every object of a level. `events` also writes which contacts the engine found first;
  the order changes the last digits. `at 40 remove NAME`, `at 40 show NAME`, `at 40 part NAME`, `at 40 kinematic NAME on|off` and `at 40` before any other line change the
  scene after that step. `hull NAME MATERIAL X Y Z...` makes a shape from points. `shove` or `twist NAME MODE X Y Z`
  pushes a body once, as a script would, and `blast NAME MODE STRENGTH X Y Z RADIUS UP` as an explosion does.
  `zone NAME X Y Z SX SY SZ` gives a body a box trigger, and the recording lists who is inside after each step. `ray` and
  `thick-ray` lines ask the game for casts after the last step; those scenes are in `tests/casts`.
  `tests/contacts.txt` has pairs of shapes that move past each other, one for every way two shapes can touch, with what
  the game's own code answers for them.
- **Engine maths:** `sf_physics::unity` gives the bits of the engine's own functions (rotations, places, curves), and
  `sf_physics::script` those of the scripts, whose runtime calculates in 64 bits and rounds what it stores.
  `tools/value-recorder/record.sh GAME_DIR OUT_FILE` asks the game for 2,000 answers of each function; a selection is in
  `crates/characters/tests/engine_values.txt`, and `SF_VALUES=OUT_FILE cargo test --release -p sf-characters --test
  engine_values` checks all of them.
- **Characters:** `tools/character-recorder/record.sh GAME_DIR PLAYS_DIR OUT_DIR` plays the `*.play` files with real
  characters in the game and records every limb after each step. A play is text: `ground` and `player` lines, then
  `at FRAME PLAYER` with `move X Y`, `aim X Y`, `press` or `release` of `jump`, `punch`, `block` or `throw`,
  `take WEAPON` or `hurt DAMAGE`. `forces` also writes every push of the game's scripts, in order and with the script
  that made it; `only SCRIPT...` turns all other scripts off. The recordings stay local.
  `cargo run --release -p sf-characters --example compare_plays -- "<game folder>/StickFight_Data" FOLDER...` plays
  every `.play` of the folders and prints how many steps are the same bits as in the `.steps` beside it; `--details`
  shows the first difference, once from start to end and once with every step started from the recorded one. With
  `| cargo run -p sf-progress -- note plays` the result goes to `docs/compared/plays.toml`. Run it before a merge that
  touches `characters`, `physics` or `stage`.
- **Client:** `cargo run --release -p sf-client -- "<game folder>/StickFight_Data" 12` opens level 12; without arguments
  it prints its usage. M toggles the title menu, O shows the options screen and Escape returns to the title. In options, arrow keys select a row and change its value, or click a row. Settings persist in `sf-client/options.json` under the user config directory; `SF_CLIENT_OPTIONS` overrides that path. Controller input uses the left stick or D-pad to move, the right stick to aim, Action1 or LeftBumper to jump, LeftTrigger to block, Action4 to throw, and RightTrigger or Action3 to punch. `--watch HOST:PORT LOBBY` joins a lobby and follows it, `--play HOST:PORT LOBBY` plays in it. `--local` starts a match on one computer with the server in the same process. The keyboard player joins with W, A, S, D, C, V, B, F or a mouse button and plays with A and D to run, W to jump, S to duck, the mouse to aim, its left button to punch, F to throw and its right button to block; each gamepad joins by pressing any button, up to four players. Without a gamepad the arrow keys join a second keyboard player as a fallback, with Right Shift to punch, Right Control to throw and Right Alt to block, aiming in the running direction.
  `--pictures FOLDER LEVEL...` saves pictures of the frozen first moment without opening a window. `--shot FILE [LEVEL]`
  saves one final frame to FILE, defaulting to level 1. `--custom FOLDER NAME` opens NAME from FOLDER, a directory of editor maps with one Level.bin per map folder. `--workshop FOLDER ITEM` opens ITEM from FOLDER, a Steam workshop content folder of app 674940, reading the first file in its folder. `--replay FILE` plays a recorded .sfrp match back in the client window; local matches record into the system temporary directory's `sf-client-replays` folder. The pictures to compare them with come from the real game:
  `tools/picture-recorder/record.sh GAME_DIR OUT_DIR LEVEL...`. They hold game art and stay local. The recorder resets
  Unity's dither seed to 1234 before each final picture, and `--pictures` and `--shot` do the same, so repeated comparisons
  use the same noise.
  `cargo run --release -p sf-client --example compare_pictures -- GAME_DATA REFERENCE_FOLDER CLIENT_FOLDER
  [LEVEL...]` compares
  both pictures of each level pixel by pixel. It prints one `pictures/MAP ALIKE ALL` line per map for
  `cargo run -p sf-progress -- note pictures`; a pixel is alike when every channel differs by at most 1. Exact equality is
  reported separately, along with largest channel differences on stderr; amplified difference pictures go to `CLIENT_FOLDER/diffs/`. Plain is
  compared before final. The recorder has no graphics card, so the game draws in software (Mesa's llvmpipe). Draw the
  client's pictures with the same renderer, by pointing `VK_DRIVER_FILES` at Mesa's `lvp_icd.json`: a graphics card rounds
  differently in up to a third of all pixels. With no levels it compares every picture in the reference folder.
  On Linux the client needs the ALSA and libudev headers to build (`libasound2-dev`, `libudev-dev`, `alsa-lib-devel`,
  `libudev-devel`); `--silent` starts it without sound.
- **Progress map:** counted from the code by `sf-progress` and published after every push to `main`; every pull request
  gets a comment with what it changes. `docs/progress.toml` lists the parts and never says how far they are:
  - a physics scene is green when its recording is in `crates/physics/tests`, new ones appear by themselves;
  - a script runs when code uses it, anything else names its proof, `file#words` or `test:name`, and `check.sh` fails
    when a proof is gone;
  - game parts turn green through `docs/compared/plays.toml` and what can be seen through `docs/compared/pictures.toml`.
    Only the comparing tools write those files, and their results count for the code they were made with: after a change
    to it the parts are orange until the comparison ran again;
  - the rest is green when its test passes;
  - every class and method of the game's own code is in `docs/ported/methods.tsv`, written by
    `cargo run -p sf-maps --example methods -- GAME_DATA`, including abstract, trivial, empty, and compiler-generated
    methods. No method is skipped. A function in Rust stands for a method when it has the same name, in a file or on a
    type named after the class: `create_player` in `controller_handler.rs` for `ControllerHandler.CreatePlayer`. New code
    takes these names. For other names the remaining files in `docs/ported` hold tab-separated rows:
    `Class.method`, `port` or `inline`, `path#function` or `path::Type::function`, a note, and optional bit-for-bit proof
    in the form `alike in COMPARISON`. `own` names an own version and stays open; `missing` stays open. There is no `skip`
    verdict. `cargo run -p sf-progress -- todo [CLASS]` lists every unfinished method, the largest first.

  `cargo run -p sf-progress -- site OUT_DIR` makes the pages locally. Parts of the game that are missing from the list
  belong into it.
- **Player plugins:** `dotnet build -c Release` in the plugin's folder. It needs a `refs/` folder first; see the
  [README](../README.md#for-developers).
- **Ship to players:** run `1-click-install/build.sh`, commit, push to `main`.
- **Code map of the player plugin:** connection in `SfOracleLobbyConnect.cs` and `SfGameSocketRx.cs`, remote players in
  `SfRemoteSmoothing.cs`, crates in `SfNsoClientPush.cs`.
