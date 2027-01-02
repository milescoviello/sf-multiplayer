use sf_characters::{FightingState, Report};
use sf_protocol::wire::Reader;

const HUNDREDTHS: f32 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub from: [f32; 2],
    pub toward: [f32; 2],
    pub object: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlayerUpdate {
    pub place: [f32; 2],
    pub report: Report,
    pub shots: Vec<Shot>,
    pub sent: Option<u16>,
}

impl PlayerUpdate {
    pub fn parse(body: &[u8]) -> Option<Self> {
        const ATTACKS: u8 = 1;
        const BLOCKS: u8 = 2;
        const SEND_TIME_FOLLOWS: u8 = 0x5f;
        let mut data = Reader::new(body);
        let place = [data.i16()?, data.i16()?].map(|part| f32::from(part) / HUNDREDTHS);
        let aim = [data.i8()?, data.i8()?].map(|part| f32::from(part) / HUNDREDTHS);
        let (stick_up, movement) = (f32::from(data.i8()?) / HUNDREDTHS, data.u8()?);
        let stance = match data.u8()? {
            ATTACKS => FightingState::Attacking,
            BLOCKS => FightingState::Blocking,
            _ => FightingState::Idle,
        };
        let mut shots = Vec::new();
        for _ in 0..data.u16()? {
            let from = [data.i16()?, data.i16()?].map(|part| f32::from(part) / HUNDREDTHS);
            let toward = [data.i8()?, data.i8()?].map(|part| f32::from(part) / HUNDREDTHS);
            shots.push(Shot { from, toward, object: data.u16()? });
        }
        if stance != FightingState::Attacking {
            shots.clear();
        }
        let report = Report { aim, stick_up, movement, stance, weapon: data.u8()?.checked_sub(1) };
        let sent = data.u16().filter(|_| data.u8() == Some(SEND_TIME_FOLLOWS));
        Some(Self { place, report, shots, sent })
    }
}
