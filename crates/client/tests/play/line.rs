use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug)]
pub struct Line {
    pub delay: Duration,
    pub jitter: Duration,
    pub lost_percent: f32,
    pub seed: u64,
}

impl Line {
    pub fn to(self, server: SocketAddr) -> io::Result<SocketAddr> {
        const LARGEST_DATAGRAM: usize = 65_536;
        let socket = UdpSocket::bind("127.0.0.1:0")?;
        socket.set_read_timeout(Some(Duration::from_millis(1)))?;
        let address = socket.local_addr()?;
        thread::spawn(move || {
            let mut random = fastrand::Rng::with_seed(self.seed);
            let mut buffer = vec![0; LARGEST_DATAGRAM];
            let (mut client, mut on_the_way) = (None, Vec::new());
            loop {
                if let Ok((count, from)) = socket.recv_from(&mut buffer) {
                    client = if from == server { client } else { Some(from) };
                    let to = if from == server { client } else { Some(server) };
                    if let Some(to) = to.filter(|_| random.f32() * 100.0 >= self.lost_percent) {
                        let arrives_at = Instant::now() + self.delay + self.jitter.mul_f32(random.f32());
                        on_the_way.push((arrives_at, to, buffer[..count].to_vec()));
                    }
                }
                let now = Instant::now();
                for (_, to, datagram) in on_the_way.extract_if(.., |(arrives_at, ..)| *arrives_at <= now) {
                    let _ = socket.send_to(&datagram, to);
                }
            }
        });
        Ok(address)
    }
}
