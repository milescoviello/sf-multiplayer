use sf_protocol::SteamId;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PingMessage {
    pub user: SteamId,
    pub time_stamp: f32,
    pub identifier: i32,
}

#[derive(Clone, Debug, Default)]
pub struct PingHandler {
    ping_messages: Vec<PingMessage>,
}

fn identifier_in(data: &[u8]) -> Option<i32> {
    data.first_chunk().map(|bytes| i32::from_le_bytes(*bytes))
}

impl PingHandler {
    pub fn add_ping_message(&mut self, user: SteamId, data: &[u8], unscaled_time: f32) {
        if let Some(identifier) = identifier_in(data) {
            self.ping_messages.push(PingMessage { user, time_stamp: unscaled_time, identifier });
        }
    }

    pub fn ping_message_recieved(&mut self, user: SteamId, data: &[u8], unscaled_time: f32) -> Option<f32> {
        const MILLISECONDS_PER_SECOND: f32 = 1000.0;
        let identifier = identifier_in(data)?;
        let is_answered = |message: &PingMessage| message.user == user && message.identifier == identifier;
        let message = self.ping_messages.remove(self.ping_messages.iter().rposition(is_answered)?);
        Some((unscaled_time - message.time_stamp) * MILLISECONDS_PER_SECOND)
    }
}
