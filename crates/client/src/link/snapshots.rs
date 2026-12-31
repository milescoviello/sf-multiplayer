use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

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
    waiting: Option<Vec<u8>>,
    passed_at: Option<Instant>,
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
            self.objects.entry(index).or_default().waiting = Some(message.finish());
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

    /// The game divides by the time between two updates of an object, so it gets them as far apart as its host sends them.
    pub fn objects_due(&mut self, now: Instant, game: &mut Game) -> Vec<Vec<u8>> {
        let mut due = Vec::new();
        for (index, told) in self.objects.iter_mut().filter(|(_, told)| told.waiting.is_some()) {
            let Some(object) = game.multiplayer_manager.get_synced_object(*index) else { continue };
            let interval = Duration::from_secs_f32(1.0 / game.syncable(object).send_rate_per_second);
            if told.passed_at.is_none_or(|before| now >= before + interval) {
                told.passed_at = Some(now);
                due.extend(told.waiting.take());
            }
        }
        due
    }
}
