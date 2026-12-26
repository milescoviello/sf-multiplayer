use std::net::UdpSocket;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sf_protocol::{MsgType, Packet};

const TRIES: u32 = 4;
const PATIENCE: Duration = Duration::from_millis(500);

/// One lost packet is normal on UDP, so a single try would report a healthy server as down.
pub fn ping(address: &str) -> Result<Duration, String> {
    let told = |error: std::io::Error| format!("{address}: {error}");
    let socket = UdpSocket::bind("0.0.0.0:0").map_err(told)?;
    socket.connect(address).map_err(told)?;
    socket.set_read_timeout(Some(PATIENCE)).map_err(told)?;
    let unix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as u32;
    let question = Packet::new(MsgType::PING, &[]).encode(unix);
    let mut buffer = [0; 1500];
    for _ in 0..TRIES {
        let asked = Instant::now();
        socket.send(&question).map_err(told)?;
        let Ok(size) = socket.recv(&mut buffer) else { continue };
        if Packet::parse(&buffer[..size]).is_some_and(|packet| packet.kind == MsgType::PING_RESPONSE) {
            return Ok(asked.elapsed());
        }
    }
    Err(format!("{address} doesn't answer"))
}
