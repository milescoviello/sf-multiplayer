use std::collections::BTreeMap;
use std::sync::Arc;

use sf_characters::{Brawl, Fighter, MAP, Moment, News};
use sf_maps::{GameMap, Part, Tree, UnityRandom};
use sf_physics::math::{Transform, Vec3};
use sf_physics::unity::{euler_degrees, from_euler_degrees};
use sf_protocol::wire::{Reader, Writer};
use sf_protocol::{MsgType, channel};
use sf_stage::{Happening, Level, Stage, State};

use crate::files::GameFiles;
use crate::ids::Ids;
use crate::objects::{Followed, Thing};
use crate::players::Seat;
use crate::weapons::OnGround;

const COUNTDOWN_SECONDS: f64 = 1.0;
const MOST_STEPS_AT_ONCE: f64 = 6.0;
const NO_INDEX: u16 = u16::MAX;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub kind: MsgType,
    pub channel: u8,
    pub body: Vec<u8>,
}

pub struct World {
    pub(crate) files: Arc<GameFiles>,
    pub(crate) stage: Stage,
    pub(crate) brawl: Brawl,
    pub(crate) now: f64,
    pub(crate) map: Option<usize>,
    pub(crate) seats: BTreeMap<u8, Seat>,
    pub(crate) followed: Vec<Followed>,
    pub(crate) platforms: Vec<(usize, [f32; 2])>,
    pub(crate) weapons: BTreeMap<u16, OnGround>,
    pub(crate) weapon_ids: Ids,
    pub(crate) object_ids: Ids,
    pub(crate) events: Vec<Event>,
    map_infos: Vec<Vec<u8>>,
    fight_at: Option<f64>,
    owed: f64,
}

impl World {
    pub fn new(files: Arc<GameFiles>, random: UnityRandom) -> Self {
        let mut brawl = Brawl::new(files.anatomy.clone());
        (brawl.is_fight_on, brawl.is_network_match) = (false, true);
        let mut stage = Stage::new(&files.pack.physics);
        stage.random = random;
        Self {
            stage,
            files,
            brawl,
            now: 0.0,
            map: None,
            seats: BTreeMap::new(),
            followed: vec![],
            platforms: vec![],
            weapons: BTreeMap::new(),
            weapon_ids: Ids::default(),
            object_ids: Ids::default(),
            events: vec![],
            map_infos: vec![],
            fight_at: None,
            owed: 0.0,
        }
    }

    pub fn unload(&mut self) {
        *self = Self::new(self.files.clone(), self.stage.random.clone());
    }

    pub fn load(&mut self, scene: u32) {
        self.unload();
        let files = self.files.clone();
        self.map = files.pack.maps.iter().position(|map| map.scene == scene);
        let Some(GameMap { tree, .. }) = self.map.map(|map| &files.pack.maps[map]) else { return };
        if let Some(start) = &files.pack.start {
            self.brawl.open_the_start_scene_without_its_room(&mut self.stage, start);
        }
        self.brawl.enter(&mut self.stage, tree);
        self.know_the_map(tree);
        self.brawl.bring_the_map_in(&mut self.stage);
        self.hear_the_news();
    }

    /// The game reads the keys of its platforms where the level file keeps the map, beside the screen.
    fn know_the_map(&mut self, tree: &Tree) {
        let Some(level) = self.brawl.levels.get(&MAP) else { return };
        let mut infos = vec![];
        self.platforms = level.keys_of_the_platforms();
        for (node, state) in level.states() {
            if let State::Animation { seconds } = state {
                infos.extend(length_of_an_animation(&tree.nodes[node].name, seconds));
            }
        }
        self.map_infos = infos;
        let mut weapons = vec![];
        for (node, own) in tree.nodes.iter().enumerate() {
            let is_weapon = own.parts.iter().any(|part| matches!(part, Part::WeaponPickup { .. }));
            for part in &own.parts {
                match part {
                    Part::Synced(object) if object.index != NO_INDEX && !is_weapon => {
                        self.follow(object.index, Thing::Node { level: MAP, node });
                    }
                    Part::Destructible(piece) if piece.index != NO_INDEX => {
                        self.follow(piece.index, Thing::Node { level: MAP, node });
                    }
                    Part::WeaponPickup { fly_up_after, unending, .. } if *fly_up_after >= f32::MAX => {
                        weapons.push((node, *unending));
                    }
                    _ => {}
                }
            }
        }
        for (node, stays) in weapons {
            let Some(level) = self.brawl.levels.get(&MAP) else { return };
            let beside = level.place_of(0).position;
            self.register_a_map_weapon(node, stays, level.place_of(node).position - beside);
        }
    }

    pub fn start_fight(&mut self) {
        self.fight_at = Some(self.now + COUNTDOWN_SECONDS);
    }

    /// Time stands still in the game from the moment a map has slid in until the countdown ends.
    pub fn advance(&mut self, seconds: f64) {
        self.now += seconds;
        if self.map.is_none() || self.fight_at.is_none_or(|at| self.now < at) {
            return;
        }
        self.brawl.is_fight_on = true;
        let step = f64::from(self.stage.scene.settings.step_seconds);
        self.owed = (self.owed + seconds).min(step * MOST_STEPS_AT_ONCE);
        while self.owed >= step {
            self.owed -= step;
            self.step();
        }
    }

    fn step(&mut self) {
        let seconds = self.stage.scene.settings.step_seconds;
        self.correct_the_players();
        self.brawl.step(&mut self.stage);
        self.brawl.every_frame(&mut self.stage, Moment { seconds, real_seconds: seconds });
        self.stage.draw_the_noise_of_the_picture();
        self.hear_the_news();
        self.tell_where_things_are(seconds);
        self.forget_what_only_shows();
    }

    fn forget_what_only_shows(&mut self) {
        self.brawl.fighters.iter_mut().for_each(|Fighter { events, .. }| events.clear());
        self.brawl.bursts.clear();
        self.brawl.blasts.clear();
        self.brawl.scorches.clear();
        self.brawl.shakes.clear();
    }

    fn hear_the_news(&mut self) {
        for news in std::mem::take(&mut self.brawl.news) {
            match news {
                News::Spawned { thing, spawnable, place, is_shared } => {
                    self.tell_of_a_spawn(thing, spawnable as u16, &place, is_shared);
                }
                News::Happened { level, what: Happening::Break { node, force, multiplier } } => {
                    self.tell_of_a_break(level, node, force, multiplier);
                }
                News::Happened { level, what: Happening::Gone { node } } => self.forget_what_is_under(level, node),
                News::Happened { level: MAP, what: Happening::Choose { node, chosen } } => {
                    let name = self.brawl.levels.get(&MAP).map_or(0, |level| level.tree.nodes[node].name.len());
                    self.map_infos.push(std::iter::once(name).chain(chosen).map(|part| part as u8).collect());
                }
                News::Happened { .. } | News::BossWeaponIsGone { .. } => {}
            }
        }
    }

    /// Snakes and barrels need a shared number to chase and blow up for everyone; the game leaves it out on its maps.
    fn tell_of_a_spawn(&mut self, made: sf_characters::Thing, spawnable: u16, place: &Transform, is_shared: bool) {
        const WEAPON: u8 = 1;
        const SYNCED: u8 = 2;
        let thing = Thing::of(made);
        let object = (is_shared || self.has_to_be_shared(made)).then(|| self.object_ids.next());
        let weapon = matches!(thing, Thing::Loose(_)).then(|| self.weapon_ids.next());
        let mut body = Writer::with_capacity(27);
        body.u16(spawnable).f32(place.position.y).f32(place.position.z);
        let Vec3 { x, y, z } = euler_degrees(place.rotation);
        for angle in [x, y, z] {
            body.f32(angle);
        }
        body.u8(if object.is_some() { SYNCED } else { 0 } | if weapon.is_some() { WEAPON } else { 0 });
        object.iter().chain(&weapon).for_each(|id| {
            body.u16(*id);
        });
        self.events.push(Event { kind: MsgType::OBJECT_SPAWNED, channel: channel::DEFAULT, body: body.finish() });
        if let Some(object) = object {
            self.follow(object, thing);
        }
        if let Some(weapon) = weapon {
            self.weapons.insert(weapon, OnGround::of(Some(thing), object.unwrap_or(NO_INDEX)));
        }
    }

    fn has_to_be_shared(&self, made: sf_characters::Thing) -> bool {
        match made {
            sf_characters::Thing::Device(device) => {
                self.brawl.devices.get(&device).is_some_and(|device| device.snake.is_some())
            }
            sf_characters::Thing::Level(level) => self.brawl.levels.get(&level).is_some_and(|level| {
                let mut parts = level.tree.nodes.iter().flat_map(|node| &node.parts);
                parts.any(|part| matches!(part, Part::Destructible(_)))
            }),
            sf_characters::Thing::Loose(_) => false,
        }
    }

    pub fn spawn_object(&mut self, request: &[u8]) {
        let mut reader = Reader::new(request);
        let Some(spawnable) = reader.u16() else { return };
        let mut numbers = [0.0; 5];
        for number in &mut numbers {
            let Some(value) = reader.f32().filter(|value: &f32| f32::is_finite(*value)) else { return };
            *number = value;
        }
        if self.map.is_none() {
            return;
        }
        let [y, z, turns @ ..] = numbers;
        let place = Transform { position: Vec3 { x: 0.0, y, z }, rotation: from_euler_degrees(turns) };
        self.brawl.spawn(&mut self.stage, usize::from(spawnable), place);
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub fn has_no_weapon_drops(&self) -> bool {
        self.map.is_some_and(|map| self.files.pack.maps[map].no_weapon_drops)
    }

    pub fn extra_weapon_delay(&self) -> f64 {
        self.map.map_or(0.0, |map| f64::from(self.files.pack.maps[map].extra_weapon_delay))
    }

    pub fn map_infos(&self) -> Vec<Vec<u8>> {
        self.map_infos.clone()
    }

    pub(crate) fn level(&self, id: u64) -> Option<&Level> {
        self.brawl.levels.get(&id)
    }
}

pub fn length_of_an_animation(name: &str, seconds: f32) -> Option<Vec<u8>> {
    let after_the_length = name.len().checked_sub(1)?;
    let mut info = Writer::default();
    info.u8(name.len() as u8).f32(seconds).bytes(&vec![0; after_the_length]);
    Some(info.finish())
}
