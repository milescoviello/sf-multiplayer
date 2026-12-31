# How objects stay in step

How stock Stick Fight syncs crates, ice, platforms and breakable pieces, and what the server does with each. The names
are the game's own classes.

| Mechanism | Used by | Message | Decided by |
|---|---|---|---|
| `NetworkSyncableObject` | crates, ice, chains, dropped weapons, snakes | `ObjectUpdate` (26), channel 10, 5 a second; the server's snapshot (39), 60 a second | the host |
| `MapInfoSyncableBase` | `GhostPlatform`, `MoveAlongPathUsingForce`, `PillarHandler` | `MapInfoSync` (33), channel 0; the server's snapshot | the host |
| `DestructiblePiece` | anything that breaks | 28, 29, 30, channel 11 | whoever's game saw it break |

## NetworkSyncableObject

- Its `m_Index` comes from the level file. Spawned objects get the next free number from the host.
- On the host every object is simulated and sends its place. On a client `Init()` makes its body kinematic: the client
  only draws it. Objects with `MoveAlongPathUsingForce` or `m_HardSync` stay dynamic on clients.
- A client's bullet or punch pushes a crate through `ForceAdded`: `PlayerForceAdded` (13) on channel 11, which the
  server applies to its crate.
- An object below -50 sends one last update and stops.
- A client moves an object at the distance to its new place divided by the time since the last update, and goes on at that
  speed until the next one. Updates that arrive in a burst would throw it far away. So `Link` of the client without Unity
  passes them on as far apart as a host sends them, on the clock of the game, and repeats the last one while the server
  says nothing about what lies still.
- Snakes send their target instead of a place: `[u16 object][u8 slot]`, 255 for nobody, at most every 0.5 s. Each client
  moves its own snake after that target.

## MapInfoSyncableBase

- Known by where it stood when it woke up, `Vector2(y, z)`, looked up with an exact float comparison. A last digit off
  means the state never arrives, so both sides round the key to 0.01.
- State: `GhostPlatform` sends whether it is on, `MoveAlongPathUsingForce` its target number, `PillarHandler` its value.
- Clients move platforms and pillars themselves between messages and drift apart; the snapshot's positions settle it.

## DestructiblePiece

- `simpleDestruction` (chains) removes joints and colliders. `eventDestruction` (barrels, traps) calls what the level
  file names. Anything else shatters: the neighbours within reach come loose with an impulse.
- Force is a tenth of the relative speed, times 10 if the other body weighs over 300 and 50 over 1,000. A piece breaks
  above its own `forceThreshold`.
- A client reports only collisions of its own player and its own shots. The server reports collisions between objects,
  breaks the piece in its world once, and tells everyone, the reporter included.

## Thrown weapons

A thrown weapon is a hit attempt in the thrower's own game. The server flies its own copy and sends its place only after
it has hit something, so nobody sees it pulled off its line and it still ends up in the same place for everyone.

## Where to look

| Symptom | Look at |
|---|---|
| A crate stands somewhere else on one client | the snapshot's object section, then that client's `[nso-push]` log lines |
| A platform is on for one player and off for another | the platform's key: does the client find it? |
| Ice breaks for no reason | `ObjectDestructionCollision` in a recording: who sent it, with what force |
| The server's world itself is wrong | `cargo test -p sf-world` and the map's parts from `sf-server extract-maps` |
