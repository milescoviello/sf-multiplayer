use std::net::SocketAddr;

use sf_maps::MapPack;
use sf_protocol::wire::Reader;
use sf_protocol::{MsgType, Packet, channel};

use crate::clients::Player;
use crate::lobby::Lobby;
use crate::maps::{matches, plain};
use crate::settings::{Settings, WeaponDrops};

const DROP_HEIGHT: f32 = 11.0;
const WIDEST_DROP: f32 = 8.0;
const ANOTHER_AT_ONCE: f32 = 0.1;
const MOST_AT_ONCE: usize = 8;
const SCENES_WITH_PRESENTS: std::ops::RangeInclusive<u32> = 104..=124;
const REPEATED_RELEASE_SECONDS: f64 = 1.0;
const PUSHES_PER_SECOND: f64 = 40.0;
const FORCE_MODE_IMPULSE: u8 = 1;

#[derive(Default)]
pub struct DropTimer {
    pub next: Option<f64>,
    left_side: bool,
}

struct Choice {
    id: u8,
    name: String,
    rarity: u8,
    in_lobby_pool: bool,
}

pub struct WeaponBag {
    choices: Vec<Choice>,
    only: Vec<u8>,
    bag: Vec<u8>,
}

impl WeaponBag {
    pub fn new(settings: &Settings, pack: &MapPack) -> Result<Self, String> {
        for wanted in &settings.weapons {
            if !pack.weapons.iter().any(|weapon| matches(wanted, &weapon.category, &weapon.name)) {
                return Err(format!("{}: there is no weapon {wanted}", settings.code));
            }
        }
        let pool = |weapon: &sf_maps::Weapon| {
            let listed = settings.weapons.iter().any(|wanted| matches(wanted, &weapon.category, &weapon.name));
            if settings.weapons.is_empty() { weapon.selected } else { listed }
        };
        let choices = pack
            .weapons
            .iter()
            .map(|weapon| Choice {
                id: weapon.id,
                name: weapon.name.clone(),
                rarity: weapon.rarity,
                in_lobby_pool: pool(weapon),
            })
            .collect();
        Ok(Self { choices, only: vec![], bag: vec![] })
    }

    pub fn draw(&mut self, random: &mut fastrand::Rng) -> Option<u8> {
        if self.bag.is_empty() {
            let allowed = |choice: &&Choice| {
                if self.only.is_empty() { choice.in_lobby_pool } else { self.only.contains(&choice.id) }
            };
            let copies = |choice: &Choice| std::iter::repeat_n(choice.id, choice.rarity as usize);
            self.bag = self.choices.iter().filter(allowed).flat_map(copies).collect();
        }
        (!self.bag.is_empty()).then(|| self.bag.swap_remove(random.usize(..self.bag.len())))
    }

    pub fn allow_only(&mut self, list: &str) -> Result<(), String> {
        let find = |wanted: &str| {
            let number: Option<u8> = wanted.parse().ok();
            let found = |choice: &&Choice| number == Some(choice.id) || plain(&choice.name) == plain(wanted);
            self.choices
                .iter()
                .find(found)
                .map(|choice| choice.id)
                .ok_or_else(|| format!("There is no weapon {wanted}."))
        };
        let names = list.split(',').map(str::trim).filter(|name| !name.is_empty());
        self.only = names.map(find).collect::<Result<_, _>>()?;
        self.bag.clear();
        Ok(())
    }

    pub fn allow_all(&mut self) {
        self.only.clear();
        self.bag.clear();
    }

    pub fn allowed(&self) -> Option<String> {
        let names = self.choices.iter().filter(|choice| self.only.contains(&choice.id)).map(|choice| &*choice.name);
        (!self.only.is_empty()).then(|| names.collect::<Vec<_>>().join(", "))
    }
}

impl Lobby {
    pub(crate) fn tick_weapon_drops(&mut self) {
        let due = self.drops.next.is_some_and(|at| self.now >= at);
        if !due || !self.round.fighting || self.settings.weapon_drops == WeaponDrops::None {
            return;
        }
        if self.world.has_no_weapon_drops() {
            self.drops.next = None;
            return;
        }
        for _ in 0..MOST_AT_ONCE {
            self.drop_weapon();
            if self.random.f32() >= ANOTHER_AT_ONCE {
                break;
            }
        }
        let wait = self.settings.weapon_drops.next_delay(&mut self.random) + self.world.extra_weapon_delay();
        self.drops.next = Some(self.now + wait);
    }

    fn drop_weapon(&mut self) {
        let Some(weapon) = self.bag.draw(&mut self.random) else { return };
        let side = if self.drops.left_side { -1.0 } else { 1.0 };
        self.drops.left_side = !self.drops.left_side;
        let place = [DROP_HEIGHT, side * self.random.f32() * WIDEST_DROP];
        let as_present = SCENES_WITH_PRESENTS.contains(&self.round.scene);
        let body = self.world.spawn_weapon(weapon, place, as_present);
        self.broadcast(Packet::new(MsgType::WEAPON_SPAWNED, &body));
    }

    pub(crate) fn pickup_requested(&mut self, from: SocketAddr, body: &[u8]) {
        if !self.hold_pickup(from, body) {
            self.grant_pickup(from, body);
        }
    }

    pub(crate) fn grant_pickup(&mut self, from: SocketAddr, body: &[u8]) {
        let mut reader = Reader::new(body);
        let (Some(player), Some(weapon)) = (reader.u8(), reader.u16()) else { return };
        let Some(client) = self.clients.at_mut(from) else { return };
        let Some(player) = client.player_mut(player).filter(|_| self.world.take_weapon(weapon)) else { return };
        player.pickups_since_release += 1;
        self.broadcast(Packet::new(MsgType::WEAPON_WAS_PICKED_UP, body).on(channel::EVENTS));
    }

    /// Throwing again before the first throw's echo arrives would make a copy per request. After a second it is
    /// allowed anyway, so a missed pickup can't leave a player unable to throw.
    fn may_release(&mut self, from: SocketAddr, is_meant: impl Fn(&Player) -> bool) -> bool {
        let now = self.now;
        let Some(client) = self.clients.at_mut(from) else { return false };
        let may = |player: &&mut Player| {
            let repeated = player.released_at.is_some_and(|at| now - at < REPEATED_RELEASE_SECONDS);
            is_meant(player) && (player.pickups_since_release > 0 || !repeated)
        };
        let releasing = client.players.iter_mut().filter(may).max_by_key(|player| player.pickups_since_release > 0);
        let Some(player) = releasing else { return false };
        (player.pickups_since_release, player.released_at) = (0, Some(now));
        true
    }

    pub(crate) fn drop_requested(&mut self, from: SocketAddr, body: &[u8]) {
        if body.len() >= 7 && self.may_release(from, |_| true) {
            let dropped = self.world.drop_weapon(body);
            self.broadcast(Packet::new(MsgType::WEAPON_DROPPED, &dropped));
        }
    }

    pub(crate) fn throw_requested(&mut self, from: SocketAddr, slot: u8, body: &[u8]) {
        if body.len() >= 8 && self.may_release(from, |player| player.slot == slot) {
            let thrown = self.world.throw_weapon(slot, body);
            self.broadcast(Packet::new(MsgType::WEAPON_THROWN, &thrown).on(channel::player_event(slot)));
        }
    }

    /// Only impulses are taken: a bullet sends nothing else, and a velocity change would have no limit.
    pub(crate) fn push_object(&mut self, from: SocketAddr, body: &[u8]) {
        let mut reader = Reader::new(body);
        let fields = (reader.u16(), reader.u8(), reader.i8(), reader.i8(), reader.u8());
        let (Some(object), Some(part), Some(y), Some(z), Some(FORCE_MODE_IMPULSE)) = fields else { return };
        let now = self.now;
        let Some(client) = self.clients.at_mut(from) else { return };
        let refilled = client.push_tokens + (now - client.push_tokens_at) * PUSHES_PER_SECOND;
        client.push_tokens = refilled.min(PUSHES_PER_SECOND);
        client.push_tokens_at = now;
        if client.push_tokens >= 1.0 {
            client.push_tokens -= 1.0;
            self.world.push(object, part, [f32::from(y) * 100.0, f32::from(z) * 100.0]);
        }
    }

    pub(crate) fn client_spawned_object(&mut self, from: SocketAddr, packet: &Packet) {
        const PLAIN_OBJECT: u8 = 0;
        if packet.body.get(22) != Some(&PLAIN_OBJECT) {
            return;
        }
        let Some(steam_id) = self.clients.at(from).map(|client| client.steam_id) else { return };
        self.broadcast(packet.from_user(steam_id));
        self.world.spawn_object(packet.body);
    }

    pub(crate) fn object_hello(&mut self, from: SocketAddr, packet: &Packet) {
        let Some(object) = Reader::new(packet.body).u16() else { return };
        if let Some(state) = self.world.object_state(object) {
            self.send(from, Packet::new(MsgType::OBJECT_HELLO, &state).on(packet.channel));
        }
    }
}
