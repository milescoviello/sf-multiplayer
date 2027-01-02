# Wire protocol reference

What every packet looks like on UDP. The stock game's messages (v25) plus this project's (v26). Numbers are bytes unless noted. All multi-byte ints / floats are **little-endian**.

## Envelope (universal)

Every packet, in either direction:

```
+----+----+----+----+    +----+    +- - body - -+    +----+----+----+----+----+----+----+----+    +----+
|  u32 timestamp    | -> | u8 |    |  N bytes   | -> |        u64 steamID (LE)            | -> | u8 |
|       (LE)        |    |type|    |            |    |                                    |    | ch |
+----+----+----+----+    +----+    +- - - - - --+    +----+----+----+----+----+----+----+----+    +----+
```

Total = 5 (prefix) + N (body) + 9 (suffix) = **N + 14**. Minimum packet = 14 bytes (zero-body).

- `u32 timestamp` — seconds since Unix epoch. Not used for ordering.
- `u8 msgType` — packet type ID. Stock SF defines 0..38 (`P2PPackageHandler.MsgType`). The online game code adds 56/57, and the player plugin, the client and the server add 39 to 54.
- `body` — type-specific payload.
- `u64 steamID` — sender's SteamID. The server knows players by their address and token, not by this field. Its own packets use `0`.
- `u8 channel` — Unity event channel. Stock SF uses 0/1 for general traffic, NSO updates on channel 10, weapon throw on `slot*2 + 3`, player talk on `slot*2 + 3`.

## Stock SF v25 message types (0..38)

| ID | Name | Direction | Body shape | Notes |
|----|------|-----------|------------|-------|
| 0  | Ping | both | empty | Server echoes as PingResponse |
| 1  | PingResponse | server → client | empty | |
| 2  | ClientJoined | server → all | `byte slot, u64 steamID` | A seat is given, one message per seat. The newcomer hears of its second to fourth player too |
| 3  | ClientRequestingAccepting | client → server | empty | First handshake step |
| 4  | ClientAccepted | server → client | empty | Server says "you may proceed" |
| 5  | ClientInit | server → client | lobby state, `u16 count`, count × (`u16 weapon, u16 object, u8 id`), 4-byte options | Slot assignment, lobby state, the guns that lie around and the current options. `id` is the place of the gun in the four lists of `GameManager` in a row; a gun in none of them comes as a `WeaponSpawned` behind it |
| 6  | ClientRequestingIndex | client → server | `u64 steamID, byte playersAtThatPc, byte watchOnly?` | Asks for a slot for each of the 1 to 4 players at that computer; they share the Steam ID and get one `ClientInit` with the slot of the last one. Without room for all the answer is a `ClientInit` of one zero byte. The stock game sends the first 9 bytes. `watchOnly` = 1 asks for a spectator seat; if none is free the answer is an `Announce` (42) with the reason. |
| 7  | ClientRequestingToSpawn | client → server | `byte slot, 6×f32 pos+euler` | Asks for spawn |
| 8  | ClientSpawned | server → all | `byte slot, 6×f32 pos+euler, bool flag, i32 colorCount` | flag=0 revive, flag=1 forced die |
| 9  | ClientReadyUp | client → server | `byte count, byte[count] slots, optional u32 scene, optional u32 round ID` | Ready handshake for all players of a computer; the forms without round ID or scene remain valid |
| 10 | PlayerUpdate | both | `i16 posY/100, i16 posZ/100, …` | 60Hz client→server, relayed to others |
| 11 | PlayerTookDamage | client → server | `byte attackerIdx, f32 dmg, bool playFx, …, byte dmgType` | Broadcast to all (sender too, for killing-blow signal) |
| 12 | PlayerTalked | client → server | UTF-8 string (raw, no length prefix) | Channel = `slot*2+3`. Relayed; also parsed for `/`-prefixed admin commands. |
| 13 | PlayerForceAdded | client → server | force impulse data | Relay to others |
| 14 | PlayerForceAddedAndBlock | client → server | impulse + block flag | Relay to others |
| 15 | PlayerLavaForceAdded | client → server | impulse | Relay to others |
| 16 | PlayerFallOut | client → server | fall data | Relay to others |
| 17 | PlayerWonWithRicochet | client → server | win data | Relay to all |
| 18 | MapChange | server → all | `byte winnerIdx, byte mapType, u32 scene or u64 workshop item, optional u32 round ID` | Triggers scene load; the round ID distinguishes retransmissions from same-map restarts. `mapType` is 0 for a map of the game, 2 for one from the workshop, whose item number stands where the scene would; `ClientReadyUp` then names its first four bytes as the scene |
| 19 | WeaponSpawned | server → all | `u8 weapon, i8 posY, i8 posZ, u16 weaponId, u16 object, u8 asPresent` | A weapon falls from the sky. `asPresent` = 1 draws it as a holiday present |
| 20 | WeaponThrown | server → all | the request of 21, then `u16 weaponId, u16 object` | Channel = `slot*2+3` |
| 21 | RequestingWeaponThrow | client → server | `u8 isEmpty, u8 weapon+1, i16 posY/100, i16 posZ/100, i8 facingY/100, i8 facingZ/100`, and unless empty `i8 aimY/100, i8 aimZ/100` | Server appends IDs + broadcasts as WeaponThrown. An empty weapon falls through the map and nobody can take it; its facing is in degrees |
| 22 | ClientRequestWeaponDrop | client → server | `u8 weapon+1, i16 posY/100, i16 posZ/100, i8 facingY/100, i8 facingZ/100` | Server appends IDs + broadcasts as WeaponDropped |
| 23 | WeaponDropped | server → all | the request of 22, then `u16 weaponId, u16 object` | |
| 24 | WeaponWasPickedUp | server → all | `u8 slot, u16 weaponId` | |
| 25 | ClientRequestingWeaponPickUp | client → server | `u8 slot, u16 weaponId` | Server broadcasts WeaponWasPickedUp |
| 26 | ObjectUpdate | client → server | `u16 idx, position bytes` | NSO position sync, 5Hz from owner, channel 10. Relay to others. |
| 27 | ObjectSpawned | server → all | object spawn data | |
| 28 | ObjectSimpleDestruction | client → server | `u16 idx` | Relay to **all** (the sender applies it from the echo) |
| 29 | ObjectInvokeDestructionEvent | client → server | `u16 idx` | Relay to all |
| 30 | ObjectDestructionCollision | client → server | `u16 idx, collision data` | Channel 11. Relay to all. |
| 31 | GroundWeaponsInit | server → all | `u16 count, [f32 x, f32 y, u16 weaponID, u16 syncID] × N` | Map-preset weapons. Emitted by `CheckForGroundWeapons`. |
| 32 | MapInfo | server → client | map metadata | |
| 33 | MapInfoSync | server → all | `f32 startPosX, f32 startPosY, [N bytes data]` | Stock SF's separate sync path for `MapInfoSyncableBase`-derived map objects (`GhostPlatform`, `MoveAlongPathUsingForce`, `PillarHandler`, `PlayMoveAnimations`). 5Hz when active. Client dispatches by `Vector2(startPosX, startPosY)` dictionary lookup — bit-exact float compare; the client plugin and the server round the key to 0.01. Channel 0. |
| 34 | WorkshopMapsLoaded | server → all | `u16 count`, count × `u64 item` | The workshop maps of this lobby, which the game downloads |
| 35 | StartMatch | server → all | empty | Kick off round countdown |
| 36 | ObjectHello | client → server | `u16 idx` | Client requesting initial object state |
| 37 | OptionsChanged | both | `maps, HP index, regen, weaponsSpawn` (4 bytes) | Current settings and changes; relay to others |
| 38 | KickPlayer | server → all | `byte slot` | Host kick. Relay to all including target. |

## Online-build extensions (the game code SFOnlinePatcher builds)

| ID | Name | Direction | Body | Notes |
|----|------|-----------|------|-------|
| 56 | LerpPlayer | client → server | empty | Triggers remote-lerp on NetworkPlayer. Blind-relay to others. |
| 57 | ColorChanged | client → server | HTML color string (4-64 bytes) | Player color change. Blind-relay to others. |

## This project's messages

### msgType 39 — `WorldStateSnapshot` (server → all clients, `snapshots_per_second`, 60 by default)

Current format is **v26.7**, written by [`crates/lobby/src/snapshot.rs`](../crates/lobby/src/snapshot.rs). It only grows at the end: a client reads the sections it knows and ignores the rest.

```
u32 serverTick (LE)
u8  playerCount
for each player (17 bytes):
  u8  slot                  (0-3)
  f32 posX (LE)
  f32 posY (LE)
  f32 posZ (LE)
  u32 lastInputSeq (LE)     -- server's last-acked PktPlayerInput.sequenceNum for this slot
u16 nsoCount (LE)
for each NSO (18 bytes):
  u16 networkID (LE)        -- NetworkSyncableObject.Index
  f32 posX (LE)
  f32 posY (LE)
  f32 posZ (LE)
  f32 rotZ (LE)             -- transform.eulerAngles.z; pitch+yaw are zero in SF
u16 projCount (LE)        -- always 0: projectiles are drawn by each client
u16 mapSyncCount (LE)                                                 (v26.5 +: MapInfoSyncableBase positions)
for each mapSync entry (20 bytes):
  f32 startX (LE)           -- m_StartPos.x; the key, rounded to 0.01
  f32 startY (LE)           -- m_StartPos.y
  f32 posX (LE)             -- current transform.position
  f32 posY (LE)
  f32 posZ (LE)
u16 mapStateCount (LE)                                                (v26.6 + — MapInfoSyncableBase GetData payloads)
for each mapState entry (9 + dataLen bytes):
  f32 startX (LE)           -- same Vector2 key as mapSync
  f32 startY (LE)
  u8  dataLen               -- length of the GetData() payload
  dataLen bytes             -- type-specific state (e.g. GhostPlatform isOn = 1 byte)
u16 nsoUpCount (LE)                                                   (v26.7 + — NSO rotation as stock SF's up-vector)
for each nsoUp entry (10 bytes):
  u16 networkID (LE)        -- same ids/order as the NSO section above
  f32 upY (LE)              -- transform.up.y; client rebuilds Quaternion.LookRotation(Cross(Vector3.right, up), up)
  f32 upZ (LE)              -- transform.up.z
```

- Sent to each client's plugin socket, whose address the server learns from its `PlayerInput`.
- An object is included while it moves and for 3 s after. Every 2 s, and once for a newcomer, all of them are. Weapons and objects that fell below -30 are left out.
- `mapSync` and `mapState` entries are keyed by where the platform stood when the map loaded (`m_StartPos`), rounded to 0.01.

### msgType 40 — `PlayerInput` (client → server, up to 60Hz)

```
u32 sequenceNum (LE)        -- monotonic per-client
u8  slot                    (0-3, validated server-side)
f32 stickX                  (clamped to [-1, 1])
f32 stickY                  (clamped to [-1, 1])
f32 aimX                    (clamped to [-1, 1])
f32 aimY                    (clamped to [-1, 1])
u32 buttons                 -- bit 0: jump / bit 1: fire / bit 2: block / bit 3: throw
```

- Total body = 25 bytes. The packet's source address is where the snapshots go.
- Envelope `steamID` is `0`; the slot byte has to belong to the sender's address.

### msgType 41 — `ClientFireWeapon` (client → server, event-driven)

Sent by the player plugin when the local player fires. The server ignores it: shots come with `PlayerUpdate`.

```
u8  ownerSlot               (0-3)
u8  weaponType              (passthrough byte; not yet interpreted)
f32 originX                 (muzzle world position)
f32 originY
f32 originZ
f32 dirX                    (normalized forward)
f32 dirY
f32 dirZ
f32 speed                   (units/sec; 0 → server uses default 60 u/s)
```

- Total body = 30 bytes.
- Only emitted for local player (HasControl=true on the parent Controller).

### msgType 42 — `V26Announce` (server → all clients, event-driven)

Banner text the player plugin draws on screen for about 3 seconds.

```
N bytes  UTF-8 banner text (raw, no length prefix — body length comes from the packet)
```

- v25 envelope `steamID` is `0`.

## Channel encoding

The `u8 channel` byte at the end of the envelope has gameplay meaning for some msgTypes. The stock game routes them in `P2PPackageHandler.GetChannelForMsgType`:

| Channel | msgTypes routed here by stock SF |
|---------|---------|
| 0 | `Ping`, `PingResponse`, `ClientInit`, `ClientJoined`, `ClientRequestingIndex`, `ClientRequestingToSpawn`, `ClientSpawned`, `MapInfoSync`, `PlayerForceAddedAndBlock` |
| 1 | `MapChange`, `WeaponSpawned`, `WeaponWasPickedUp`, `ClientRequestingWeaponPickUp`, `ClientRequestWeaponDrop`, `WeaponDropped`, `ObjectSpawned`, `ObjectSimpleDestruction`, `ObjectInvokeDestructionEvent`, `GroundWeaponsInit`, `MapInfo`, `PlayerFallOut`, `OptionsChanged`, `KickPlayer`, `ClientAccepted`, `ClientRequestingAccepting`, `ClientReadyUp`, `StartMatch`, `WorkshopMapsLoaded` |
| 10 | `ObjectUpdate` (NSO 5Hz delta, per `mUpdateChannel`) |
| 11 | `ObjectDestructionCollision` (NSO destruction events) |
| `slot*2 + 2` | `PlayerUpdate` (per-slot owner update; `NetworkPlayer.InitNetworkSpawnID` sets `mUpdateChannel = slot*2 + 2`) |
| `slot*2 + 3` | Per-slot event channel: `PlayerTalked`, `WeaponThrown`, `RequestingWeaponThrow` (and chat commands ride on this). `mEventChannel = mUpdateChannel + 1` |

**Important polling caveat**: stock SF's `P2PPackageHandler.CheckForPackagesOnChannel` polls BOTH channels 0 and 1 for the lobby/setup msgType set:

```csharp
CheckForPackagesOnChannelInMainMenu();   // channel 0
CheckForPackagesOnChannelInMainMenu(1);  // channel 1
CheckForPackagesOnChannel(1);            // channel 1
CheckForPackagesOnChannel();             // channel 0
```

So any of the channel-0 or channel-1 msgTypes will be dispatched regardless of which of the two they arrive on. Only the slot-routed channels (`slot*2+2`, `slot*2+3`, `10`, `11`) have tight routing — wrong channel = silent drop. (`PlayerUpdate` on channel 0 instead of `slot*2+2` freezes remote players without an error.)

## Sessions, spawns and spectators

| ID | Name | Direction | Body | Purpose |
|----|------|-----------|------|---------|
| 44 | `RoundSpawns` | server → clients | `[u8 count]` + `count x [u8 slot][u8 spawnIndex]` | COMP: which spawn each player gets on the next map, so every screen agrees. |
| 45 | `PlayerPings` | server → clients, every 2 s | `[u8 count]` + `count x [u8 slot][u16 ms]` | Each player's round trip to the server; the client writes it into the stock ping display. |
| 46 | `ViewerHello` | client → server, every 2 s | `[u64 steamId][u8 op][u8 arg]` | A client with no body (spectator, replay viewer) tells the server where to send its traffic. In REPLAY it also carries the controls: op 1 list, 2 play replay `arg`, 3 restart. |
| 47 | `PlayerLeft` | server → clients | `[u8 slot][u64 steamId]` | A player left: remove their body (also used before a rejoin, so one player never has two bodies). |
| 48 | `ClientVersion` | client → server, every 5 s | `[u64 steamId][u8 len][version][u32 token]?` | The plugin version, so the server can ask an outdated client to update (COMP requires the current one). With a session token it also binds this socket to the player's slot. |
| 50 | `SessionToken` | server → client, game socket | `[u32 token]` | A per-player session token. |
| 51 | `GameHello` | client → server, game socket | `[u64 steamId][u32 token]` | "This is still me": when the router restarts or a home router changes the player's port, the server moves the session to the new address instead of dropping it. |
| 52 | `SessionUnknown` | server → client, game socket | empty | The server doesn't know this session (it restarted or timed the player out): rejoin. Sent at most once a second per address. |
| 53 | `Reliable` | both | `[u32 connection][u32 number]` + a whole packet | See below. |
| 54 | `ReliableHeard` | both | `[u32 connection][u32 next][u32 number]` | `number` has arrived, and so has everything before `next`. |

### What may not be lost

The stock game sends everything as reliable but `PlayerUpdate` and `ObjectUpdate`, and Steam then brings each message once and
all of them in the order of sending, whatever channel they are on. The client without Unity and the server do the same with
53 and 54, [`crates/protocol/src/reliable.rs`](../crates/protocol/src/reliable.rs):

- The client chooses a random `connection` when it joins and counts from 0. The server begins a stream for an address when it
  hears number 0 of a new connection, and from then on wraps what it sends there in the same way, with numbers of its own. The
  player plugin never begins one and gets every packet as it is.
- Each side answers every 53 with a 54, keeps what comes too early, and repeats what has not been answered after one round
  trip and some, or as soon as something sent later was heard.
- These are never wrapped: 0, 1, 10, 26, 33, 39, 40, 45, 46, 48, 50, 51, 52.

IDs 43 and 49 are unused. All message types are listed in [`crates/protocol/src/msg.rs`](../crates/protocol/src/msg.rs).

## Router control framing (SELECT) — NOT a msgType

The server's router has a **router-only** control datagram that is deliberately *outside* the game
envelope so the router can tell it apart from forwardable game traffic. It is
**not** a v26 msgType and never reaches a lobby.

Framing (little-endian), distinct from `[u32 ts][u8 msgType][...]`:

```
[8] magic   = 53 46 52 54 52 00 00 01   ("SFRTR\0\0\1")
[1] op      client → router:
                0x01 SELECT   join lobby <code>
                0x02 LEAVE
                0x03 LIST     send me the lobby list (empty code)
                0x04 CREATE   create a lobby (empty code = pick one)
                0x05 RESTART  restart lobby <code> (only while it's empty)
                0x06 BIND     pin this address to <code>, silently (no reply)
                0x07 DIAG     one diagnostic text line (no reply; the router
                              logs it, 20 per IP per 10 min, never forwarded)
            router → client:
                0x81 ACK        reply to SELECT / LEAVE
                0x83 LIST reply
                0x84 CTL ACK    reply to CREATE / RESTART
Requests:  [1] codeLen, [codeLen] code (ASCII A-Z0-9), [4] nonce LE
DIAG:      the request layout, then the text (printable ASCII, up to 400 bytes)
ACK:       [1] status (0 ok / 1 no-such-lobby), [4] nonce LE
CTL ACK:   [1] status (0 accepted / 1 rejected), [4] nonce LE
LIST:      [4] nonce LE, [1] count, count x {[1] codeLen, [codeLen] code, [1] players, [1] capacity}
```

CREATE answers once the lobby exists: one per address every 10 s, up to
`most_lobbies`. RESTART is refused for a lobby that has players, doesn't exist or
was restarted in the last 20 s.

Disambiguation is total: a real SF datagram's byte[4] is a msgType ≤ 57, but
`magic[4]='R'` (0x52 = 82), and the router additionally compares the full
8-byte magic. A SELECT that ever reached a lobby by mistake would parse as
msgType 82 (out of range) and be ignored. The client resends SELECT at ~5 Hz
until snapshots flow, so loss of the unreliable control datagram self-heals.

## Compatibility

- Stock clients (no mod) can't connect at all: they talk Steam P2P, not UDP.
- The online game code (built at launch by SFOnlinePatcher) handles 0..38 plus 56/57 and ignores the rest.
- `SFClientRecon.dll` handles everything above.
- The server emits 39, 42, 44, 45, 47, 50, 52, 53 and 54; accepts 40, 46, 48, 51, 53 and 54; ignores 41; relays 56/57.

The snapshot (msgType 39) only ever grows at the end, so an older client reads
the sections it knows and ignores the rest. COMP still requires the current
client (see msgType 48).
