use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use crate::callback::Thrown;
use crate::net_peer::PORT;
use crate::utf8_encoding::get_string;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UdpRequest {
    WaitForADatagram,
    Send { data: Vec<u8>, to: SocketAddr },
    Close,
}

#[derive(Clone, Debug)]
pub struct UdpConnectedClient {
    pub port: Option<u16>,
    pub requests: Vec<UdpRequest>,
}

impl UdpConnectedClient {
    pub fn new(is_server: bool) -> Self {
        Self { port: is_server.then_some(PORT), requests: vec![UdpRequest::WaitForADatagram] }
    }

    pub fn close(&mut self) {
        self.requests.push(UdpRequest::Close);
    }

    pub fn send(&mut self, message: &str, to: SocketAddr) {
        self.requests.push(UdpRequest::Send { data: message.into(), to });
    }
}

#[derive(Clone, Debug, Default)]
pub struct UdpSockets {
    pub is_server: bool,
    pub server_ip: Option<IpAddr>,
    pub connection: Option<UdpConnectedClient>,
    client_list: Vec<SocketAddr>,
}

impl UdpSockets {
    pub fn client_list(&self) -> &[SocketAddr] {
        &self.client_list
    }

    pub fn start_server(&mut self) {
        self.is_server = true;
        self.connection = Some(UdpConnectedClient::new(self.is_server));
    }

    pub fn start_client(&mut self, ip_address: &str) -> Result<(), Thrown> {
        let server_ip = parse_address(ip_address).ok_or(Thrown::WrongFormat)?;
        self.server_ip = Some(server_ip);
        self.is_server = false;
        self.connection = Some(UdpConnectedClient::new(self.is_server));
        self.add_client(SocketAddr::new(server_ip, PORT));
        Ok(())
    }

    pub fn add_client(&mut self, endpoint: SocketAddr) {
        if !self.client_list.contains(&endpoint) {
            self.client_list.push(endpoint);
        }
    }

    pub fn remove_client(&mut self, endpoint: SocketAddr) {
        if let Some(place) = self.client_list.iter().position(|own| *own == endpoint) {
            self.client_list.remove(place);
        }
    }

    pub fn on_application_quit(&mut self) -> Result<(), Thrown> {
        self.connection.as_mut().ok_or(Thrown::NullReference)?.close();
        Ok(())
    }

    pub fn send(&mut self, message: &str) -> Result<(), Thrown> {
        self.broadcast_chat_message(message)
    }

    pub fn broadcast_chat_message(&mut self, message: &str) -> Result<(), Thrown> {
        for client in &self.client_list {
            self.connection.as_mut().ok_or(Thrown::NullReference)?.send(message, *client);
        }
        Ok(())
    }

    pub fn on_receive(&mut self, datagram: Option<(SocketAddr, &[u8])>) -> Result<(), Thrown> {
        if let Some((sender, data)) = datagram {
            self.add_client(sender);
            if self.is_server {
                self.broadcast_chat_message(&get_string(data))?;
            }
        }
        self.connection.as_mut().ok_or(Thrown::NullReference)?.requests.push(UdpRequest::WaitForADatagram);
        Ok(())
    }
}

fn parse_address(text: &str) -> Option<IpAddr> {
    let v6 = || text.parse::<Ipv6Addr>().ok().map(IpAddr::V6);
    parse_ipv4(text).map(IpAddr::V4).or_else(v6)
}

fn parse_ipv4(text: &str) -> Option<Ipv4Addr> {
    const MOST_PARTS: usize = 4;
    let (address, mask) = text.split_once(' ').map_or((text, None), |(address, mask)| (address, Some(mask)));
    if let Some(end) = mask.and_then(|mask| mask.split('.').next_back())
        && (end.is_empty() || !end.bytes().all(|digit| digit.is_ascii_hexdigit()))
    {
        return None;
    }
    let parts: Vec<&str> = address.split('.').collect();
    let (last, before) = parts.split_last()?;
    if parts.len() > MOST_PARTS {
        return None;
    }
    let mut address = [0; MOST_PARTS];
    for (byte, part) in address.iter_mut().zip(before) {
        *byte = u8::try_from(number_in(part)?).ok()?;
    }
    for (byte, more) in address.iter_mut().rev().zip(number_in(last)?.to_le_bytes()) {
        *byte |= more;
    }
    Some(address.into())
}

fn number_in(part: &str) -> Option<i64> {
    let digits_of = |digits: &str, most: u8| digits.bytes().all(|digit| (b'0'..=most).contains(&digit));
    let hexadecimal = part.strip_prefix("0x").or_else(|| part.strip_prefix("0X"));
    if let Some(digits) = hexadecimal.filter(|digits| (1..=2).contains(&digits.len())) {
        let is_a_number = digits.bytes().all(|digit| digit.is_ascii_hexdigit());
        return is_a_number.then(|| i64::from_str_radix(digits, 16).ok())?;
    }
    if let Some(octal) = part.strip_prefix('0') {
        let eight_times = |number: i64, digit: u8| number.wrapping_shl(3).wrapping_add(i64::from(digit - b'0'));
        return digits_of(octal, b'7').then(|| octal.bytes().fold(0, eight_times));
    }
    digits_of(part, b'9').then(|| part.parse().ok())?
}
