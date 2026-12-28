use std::error::Error;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::thread::JoinHandle;

use sf_maps::MapPack;
use sf_server::{Config, Created, Server};

pub const LOBBY: &str = "LOCAL";

pub struct Local {
    server: Arc<Server>,
    thread: Option<JoinHandle<Result<(), String>>>,
}

impl Local {
    pub fn start(game_data: &Path) -> Result<(Self, SocketAddr), Box<dyn Error>> {
        let pack = sf_maps::extract(game_data)?.pack;
        Self::with_pack(game_data, pack)
    }

    pub fn with_pack(game_data: &Path, pack: MapPack) -> Result<(Self, SocketAddr), Box<dyn Error>> {
        let config = Config {
            listen: "127.0.0.1:0".parse()?,
            maps: game_data.to_path_buf(),
            default_lobby: Some(LOBBY.to_owned()),
            http: None,
            control_token_file: None,
            created: Created::default(),
            lobbies: vec![sf_lobby::Settings {
                code: LOBBY.to_owned(),
                players: 2,
                record: false,
                ..Default::default()
            }],
        };
        let server = Server::start(&config, pack).map_err(|error| -> Box<dyn Error> { error.into() })?;
        let address = server.address()?;
        let listening = server.clone();
        let thread = std::thread::spawn(move || listening.run());
        Ok((Self { server, thread: Some(thread) }, address))
    }
}

impl Drop for Local {
    fn drop(&mut self) {
        self.server.stop();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
