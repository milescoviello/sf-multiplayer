use std::net::SocketAddr;
use std::time::Duration;

use sf_game::net_peer::{NetIncomingMessage, NetPeer, NetRequest, PeerKind};
use sf_game::p2p_package_handler::read_socket_messages;
use sf_game::udp_sockets::UdpRequest;
use sf_game::{
    NetworkSocketClientConnection, NetworkSocketServer, SocketPlayerLoginInformation, on_connected_message_recieved,
};
use sf_protocol::SteamId;

use crate::manager::Match;
use crate::{bytes, hex, kind, name, number, title, user, yes};

const IDENTIFIER_OF_A_STARTED_PEER: i64 = 4711;

fn connection(name: &str) -> SteamId {
    user(name.trim_start_matches('@'))
}

fn address(text: &str) -> SocketAddr {
    text.parse().unwrap_or_else(|_| panic!("{text} is no address"))
}

fn message(what: &str, with: &[&str]) -> NetIncomingMessage {
    match (what, with) {
        ("Data", [_, data]) => NetIncomingMessage::Data(bytes(data)),
        ("Connected" | "Disconnected", [who, ..]) => {
            NetIncomingMessage::StatusChanged { connection: connection(who), is_connected: what == "Connected" }
        }
        ("DiscoveryRequest", [sender, ..]) => NetIncomingMessage::DiscoveryRequest { sender: address(sender) },
        ("DiscoveryResponse", [sender, ..]) => NetIncomingMessage::DiscoveryResponse { sender: address(sender) },
        _ => NetIncomingMessage::ForTheLog,
    }
}

fn in_words(request: NetRequest) -> String {
    let with = |data: &[u8]| format!(" with {}", hex(data));
    match request {
        NetRequest::Start { kind, port, hears_of_approvals } => {
            let (kind, port) = (if kind == PeerKind::Server { "NetServer" } else { "NetClient" }, port.unwrap_or(0));
            let approvals = if hears_of_approvals { "ConnectionApproval " } else { "" };
            format!(
                "starts a {kind} of StickFight 1.0 at {port} that hears StatusChanged {approvals}Data Receipt \
                 DiscoveryRequest DiscoveryResponse DebugMessage WarningMessage ErrorMessage"
            )
        }
        NetRequest::DiscoverLocalPeers { port } => format!("looks for peers at {port}"),
        NetRequest::Connect { host, port, hail } => {
            format!("connects to {host}:{port}{}", hail.map(|hail| with(&hail)).unwrap_or_default())
        }
        NetRequest::SendDiscoveryResponse { to, data } => format!("answers {to}{}", with(&data)),
        NetRequest::SendMessage { to, data, channel } => {
            let time = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
            let (kind, body) = (title(sf_protocol::MsgType(data[4])), hex(&data[5..]));
            format!("over the socket to {} {kind} {body} at {time} ReliableOrdered on {channel}", name(to))
        }
        NetRequest::Disconnect { connection, bye } => format!("disconnects {} {bye}", name(connection)),
    }
}

fn started(peer: &mut NetPeer) {
    if peer.is_running {
        peer.unique_identifier = IDENTIFIER_OF_A_STARTED_PEER;
    }
}

impl Match {
    pub fn give_both_peers(&mut self) {
        let sockets = &mut self.manager.packet_handler.sockets;
        let mut client = NetPeer::new(PeerKind::Client);
        client.current_mtus = (b'a'..=b'z').map(|own| (user(&char::from(own).to_string()), own.into())).collect();
        let mut server = NetworkSocketServer::new();
        server.server.current_mtus.clone_from(&client.current_mtus);
        (sockets.client, sockets.server) = (Some(client), Some(server));
    }

    fn peers(&mut self) -> Vec<&mut NetPeer> {
        let sockets = &mut self.manager.packet_handler.sockets;
        let server = sockets.server.as_mut().map(|own| &mut own.server);
        let own = self.own_server.as_mut().map(|own| &mut own.server);
        let client = self.own_client.as_mut().map(|own| &mut own.network_client);
        [server, sockets.client.as_mut(), own, client].into_iter().flatten().collect()
    }

    pub fn tell_what_the_peers_do(&mut self) {
        let mut told = Vec::new();
        for peer in self.peers() {
            started(peer);
            told.extend(peer.requests.drain(..).map(in_words));
        }
        self.told.extend(told);
    }

    pub fn bring_what_arrived(&mut self) {
        let sockets = &mut self.manager.packet_handler.sockets;
        let server = sockets.server.as_mut().map(|own| &mut own.server);
        let peer = if sockets.is_server { server } else { sockets.client.as_mut() };
        if let Some(peer) = peer.filter(|peer| peer.is_running) {
            peer.inbox.extend(self.arrived.drain(..));
        }
    }

    pub fn meet(&mut self, words: &[&str]) -> bool {
        let sockets = &mut self.manager.packet_handler.sockets;
        match *words {
            ["sockets", how] => {
                sockets.is_server = how == "host";
                self.manager.matchmaking_handler.running_on_sockets = true;
            }
            ["peers"] => self.give_both_peers(),
            ["arrives", what, ref with @ ..] => self.arrived.push(message(what, with)),
            ["sockets.Awake"] => sockets.awake(),
            ["sockets.get_IsServer"] => {
                let own = yes(sockets.is_server);
                self.gives(own);
            }
            ["look", "sockets.m_Active"] => {
                let own = yes(sockets.is_active);
                self.told.push(format!("sockets.m_Active {own}"));
            }
            ["sockets.HostServer"] => {
                let is_running = yes(sockets.host_server());
                self.tell_the_packets();
                self.gives(is_running);
            }
            ["sockets.JoinServer"] => sockets.join_server(),
            ["sockets.ReadMessage"] => {
                let read = self.manager.packet_handler.sockets.read_message();
                let read = read.map(|own| self.gives(if own.is_some() { "Data" } else { "null" }));
                self.throws(read);
            }
            ["make", "Landfall.Network.Sockets.NetworkSocketServer"] => {
                self.own_server = Some(NetworkSocketServer::new());
            }
            ["make", "Landfall.Network.Sockets.NetworkSocketClientConnection"] => {
                self.own_client = Some(NetworkSocketClientConnection::new());
            }
            ["make", "Landfall.Network.Sockets.SocketPlayerLoginInformation", name] => {
                self.login = Some(SocketPlayerLoginInformation::new(name.into()));
            }
            ["it.get_PlayerName"] => {
                let own = self.login.as_ref().expect("a login").player_name().to_owned();
                self.gives(own);
            }
            ["it.Init"] => self.init_it(),
            ["it.SendServerDiscoveryResponse", sender] => {
                self.own_server.as_mut().expect("a server").send_server_discovery_response(address(sender));
            }
            ["Landfall.Network.Sockets.NetworkSocketData.get_APP_NAME"] => self.gives(sf_game::net_peer::APP_NAME),
            _ => return self.try_to_meet(words),
        }
        true
    }

    fn init_it(&mut self) {
        const WAITS: Duration = Duration::from_millis(500);
        if let Some(own) = &mut self.own_server {
            own.init();
            return;
        }
        let mut arrived = std::mem::take(&mut self.arrived).into_iter();
        let mut waited = Duration::ZERO;
        let is_accepted = self.own_client.as_mut().expect("a client").init(|peer| {
            peer.inbox.extend(arrived.next());
            waited += WAITS;
            waited
        });
        self.tell_the_packets();
        let is_accepted = is_accepted.map(|own| self.gives(yes(own)));
        self.throws(is_accepted);
    }

    fn try_to_meet(&mut self, words: &[&str]) -> bool {
        let packets = &mut self.manager.packet_handler;
        let result = match *words {
            ["sockets.JoinServerAt", point] => packets.sockets.join_server_at(address(point)),
            ["sockets.SendServerDiscoveryResponse", sender] => {
                packets.sockets.send_server_discovery_response(address(sender))
            }
            ["sockets.OnConnectedMessageRecieved", who] => on_connected_message_recieved(self, connection(who)),
            ["sockets.SendSocketMessage" | "packets.SendSocketMessage", who, data, channel] if who.starts_with('@') => {
                packets.sockets.send_socket_message(connection(who), bytes(data), number(channel))
            }
            ["packets.SendSocketMessage", ..] => Ok(()),
            ["packets.SendSocketP2PPacketToUser", who, data, what] => {
                packets.send_socket_p2p_packet_to_user(connection(who), &bytes(data), kind(what), 0)
            }
            ["packets.SendSocketP2PPacketToUser", who, data, what, _, channel] => {
                packets.send_socket_p2p_packet_to_user(connection(who), &bytes(data), kind(what), number(channel))
            }
            ["packets.ReadSocketMessages"] => read_socket_messages(self),
            _ => return false,
        };
        self.throws(result);
        true
    }

    pub fn talk_in_datagrams(&mut self, words: &[&str]) -> bool {
        let udp = &mut self.udp;
        let result = match *words {
            ["udp.Awake"] => Ok(()),
            ["udp.StartServer"] => {
                udp.start_server();
                Ok(())
            }
            ["udp.StartClient", address] => udp.start_client(address),
            ["udp.AddClient", endpoint] => {
                udp.add_client(address(endpoint));
                Ok(())
            }
            ["udp.RemoveClient", endpoint] => {
                udp.remove_client(address(endpoint));
                Ok(())
            }
            ["udp.Send" | "udp.BroadcastChatMessage", message] => udp.send(message),
            ["udp.OnApplicationQuit"] => udp.on_application_quit(),
            ["datagram", sender, data] => {
                self.datagram = Some((address(sender), bytes(data)));
                Ok(())
            }
            ["udp.connection.OnReceive", _] => {
                let datagram = self.datagram.as_ref().map(|(sender, data)| (*sender, &data[..]));
                udp.on_receive(datagram)
            }
            ["udp-port"] => {
                let port = udp.connection.as_ref().and_then(|own| own.port);
                self.told.push(format!("port {}", port.map_or("any".into(), |own| own.to_string())));
                return true;
            }
            ["look", "udp.isServer"] => {
                self.told.push(format!("udp.isServer {}", yes(udp.is_server)));
                return true;
            }
            ["look", "udp.serverIp"] => {
                let own = udp.server_ip.map_or("null".into(), |own| own.to_string());
                self.told.push(format!("udp.serverIp {own}"));
                return true;
            }
            ["look", "udp.clientList"] => {
                let all: Vec<String> = udp.client_list().iter().map(ToString::to_string).collect();
                self.told.push(format!("udp.clientList [{}]", all.join(" ")));
                return true;
            }
            _ => return false,
        };
        let asked = self.udp.connection.as_mut().map(|own| std::mem::take(&mut own.requests)).unwrap_or_default();
        self.told.extend(asked.into_iter().map(|request| match request {
            UdpRequest::WaitForADatagram => "waits for a datagram".into(),
            UdpRequest::Send { data, to } => format!("sends {} to {to}", hex(&data)),
            UdpRequest::Close => "closes".into(),
        }));
        self.throws(result);
        true
    }
}
