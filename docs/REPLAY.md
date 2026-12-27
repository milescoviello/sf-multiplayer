# Replays

A lobby with `record = true` (the default) writes one file per match to `<replay_directory>/<CODE>/<time>.sfrp`. It
holds what the server sent to the players, so playing it back is sending it again. A lobby with `replays_of = "COMP"`
does that for the people who join it: **L** lists the recordings, **1-9** plays one, **R** restarts it.

Chat isn't recorded. A match longer than 30 minutes is split. The newest 30 files are kept, at most `replay_megabytes`
together. A file still being written ends in `.part`; after a crash it is kept and plays up to where it stopped.

## Format

Two text lines, then records until the end of the file. Numbers are little-endian. A gzipped file plays as well.

```
SFRP1
lobby=<code>;scene=<first map>;options=<the 4 option bytes in hex>;roster=<slot>:<steam id>,...
```

Each record is one packet:

| Field | Type |
|---|---|
| milliseconds since the start | u32 |
| message type | u8 |
| channel | u8 |
| Steam ID the packet is from | u64 |
| body length | u16 |
| body | bytes |

Someone watching their own match would find their own Steam ID on another slot, and their game would take that player
for itself. The server gives that player another ID for that viewer.
