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
  result goes to `docs/compared/maps.toml`. Run it before a merge that touches `characters`, `physics`, `runtime`, `stage` or
  `world`. If the scene threw something into the map, put its scene file beside the recording under the same name. `cargo run -p sf-maps --example scripts -- "<game
  folder>/StickFight_Data" LEVEL...` lists the scripts on every object of a level. `events` also writes which contacts the engine found first;
  the order changes the last digits. `at 40 remove NAME`, `at 40 show NAME`, `at 40 part NAME`, `at 40 kinematic NAME on|off` and `at 40` before any other line change the
  scene after that step. `hull NAME MATERIAL X Y Z...` makes a shape from points. `continuous NAME` sweeps a body along its way. `shove` or `twist NAME MODE X Y Z`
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
- **Controllers:** `tools/game-runtime/run.sh "<game folder>/StickFight_Data" tools/controller-recorder OUT_DIR` runs a small
  program inside the game's own Mono, without starting the game: the runner stands in for the few engine calls the program
  needs. Any script of the game that only calculates can be asked this way, and the answers have the game's bits. This one
  asks the game's controller library for a fingerprint of every profile, of the values it maps, of the profile that each
  controller name gets, of every control during 6,000 frames of random input, and of the actions of a player while keys
  are bound anew. They are the files in `crates/incontrol/tests`; `SF_TEXTS=FOLDER` also writes the texts behind the
  fingerprints. It needs Wine, mingw-w64 and the .NET SDK.
- **Online:** `tools/game-runtime/run.sh "<game folder>/StickFight_Data" tools/online-recorder FILE.tsv...` runs the game's
  online classes the same way, with a stand-in for Steam and for Unity's objects, and invented users `a`, `b`, `c`. Each
  row of a file is a name, steps and the answers: `own`, `owner`, `clients a b+ - .` and the like set the scene (`+` is
  ready, `-` a seat that was left, `.` one nobody had), every other step calls the function of that name. The recorder
  writes the answers, among them every packet that is sent and every call into another class of the game, and
  `crates/game/tests/online` takes the same steps in Rust. An object that is destroyed lives until the next `frame`. The
  game's manager for sockets plays the files whose names start with `sockets`; `!` is a client that is here.
  `mail CHANNEL USER BYTES` lets a packet arrive, `found LOBBY:VERSION` puts a lobby into the list, and `event` calls what
  the game registered with Steam for that event.
  `seat0.` before a name calls the player of the first seat; `at-limb`, `speed`, `stick` and `shots` set its body.
  `thing NAME INDEX BODIES` makes an object that a host moves for everyone, with `snake`, `path` or `piece` behind it a snake,
  a platform on a path or a piece that breaks, and `wake-part` a platform with a state of its own. Exact numbers are written
  as their bits.
- **Scripts:** `tools/game-runtime/run.sh "<game folder>/StickFight_Data" tools/script-recorder OUT_FILE` lets other scripts of
  the game take thousands of random steps the same way, menus with all their buttons included: `Tree.cs` stands in for
  objects inside each other, copies of them, and what is destroyed at the end of a frame, and `Drawing.cs` for the graphics
  card: it writes down each call that the effects on the finished picture make. Each row is a script, its steps
  and a fingerprint of all it answered. `crates/game/tests/scripts` takes the same steps with the same dice in Rust, and so
  do the tests of the menus in `sf-client`, of `crates/incontrol`, `crates/level-editor`, `crates/poly2tri` and
  `crates/unused-scripts`. `SF_TEXTS=FOLDER` keeps the answers of either side to lay them beside each other, `SF_WHY=1` prints
  why a step failed, `SF_ONLY=NAME,NAME` records only the scripts whose names begin so.
- **Characters:** `tools/character-recorder/record.sh GAME_DIR PLAYS_DIR OUT_DIR` plays the `*.play` files with real
  characters in the game and records every limb after each step. A play is text: `ground` and `player` lines, then
  `at FRAME PLAYER` with `move X Y`, `aim X Y`, `press` or `release` of `jump`, `punch`, `block` or `throw`,
  `take WEAPON`, `hurt DAMAGE [BY]` or `fly ABILITY`, which makes a boss of a player. `forces` also writes every push of
  the game's scripts, in order and with the script that made it; `only SCRIPT...` turns all other scripts off. The
  recordings stay local.
  `cargo run --release -p sf-characters --example compare_plays -- "<game folder>/StickFight_Data" FOLDER...` plays
  every `.play` of the folders and prints how many steps are the same bits as in the `.steps` beside it, in every body and
  bullet, and in the health, block, weapon, aim and timers of each player; `--details`
  shows the first difference, once from start to end and once with every step started from the recorded one. With
  `| cargo run -p sf-progress -- note plays` the result goes to `docs/compared/plays.toml`. Run it before a merge that
  touches `characters`, `physics`, `runtime` or `stage`.
- **Matches:** a play with the line `match` starts in the game's own join room and leaves the match to the game: players
  join with `press`, `hurt DAMAGE BY` is a hit by another player, `take` and `fly` do the same as in a play, and the match
  goes on over its maps. `maps NUMBER...`
  names the scenes it goes over instead of random ones. A name there is a saved level: for `NAME.play`, the folder
  `NAME.levels` beside it holds a folder for each, as the level editor saves them, and both the recorder and the
  comparison look for them there. `options MAPS HEALTH REGENERATION WEAPONS` plays with the options a server sends in
  `OptionsChanged`, each as the number of the choice. The recorder waits as long as the game does at 60 frames a
  second, and writes with `tree` how far the engine is with its search tree when the match begins: when a new one is
  ready decides in which order a cast meets shapes. `mouse over` and `mouse away` say whether the mouse is over the
  window, because Unity then casts a ray of its own before every `Update`, which has a say in that order too. `random` is
  the state of `UnityEngine.Random` at the end of a frame: the next frame starts from it, and the comparison counts the
  frames that end with the same state here. `menu FRAME Escape` presses that key, `menu FRAME METHOD` calls a method
  of the game's `PauseManager`, such as `Options` or `BackToPause`, and `menu FRAME PointAt MAP` lays the mouse on a
  map in the list: the clock of a match stands still until the menu is
  closed again. The matches are in `tools/character-recorder/matches`.
- **Visits to the level editor:** a play with the line `editor` opens the game's level editor instead, in a window of
  1920x1080 or of `size WIDTH HEIGHT`, with an empty folder of levels. `mouse FRAME X Y` moves the mouse, `press FRAME KEY`
  and `release FRAME KEY` turn a key or `Mouse0` to `Mouse2`, `wheel FRAME AMOUNT` turns the wheel, `type FRAME TEXT` writes
  into the field of the level's name, `steps FRAMES` is the length of the visit and `pictures FRAME...` saves the screen.
  Beside each picture, `NAME-FRAME.tsv` says where everything in the scene stands. The visits are in
  `tools/character-recorder/visits`. "Client" below says how to compare them.
  `cargo run --release -p sf-game --example compare_match -- "<game folder>/StickFight_Data" FOLDER` plays each `.play` of
  the folder beside its `.steps` and prints how many frames are the same: the match itself, the players in its fights
  and what their scripts know, the bars and the guns of their bosses, every bullet, the weapons that lie around, what shots
  make, such as snakes, the parts of its maps and how their bodies move, the camera and the state of the random numbers. With
  `| cargo run -p sf-progress -- note matches` the result goes to `docs/compared/matches.toml`. Run it before
  a merge that touches `characters`, `game`, `physics`, `runtime` or `stage`.
  `cargo run --release -p sf-game --example two_games -- "<game folder>/StickFight_Data" [PING_MS] [ROUNDS] [SEED]
  [JITTER_MS] [LOST_PERCENT]` lets a host and a guest play against each other at random, each in a `Game` of its own and
  joined by nothing but their messages. What the game sends as reliable arrives late instead of never, as with Steam. It
  prints after each round how far apart the two saw a player, how far from where that player had just been, and whether
  both count the same wins, kills and guns, and at the end what a message made the game throw.
  `cargo run --release -p sf-game --example random_plays -- "<game folder>/StickFight_Data" FOLDER FIRST_SEED COUNT
  [--weapons]` writes COUNT plays for the recorder: two players that act at random for 1,100 steps on six maps each. They
  find what the kept matches do not show. `random_plays -- "<game folder>/StickFight_Data" FOLDER SEED
  --worlds` writes `fights-WORLD-NUMBER.play` instead, a fight with weapons on every map of every world. These are kept in
  `tools/character-recorder/matches`, and the progress map counts "Fights in them" by their recordings.
  `cargo run --release -p sf-game --example plays_on_every_map -- "<game folder>/StickFight_Data" FOLDER` writes the
  same short fight for each of the 120 maps, with four pictures of it. Their recordings lie beside those of the kept
  matches, and the progress map counts a map only when they are the same.
  `cargo run --release -p sf-game --example match_speed -- "<game folder>/StickFight_Data"` plays 16 fixed
  matches of 20,000 frames with players that move at random and prints a fingerprint of each, then how long a frame
  takes on one core and how many frames a second one match on each core makes. With `fingerprints` behind the folder it
  stops after those, in a few seconds. `observations COUNT` writes COUNT fixed observation buffers on every frame to
  measure their cost; COUNT is from 1 to 4. `parallel MATCHES OBSERVERS` measures matches per second with MATCHES
  matches and OBSERVERS observers per match. The buffer starts with four floats for the map, player, projectile and
  loose-weapon counts, then four 160-float player blocks, 64 eight-float projectile blocks and 64 seven-float
  loose-weapon blocks. Player position, velocity, projectiles and loose weapons are relative to the observing hip; limbs
  stay relative to their own hip. A projectile block is position, velocity, shooter-present and shooter index;
  shooter is the fighter index, while each player block starts with player_id. Empty blocks are zeroed. Ground rays are
  cached once per player for each observed step, reused across observers and invalidated when the game changes. Batch
  casts reuse their candidate buffers. `step_many` takes a float buffer laid out as matches * observers *
  OBSERVATION_FLOATS, in match-major then observer order, and writes rewards in match order. A fingerprint stays the
  same as long as no bit of a body changes. Compare them before and after a change that must not change the game: rare
  cases show in them that no recording has.
- **Training bots:** `sf-train` lets bots learn by fighting each other on the game's own maps, on the processor alone. How to
  change and score one, and how fights work, is in [crates/trainer/AGENTS.md](../crates/trainer/AGENTS.md).
  `RUSTFLAGS="-C target-cpu=native" cargo build --release -p sf-trainer`, then
  `target/release/sf-train "<game folder>/StickFight_Data" FOLDER [SETTINGS.toml]`. It goes on until Ctrl+C or SIGTERM,
  saves every minute and at the end, and the same command goes on where it stopped. FOLDER then holds `settings.toml`
  with every setting, `progress.csv` with a line every ten seconds, `newest.bot`, and in `bots/` the bot after every
  100 rounds; `0000000.bot` is the one that has learned nothing. A changed `settings.toml` counts from the next start;
  only `hidden` and `hidden_of_the_judge`, the sizes of the networks, need a new folder.
  - **Matches:** a fight begins as a copy of one that has just begun on one of the game's maps, and new ones are prepared
    all the time. `[matches]` says how many have three or four players, other rules (health, regeneration, weapon rate,
    pickup with full hands, a part of the weapons) or a delay, and how many begin in a situation to practise: both or one
    with a weapon, little health, or a weapon that falls between them. Maps on which the bot loses come up to nine times as often
    as those on which it always wins. The bot sees the rules it plays with. Most fights
    have a frame rate of their own between the two of `frame_rates`, in part of them uneven, since the game moves a little
    differently at each.
  - **What a bot sees:** both bodies with the real direction of the weapon, what they did up to 20 decisions ago, its own
    last buttons, bullets, loose weapons, snakes and other moving things, dangers, rays to the ground, and the way to the
    nearest enemy and weapon around walls, pits and dangers. A weapon in the sky counts from where it will land. With none
    there, the way leads to a high place where the next one falls: the game drops them by turns on the two sides of the
    middle, and nobody can take one in its first second.
    `frames_per_decision` says how often it decides, in frames of a 60th of a second.
  - **Instinct:** before it has learned anything, a bot mostly follows a few rules written by hand: run along the way to a
    weapon or an enemy with punches that make it faster, shoot when nothing is in between, block what is about to hit and
    strike back from behind the block, throw a weapon up close or when it is almost empty. Otherwise it goes on with what it
    did before. Learning moves it away from there wherever something else wins more. An early version of the same rules, followed strictly and never changed, is the fixed opponent
    `sparring`.
  - **Two networks:** the mover chooses what to do. The judge only says what a position is worth: how much better or worse than
    that a move turned out is what the mover learns from, and a bot that thinks ahead asks it where its futures end. Each learns at
    a rate of its own, and the judge looks further ahead (`trace_of_the_judge`).
  - **What is saved** is the mean of both over the last `rounds_averaged` rounds. The mover itself jumps around
    its strength: one bot won 47 % against a fixed opponent, the mean of the bots around it 58 %.
  - **Broken matches:** the physics of a match now and then ends in numbers that are none. Such a match is given up and
    counted, and the training goes on.
  - **Rewards:** `[reward]` weighs winning, dying, damage, blocked punches, bullets that miss and fights that take too
    long. `guidance` adds a promise for holding a weapon, being near one and standing safely. It is taken back when that
    ends, so nothing is won by repeating it.
  - **Opponents:** `[league]` says how many matches are against older bots, most often those that are still hard to beat,
    how many against the fighter written by hand, and how many against rivals: fighters by hand that each have their own
    style, from one that waits to one that shoots from afar, with late reactions and an aim that is off. `rating` goes up as long as older bots lose; the bot that has learned
    nothing starts at 1000. Half of the rivals
    begin with a gun (`share_of_rivals_with_a_gun`).
  - `sf-train compare "<game folder>/StickFight_Data" ONE.bot OTHER.bot [FIGHTS [FRAMES_A_SECOND]]` lets two bots
    fight, 1,000 times unless told otherwise, and prints who won how often. With a frame rate the fights have the usual
    rules, as in a window. This and not the reward says whether a training helped. Below each
    bot stands how it fights: kills, falls, weapons, shots, punches, blocks, damage with and without a weapon, the share
    of the time it holds one, and how far the aim is off when it shoots. A bot that wins without ever holding a weapon has
    not learned the game. At the end come the maps on which the first one did worst, and how often it died there without an enemy.
    `sparring` in place of a file is a fighter written by hand that never learns, so bots of
    different trainings can be measured against the same opponent; `instinct` is a
    bot that has learned nothing yet and follows its rules, `rivals` draws another one for each fight, and `gunner`
    is the one that shoots from afar. `think:FILE.bot` is a bot that plays a dozen choices on
    for a moment before it takes one, which needs many times the time. It compares whole plans as well: what the instinct
    would do, away from the enemy, straight at it, up, behind a block, from the air. In every second try the others follow the
    instinct, because nobody plays like a copy of the bot. `think:4,4,6,2,8,1,1000:FILE.bot` says how many ideas of
    its own, given ones and plans it has, how often it tries each, for how many decisions it plays on and holds an idea, and at
    how many frames a second it plays on at most. `late:12:FILE.bot` begins 12 milliseconds
    before the decision, as the window does as soon as it knows how long it takes.
    `decisive:1.5:FILE.bot` chooses more often what it thinks is best.
  - `cargo run --release -p sf-trainer --example find_tricks -- "<game folder>/StickFight_Data" [PATTERNS]` tries patterns of
    buttons on several maps and prints the best for speed, height, damage and blocking, with the result on each map.
  - `sf-client "<game folder>/StickFight_Data" --bots FOLDER [plain | think | sparring | me | me-think | OTHER.bot]` shows the newest
    bot of a training in a window, against itself or one of these. It says which generation fights, which is the round of
    learning, takes the bot saved last after each round, and swaps the sides. Both think ahead, each on a thread of its own;
    `plain` lets neither of them think, `think` only one. `me-think` thinks as well; with `me` and `me-think` it fights whoever sits at the keyboard. Those rounds are written to
    `FOLDER/fights`, with what the player's fighter saw and which buttons were pressed;
    `cargo run --release -p sf-trainer --example read_fights -- FILES` prints them.
  - `cargo run --release -p sf-client --example bot_against_me -- "<game folder>/StickFight_Data" FOLDER me-think SECONDS
    FRAMES_A_SECOND SEED` plays the same way without a picture, in real time, with the fighter written by hand in the
    player's seat. `sf-train compare` does not go through the window, so a bot is scored here as well.
  - `sf-client "<game folder>/StickFight_Data" --bot-joins HOST:PORT LOBBY FOLDER` lets the newest bot of a training play in
    a lobby as one of its players. It thinks ahead, and says in the chat that it is a bot as soon as
    someone else is there.
  - The learning is PPO with two networks of two hidden layers each, written for this and without a library. The same seed, settings
    and number of threads give the same bot, unless the training was stopped in between.
- **Two players on a slow line:** `cargo run --release -p sf-client --example ping_sync -- GAME_DATA [SECONDS] [DELAY_MS]
  [JITTER_MS] [LOST_PERCENT]` lets two clients without a window fight over a server of their own. One is 10 ms away, the
  other as far as asked, and both lines lose that share of the packets. It prints the maps and deaths each of them saw,
  how many frames later one sees where the other is, and how far off that is on average. It says how to watch in a window.
- **Client:** `cargo run --release -p sf-client -- "<game folder>/StickFight_Data"` starts the game in its join room;
  without arguments it prints its usage, which also lists the controls. Escape and a controller's Start open and close
  the menu; only its QUIT GAME ends the game. A level number behind the folder opens that level to look at.
  `--watch HOST:PORT LOBBY` joins a lobby and follows it, `--play HOST:PORT LOBBY` plays in it. A local match needs
  no server: the client plays it with `sf-game`. Settings and keys persist in `sf-client/options.json` under the user config
  directory, with the names and numbers the game saves them by; `SF_CLIENT_OPTIONS` overrides that path.
  `--pictures FOLDER LEVEL...` draws the frozen first moment of each level in a window and saves two pictures: without
  effects, and as on the screen. LEVEL is a number, or the folder of a map saved by the level editor. `--custom FOLDER NAME` opens NAME from FOLDER, a directory of editor maps with one Level.bin per map folder. `--workshop FOLDER ITEM` opens ITEM from FOLDER, a Steam workshop content folder of app 674940, reading the first file in its folder. `--replay FILE` plays a recorded .sfrp match back in the client window. `--match FILE.play FOLDER FRAME...` plays a match by the lines of a `.play` file of `character-recorder`, frame by frame like the recording FILE.steps, and saves a picture of each FRAME. `--visit VISIT.play FOLDER` goes through the level editor by the lines of a visit, frame by frame like the recording VISIT.steps, saves FRAME.png for each of its pictures and writes where everything stands to FRAME.tsv. `--speed FILE.play` plays the same match in the window without VSync and without a limit, and prints the pictures a second and the slowest picture of each map. The pictures to compare them with come from the real game:
  `tools/picture-recorder/record.sh GAME_DIR OUT_DIR LEVEL...`. They hold game art and stay local. The recorder
  keeps the frame the engine draws itself, at 1920x1080: a camera that draws again after the frame rounds to 8 bits
  between the cameras, and what waits for the end of the frame has moved on. Client and recorder start the noise
  again with seed 1234 for each picture and leave particles out, which are random. The recorder also writes
  `LEVEL-numbers.tsv` with the numbers the engine hands out while it runs: at equal depth it draws by them, so the same
  level looks different after other levels. The last number of a line is the place in the engine's list of renderers: it
  decides between sprites that are alike in everything else, and changes when something in front of them goes. Copy these
  files into the folder of `--pictures` and the client draws by the numbers in them. The order of materials follows from their places in the game's files.
  `cargo run --release -p sf-client --example compare_pictures -- GAME_DATA REFERENCE_FOLDER CLIENT_FOLDER
  [LEVEL...]` compares both pictures of each level, without levels all of the reference folder. Only identical pixels
  count. It prints one `pictures/MAP EXACT ALL` line per map for `cargo run -p sf-progress -- note pictures`, names the
  first difference of each picture on stderr and saves amplified difference pictures in `CLIENT_FOLDER/diffs/`. Record and
  draw on the same graphics card: another one rounds differently.
  Frames of a running match are compared as well. A match of `character-recorder` with the line `pictures FRAME...` saves
  `NAME-FRAME.png` and the engine's numbers beside its `.steps`, the places in the list of renderers for each picture
  (`NAME-LEVEL-places-FRAME.tsv`, `NAME-LEVEL-places-FRAME-next.tsv` for a second copy of the map that comes next,
  `NAME-hands-places-FRAME.tsv` for the pieces of weapons in hand), with the noise
  that the match draws and again without particles, unless the match has the line `particles`. Then every particle system
  of the game has seed 1, and so it has in the client while it follows a recording. With the line `overlays` a picture also shows what the engine lays over the window after
  the last camera, such as the picture of a map in the list. With the `.play` in the same folder, `--match FILE.play FOLDER FRAME...` draws the
  same frames, and `cargo run --release -p sf-client --example compare_frames -- REFERENCE_FOLDER CLIENT_FOLDER NAME`
  prints one
  `frames/NAME-FRAME EXACT ALL` line per frame for `cargo run -p sf-progress -- note frames`.
  It compares the pictures of a visit to the level editor as well. Sparks fly by chance there too, so the kept visits take
  no picture of a treadmill.
  On Linux the client needs the ALSA and libudev headers to build (`libasound2-dev`, `libudev-dev`, `alsa-lib-devel`,
  `libudev-devel`); `--silent` starts it without sound.
- **Progress map:** counted from the code by `sf-progress` and published after every push to `main`; every pull request
  gets a comment with what it changes. `docs/progress/` lists the parts, a file for each section in the order of the
  names, and never says how far they are:
  - a physics scene is green when its recording is in `crates/physics/tests`, new ones appear by themselves;
  - a script runs when code uses it, anything else names its proof, `file#words` or `test:name`, and `check.sh` fails
    when a proof is gone;
  - game parts turn green through `plays.toml`, `maps.toml` and `matches.toml` in `docs/compared`, and what can be seen
    through `pictures.toml` and `frames.toml`.
    A map needs more than its first moment: `compared_in_play_as` names the recorded match on it, a `.play` named after
    the map such as `lava7.play`. All its rows in `matches.toml` count for the map, and all its frames in `frames.toml`
    for the picture of it.
    Only the comparing tools write those files, and their results count for the code they were made with: after a change
    to it the parts are orange until the comparison ran again;
  - the rest is green when its test passes;
  - every class and method of the game's own code is in `docs/ported/methods.tsv`, written by
    `cargo run -p sf-maps --example methods -- GAME_DATA`, including abstract, trivial, empty, and compiler-generated
    methods. No method is skipped. A function in Rust stands for a method when it has the same name, in a file or on a
    type named after the class: `create_player` in `controller_handler.rs` for `ControllerHandler.CreatePlayer`. New code
    takes these names. For other names the remaining files in `docs/ported` hold tab-separated rows:
    `Class.method`, `port` or `inline`, `path#function` or `path::Type::function`, a note, and optional bit-for-bit proof:
    `alike in COMPARISON`, or `recorded in FILE#ROW` for a test that compares its file, row by row, with what the
    game's own code gave. `own` names an own version and stays open; `missing` stays open. There is no `skip`
    verdict. `cargo run -p sf-progress -- todo [CLASS]` lists every unfinished method, the largest first;
  - no row is needed for what has no code of its own: a method that is empty in the game (no code, only a return, or a
    constructor that only calls the one of its parent) is green, what the compiler makes around a coroutine has the color
    of the coroutine's `MoveNext`, and a type without methods is green when there is a type of that name in Rust.

  `cargo run -p sf-progress -- site OUT_DIR` makes the pages locally. Parts of the game that are missing from the list
  belong into it.
- **Player plugins:** `dotnet build -c Release` in the plugin's folder. It needs a `refs/` folder first; see the
  [README](../README.md#for-developers).
- **Ship to players:** run `1-click-install/build.sh`, commit, push to `main`.
- **Code map of the player plugin:** connection in `SfOracleLobbyConnect.cs` and `SfGameSocketRx.cs`, remote players in
  `SfRemoteSmoothing.cs`, crates in `SfNsoClientPush.cs`.
