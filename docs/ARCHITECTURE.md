# How it works

```
 player's PC                                    server
 ┌───────────────────────────────┐             ┌──────────────────────────────────────────┐
 │ Stick Fight                   │   UDP 1338  │ sf-server                                │
 │  game socket ─────────────────┼────────────►│  router ──► lobby MAIN   ──► its world   │
 │  player plugin's socket ──────┼────────────►│         ──► lobby COMP   ──► its world   │
 │                               │             │         ──► created lobbies              │
 └───────────────────────────────┘             └──────────────────────────────────────────┘
```

Stick Fight normally makes one player's PC the host. Here a server is the host and every player is a client. The
server is one Rust program. It doesn't run the game: it follows the game's rules and reads the maps, weapons and physics
settings from an installed copy when it starts (0.6 s), so no game data is in this repository.

## The server

| Crate | Does |
|---|---|
| [`protocol`](../crates/protocol) | Packets: envelope, message types, channels, router requests. Layouts: [PROTOCOL.md](PROTOCOL.md). |
| [`router`](../crates/router) | Which lobby a packet belongs to. Pure logic, no sockets. |
| [`maps`](../crates/maps) | Reads Unity's level and asset files into a map pack: objects, colliders, joints, scripts, weapons, projectiles. Also the character, and for the client meshes, sprites, textures, materials, particle systems and sounds. |
| [`world`](../crates/world) | One fight as the host runs it: brings a map in, steps it with everyone in it, numbers what clients have to know by number, and turns what happens into messages. Also reads all the game files a server needs (`GameFiles`). |
| [`physics`](../crates/physics) | The game's own engine, PhysX 3.3.3, bit for bit. |
| [`stage`](../crates/stage) | Builds the bodies, colliders and joints of a map or prefab in `physics`, in the order and with the rounding of the game, and runs the map's scripts (`Level`, one file for each class of the game): guns that hover, platforms on a path, falling and ghost platforms, pillars, lava, lasers, belts, timers, spawners, fuses, and ice that breaks into pieces. It also brings a map in the way a round starts: loaded, hidden, slid in with everything held, let go. |
| [`lobby`](../crates/lobby) | One lobby's rules: joining, rounds, COMP, weapons, chat, checks, recording and playback. No sockets, no clock of its own. |
| [`server`](../crates/server) | The program: the UDP socket, one thread per lobby, created lobbies, the status page. |
| [`incontrol`](../crates/incontrol) | The game's controller library, InControl 1.6.13, class by class: the profile of every controller it knows, how a controller finds its own, what its sticks and buttons give from frame to frame, the actions of a player with their keys, as `CharacterActions` binds them, the controllers that its native library finds, the sticks, buttons, tracks and swipes for fingers on a screen, and its example scripts. The client uses the first four; nothing uses the other three yet. |
| [`level-editor`](../crates/level-editor) | The game's level editor, class by class: `LevelCreator` places, drags, moves, mirrors and deletes with mouse and keys; `Editor` runs it together with its menus, dialogs, camera and sounds, saves and loads levels, publishes them to the Workshop, and tries them out; `WorkshopLevelManager` puts a level of a player into a match. What the engine and Steam do for it is asked of the traits `Scene` and `Steam`; `World` answers the first one with the objects themselves. The client builds saved maps with it (`CustomMap`), plays them in local matches and those of the workshop on a server (`OwnLevels`, which the server uses too), and opens it from its menu (`OpenEditor`), with the editor's own scene and buttons. Its PLAY runs a `PlayTest`: a `Game` with the level as it was built and one fighter, the one of the editor's own scene. |
| [`poly2tri`](../crates/poly2tri) | Poly2Tri, with which the game cuts polygons and point sets into triangles when something breaks: every class of it, bit for bit, on inputs that make the original fail too. Nothing uses it yet. |
| [`xinputdotnetpure`](../crates/xinputdotnetpure) | XInputDotNet, through which `incontrol` asks for Xbox controllers, one to one, and `PluggedIn`, which stands in for the Windows library behind it: the client puts the state of its controllers there. |
| [`runtime`](../crates/runtime) | What the game gets from its Mono runtime, bit for bit: sine, cosine and their inverses, random numbers, the order of a sort, the text of a number. |
| [`unused-scripts`](../crates/unused-scripts) | Scripts that lie in the game's file and that nothing in the game uses: the examples of TextMesh Pro, an example of the post-processing stack, boxes drawn as lines, a camera that follows the fighters (the game has it switched off), a test of synced objects, the library that breaks a mesh into pieces, small scripts that switch, move or free objects, and the publisher's count of milestones, which builds its requests here and never sends one. |
| [`progress`](../crates/progress) | Counts how much of the game is rebuilt and draws the README's progress map. Not part of the server. |
| [`characters`](../crates/characters) | A character from the game's own files, on a stage: it stands, walks, ducks, jumps, punches, kicks, blocks, gets hurt and dies by the game's scripts, with every weapon, the boss's included. The shaking camera is a body in the same world, because the engine solves it together with them. A `Brawl` is a whole fight without a network, clock or picture: the map and what it throws in, fighters, weapons, shots, snakes and explosions in one engine step. It also counts for the game's achievements and lists what Steam would be asked. |
| [`game`](../crates/game) | A whole match without a window, a network or a clock: `Game::frame` runs one frame of the game. The game's `GameManager`, `ControllerHandler`, choice of maps, weapon drops, slow motion and the join room with its door, on top of `characters`. Its `MultiplayerManager`, `NetworkPlayer` and `NetworkSyncableObject` play an online match as host or as guest with the game's own messages: they wait in an inbox and an outbox, and what the game asks of Steam in a list, so whoever runs a `Game` brings the network. The game's second manager, which talks through sockets and which nothing in the game starts, is there as well; what it asks of its network library waits in a list too. `WorkshopMapsLoader` knows the maps of the Workshop and those on this computer and asks the trait `Workshop` for what Steam does. `TrainingMatch` adds cloneable fixed-step matches for combat-bot training. |
| [`trainer`](../crates/trainer) | `sf-train`: bots that learn by fighting each other in many matches at once. What a bot sees and presses, the ways around walls and dangers, the network, the learning, the opponents it meets, thinking ahead and the files of a training. `sf-client` shows its bots in a window. |
| [`client`](../crates/client) | A game client without Unity, drawn with wgpu. Computes the whole map itself with the host's own code, as the game does on every machine, plays local matches and those in a lobby with `sf-game`, with sound and chat ([#72](https://github.com/milescoviello/sf-multiplayer/issues/72)). Online its `Link` stands in for Steam: for the game's own classes the server is the owner of their lobby, and `Link` passes each side the messages the way it knows them and sends again what UDP may lose. Not part of the server. |

**Threads.** The main thread reads the socket, asks the router, and hands each packet to its lobby's queue. A lobby's
thread takes packets as they come, ticks 60 times a second and sends its answers itself. If a lobby crashes, it starts
again and the others don't notice. If one hangs for 20 s, the program ends with an error and its service manager
restarts it.

**Finding the lobby.** The player plugin names a lobby (SELECT). The game's own socket can't, so it follows the choice
made from the same address (BIND, or the last SELECT from that IP). Someone who never chose lands in `default_lobby`.

**Who decides what:**

| | Decided by |
|---|---|
| A player's position and pose | that player's game |
| A hit | the shooter's game; the server checks that it is possible and passes it on |
| A death | the dying player's game |
| Who won the round | the server. In COMP each death is moved back by that player's delay, so the lower ping doesn't win every trade. |
| Crates, platforms, snakes' targets, explosions' effect on objects | the server |
| What a bullet does to a crate or a piece of ice | the shooter's game reports it, the server applies it |
| Weapon drops, who gets a weapon | the server |

**The world is the game's.** Each lobby runs the fight in `physics` with the game's own step of 0.01666 s. The map's
objects are the ones from the level file, in 3D, with its scripts. Players are whole characters that follow what their
own games report, like remote players on a host's screen, so they push crates with their arms and legs and a dead one
stays where it falls. Time stands still from the moment the map has slid in until the countdown ends, as in the game.
A step with four players takes 0.2 ms on average and 0.9 ms on the fullest map.

## The player's side

| Folder | Does |
|---|---|
| [`sf-online-patcher`](../sf-online-patcher) | Builds the online game code in memory at an online start, from the player's own game file. |
| [`sf-client-recon`](../sf-client-recon) | Connects to the server, applies snapshots, smooths other players. |
| [`sf-server-browser`](../sf-server-browser) | Lobby list (F2) and scoreboard. |

These are C# because they load into the game's Mono runtime. How the game itself keeps objects in step is in
[OBJECT_SYNC.md](OBJECT_SYNC.md).
