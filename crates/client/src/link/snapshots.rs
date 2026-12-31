use std::collections::{BTreeMap, HashMap};

use sf_game::{Game, ShortVector2, Things};
use sf_protocol::wire::{Reader, Writer};
use sf_stage::rounded_key;

struct Snapshot<'a> {
    objects: Vec<ObjectState>,
    platforms: Vec<([f32; 2], &'a [u8])>,
}

struct ObjectState {
    index: u16,
    position: [f32; 2],
    up: [f32; 2],
}

fn snapshot(body: &[u8]) -> Option<Snapshot<'_>> {
    const BYTES_OF_A_PLAYER: usize = 17;
    const BYTES_OF_THE_PLACE_OF_A_PLATFORM: usize = 20;
    const STANDS_UPRIGHT: [f32; 2] = [1.0, 0.0];
    let mut data = Reader::new(body);
    data.u32()?;
    let players = usize::from(data.u8()?);
    data.bytes(players * BYTES_OF_A_PLAYER)?;
    let mut objects = Vec::new();
    for _ in 0..data.u16()? {
        let (index, _, y, z, _) = (data.u16()?, data.f32()?, data.f32()?, data.f32()?, data.f32()?);
        objects.push(ObjectState { index, position: [y, z], up: STANDS_UPRIGHT });
    }
    let _projectiles = data.u16()?;
    let platforms = usize::from(data.u16()?);
    data.bytes(platforms * BYTES_OF_THE_PLACE_OF_A_PLATFORM)?;
    let mut state = || {
        let (key, length) = ([data.f32()?, data.f32()?], data.u8()?);
        Some((key, data.bytes(length.into())?))
    };
    let count = platforms;
    let platforms = (0..count).map(|_| state()).collect::<Option<_>>()?;
    for _ in 0..data.u16()? {
        let (index, up) = (data.u16()?, [data.f32()?, data.f32()?]);
        objects.iter_mut().filter(|object| object.index == index).for_each(|object| object.up = up);
    }
    Some(Snapshot { objects, platforms })
}

#[derive(Debug, Default)]
struct Told {
    latest: Vec<u8>,
    passed_at: Option<f64>,
}

#[derive(Debug, Default)]
pub struct Snapshots {
    platforms: HashMap<[u32; 2], Vec<u8>>,
    objects: BTreeMap<u16, Told>,
}

impl Snapshots {
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    pub fn hear(&mut self, body: &[u8], game: &Game) -> Vec<Vec<u8>> {
        let Some(Snapshot { objects, platforms }) = snapshot(body) else { return vec![] };
        for ObjectState { index, position, up } in objects {
            let mut message = Writer::default();
            message.u16(index);
            for ShortVector2 { x, y } in [position, up].map(ShortVector2::new) {
                message.i16(x).i16(y);
            }
            self.objects.entry(index).or_default().latest = message.finish();
        }
        platforms.into_iter().filter_map(|(key, state)| self.platform(key, state, game)).collect()
    }

    /// The server rounds the place a platform is known by, the game compares it bit for bit.
    fn platform(&mut self, key: [f32; 2], state: &[u8], game: &Game) -> Option<Vec<u8>> {
        let rounded = key.map(f32::to_bits);
        let is_meant = |own: &[f32; 2]| rounded_key(*own).map(f32::to_bits) == rounded;
        let known = game.multiplayer_manager.map_data_objects();
        let [y, z] = known.iter().map(|(_, at)| *at).find(is_meant)?;
        if self.platforms.insert(rounded, state.to_vec()).is_some_and(|before| before == state) {
            return None;
        }
        let mut message = Writer::default();
        message.f32(y).f32(z).bytes(state);
        Some(message.finish())
    }

    pub fn hold_an_object(&mut self, message: &[u8]) -> bool {
        const BYTES_OF_A_PLACE: usize = 10;
        let is_a_place = message.len() == BYTES_OF_A_PLACE;
        if let Some(index) = Reader::new(message).u16().filter(|_| is_a_place) {
            self.objects.entry(index).or_default().latest = message.to_vec();
        }
        is_a_place
    }

    /// The game divides by the time between two updates of an object and flies on at that speed until the next one. So it
    /// gets them as far apart on its own clock as its host sends them, and the last one again when the server is silent
    /// about what lies still.
    pub fn objects_due(&mut self, game: &mut Game) -> Vec<Vec<u8>> {
        let now = game.clock.unscaled_time;
        let mut due = Vec::new();
        self.objects.retain(|index, told| {
            let Some(object) = game.multiplayer_manager.get_synced_object(*index) else {
                return told.passed_at.is_none();
            };
            let interval = f64::from(1.0 / game.syncable(object).send_rate_per_second);
            if told.passed_at.is_none_or(|before| now >= before + interval) {
                told.passed_at = Some(now);
                due.push(told.latest.clone());
            }
            true
        });
        due
    }
}
