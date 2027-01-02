# Running a server

You need a Linux machine, your own copy of Stick Fight: The Game, and UDP port **1338** open to the players. No Proton,
no display, no Steam. Four empty lobbies take about 20 MB of memory and 1 % of a CPU core.

## Install

```bash
cargo build --release -p sf-server                       # Rust 1.93 or newer
sudo install -m 755 target/release/sf-server /usr/local/bin/sf-server
sudo mkdir -p /etc/stickfight /srv/stickfight
sudo cp -r "<your Stick Fight folder>/StickFight_Data" /srv/stickfight/
sudo cp server.example.toml /etc/stickfight/server.toml  # then edit it
sf-server check /etc/stickfight/server.toml
sudo cp deploy/sf-server.service /etc/systemd/system/
sudo systemctl enable --now sf-server
```

To keep the game off the server, save its maps to one file and point `maps` at that file:
`sf-server extract-maps "<your Stick Fight folder>/StickFight_Data" maps.json.gz`. The file holds the game's level data:
keep it to yourself.

Maps from the Steam workshop: subscribe to them with the game, copy `steamapps/workshop/content/674940` to the server and name that
folder as `workshop` beside `maps`. A file with saved maps takes them along instead:
`sf-server extract-maps "<your Stick Fight folder>/StickFight_Data" maps.json.gz "<Steam>/steamapps/workshop/content/674940"`. A
lobby plays all of them, or those its `maps` name as `"workshop ITEM"`. What the server can't read, it names and leaves out.

Every setting is in [`server.example.toml`](../server.example.toml). A misspelled one is an error, not ignored.

## Look at it

```bash
sf-server ping SERVER:1338       # does it answer players?
curl -s 127.0.0.1:8080/healthz   # is every lobby running?
curl -s 127.0.0.1:8080/lobbies   # players, connections, slowest tick, crashes
journalctl -u sf-server -f       # joins, results, warnings; a summary every 5 minutes
```

The status page is at `http://127.0.0.1:8080`; reach it from elsewhere with `ssh -L 8080:127.0.0.1:8080 SERVER`.

## Control lobbies

Lobbies can be changed over HTTP once there is a token. The service runs as its own user, so systemd hands it the file:

```bash
sudo sh -c 'umask 077; head -c 24 /dev/urandom | base64 > /etc/stickfight/control-token'
sudo systemctl edit sf-server    # [Service]
                                 # LoadCredential=control-token:/etc/stickfight/control-token
# in server.toml: control_token_file = "/run/credentials/sf-server.service/control-token"
```

| Request (`X-SF-Token: <token>`) | Does |
|---|---|
| `POST /lobbies` `{"players": 2}` | Creates a lobby with the settings under `[created]`; any lobby setting can be given. |
| `POST /lobbies/restart` `{"code": "COMP"}` | Restarts a lobby. |
| `POST /lobbies/stop` `{"code": "AB12"}` | Closes a created lobby. |
| `POST /lobbies/command` `{"code": "MAIN", "command": "/map Desert8"}` | Runs a chat command as the operator. |

## Update

Never overwrite the binary while it runs. Matches in progress end.

```bash
sudo install -m 755 target/release/sf-server /usr/local/bin/sf-server.new
sudo mv /usr/local/bin/sf-server.new /usr/local/bin/sf-server
sudo systemctl restart sf-server
```
