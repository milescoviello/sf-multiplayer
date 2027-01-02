use sf_maps::{BuiltByHand, Part, Tree};
use sf_physics::BodyId;
use sf_physics::math::{Transform, Vec3};
use sf_physics::unity::pose_rotation;
use sf_stage::{Frame, Happening, Level, Luck, People, Side, Stage};

use crate::bomb_spawn::BombSpawn;
use crate::devices::{Source, instantiated_at};
use crate::fighter::{Brawl, Piece};
use crate::killing_floor;

pub const MAP: u64 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thing {
    Level(u64),
    Device(u64),
    Loose(BodyId),
}

#[derive(Clone, Debug)]
pub enum News {
    Spawned { thing: Thing, spawnable: usize, place: Transform, is_shared: bool },
    AsksForASpawn { spawnable: usize, at: Vec3, degrees: Vec3, is_shared: bool },
    Happened { level: u64, what: Happening },
    OfADevice { device: u64, what: Happening },
    OfAShot { volley: u64, clip: usize },
    BossWeaponIsGone { ability: usize },
}

impl Brawl {
    pub fn enter(&mut self, stage: &mut Stage, map: &Tree) {
        self.load(stage, map);
        if let Some(level) = self.levels.get_mut(&MAP) {
            level.update(stage, Frame::of(0.0));
        }
    }

    pub fn load(&mut self, stage: &mut Stage, map: &Tree) {
        let level = Level::load(stage, map, self.luck());
        self.killing_floors = killing_floor::all_of(&level);
        self.levels.insert(MAP, level);
    }

    pub fn size_what_was_built_by_hand(&mut self, stage: &mut Stage, built: Option<&BuiltByHand>) {
        const ROOT: usize = 0;
        let (Some(built), Some(level)) = (built, self.levels.get_mut(&MAP)) else { return };
        level.act_at(stage, ROOT, 0.0, |own| {
            for (node, size) in &built.sizes_after_it_was_made {
                own.set_scale(*node as usize, Vec3::from_array(*size));
            }
            own.set_position(ROOT, Vec3::from_array(built.moves_to));
            built.goes_at_once.iter().for_each(|node| own.destroy(*node as usize));
        });
    }

    pub fn bring_the_map_in(&mut self, stage: &mut Stage) {
        if let Some(map) = self.levels.get_mut(&MAP) {
            map.arrive(stage);
        }
        self.hear_the_levels(stage);
    }

    pub(crate) fn luck(&mut self) -> Luck {
        self.lucks.pop_front().unwrap_or_default()
    }

    pub fn spawn(&mut self, stage: &mut Stage, spawnable: usize, place: Transform) -> Option<Thing> {
        let makes = self.anatomy.makes.clone();
        let tree = makes.spawnables.get(spawnable)?;
        let parts = || tree.nodes.iter().flat_map(|node| &node.parts);
        let weapon = parts().find_map(|part| match part {
            Part::WeaponPickup { id, .. } => usize::try_from(*id).ok(),
            _ => None,
        });
        if let Some(weapon) = weapon {
            let body = self.drop_from_the_sky(stage, weapon, place.position, place.rotation)?;
            return Some(Thing::Loose(body));
        }
        if parts().any(|part| matches!(part, Part::Snake(_) | Part::BlackHole)) {
            return self.make(stage, Source::Spawned(spawnable), place, None).map(Thing::Device);
        }
        self.levels_spawned += 1;
        let mut level = Level::build_at(stage, tree, &instantiated_at(place), self.luck());
        level.awake(stage);
        self.levels.insert(self.levels_spawned, level);
        let made = Thing::Level(self.levels_spawned);
        self.let_it_begin(stage, made);
        Some(made)
    }

    pub(crate) fn tell_who_is_who(&self, level: &mut Level) {
        level.people.clone_from(&self.people);
        level.is_fight_on = self.is_fight_on;
    }

    pub(crate) fn prepare_the_levels(&mut self) {
        let limbs =
            self.fighters.iter().enumerate().flat_map(|(index, own)| own.bodies.iter().map(move |rig| (*rig, index)));
        let weapons = self.owners.iter().filter(|(_, (_, piece))| *piece == Piece::Weapon);
        let people: People = limbs.chain(weapons.map(|(rig, (index, _))| (*rig, *index))).collect();
        self.people = people.into();
        if self.levels.is_empty() {
            return;
        }
        let mut levels = std::mem::take(&mut self.levels);
        for level in levels.values_mut() {
            self.tell_who_is_who(level);
        }
        self.levels = levels;
        self.hazards = self.levels.values().flat_map(Level::hazards).collect();
    }

    pub(crate) fn pass_the_levels(&mut self, stage: &mut Stage, frame: Frame, are_next: impl Fn(u64) -> bool) {
        for id in self.levels.keys().copied().filter(|id| are_next(*id)).collect::<Vec<_>>() {
            self.levels.get_mut(&id).into_iter().for_each(|level| level.begin_the_updates(stage, frame));
            while self.levels.get_mut(&id).is_some_and(|level| level.go_on_with_the_updates(stage)) {
                self.hear_the_levels(stage);
            }
        }
        self.hear_the_levels(stage);
    }

    pub(crate) fn go_on_with_the_levels(&mut self, stage: &mut Stage, updated: &[u64]) {
        self.levels
            .iter_mut()
            .filter(|(id, _)| updated.contains(id))
            .for_each(|(_, level)| level.go_on_after_the_updates(stage));
        self.hear_the_levels(stage);
    }

    pub(crate) fn end_the_frame_of_the_levels(&mut self, stage: &mut Stage) {
        self.levels.values_mut().for_each(|level| level.end_the_frame(stage));
        self.hear_the_levels(stage);
    }

    pub(crate) fn hear_the_levels(&mut self, stage: &mut Stage) {
        while let Some((id, happened)) = self.what_happened_first() {
            for what in happened {
                match what {
                    Happening::Spawn { spawnable, place, degrees, is_shared, removed_off_screen } => {
                        let spawnable = usize::from(spawnable);
                        if stage.side == Side::Host {
                            let at = place.position;
                            self.news.push(News::AsksForASpawn { spawnable, at, degrees, is_shared });
                        }
                        let makes = stage.side.makes_shared_things();
                        let thing = makes.then(|| self.spawn(stage, spawnable, place)).flatten();
                        if removed_off_screen && let Some(Thing::Level(id)) = thing {
                            self.levels.get_mut(&id).into_iter().for_each(Level::remove_off_screen);
                        }
                        let spawned = thing.map(|thing| News::Spawned { thing, spawnable, place, is_shared });
                        self.news.extend(spawned);
                    }
                    Happening::Make { effect, place, .. } => {
                        self.make(stage, Source::Effect(usize::from(effect)), place, None);
                    }
                    Happening::Shake(toward) => self.shakes.push(toward),
                    Happening::Carry { body, by } => self.carry(stage, body, by),
                    what => {
                        if let Happening::Gone { node } = what {
                            BombSpawn::on_destroy(self, stage, (id, node));
                        }
                        if id != MAP && matches!(what, Happening::Gone { node: 0 }) {
                            self.levels.remove(&id);
                        }
                        self.news.push(News::Happened { level: id, what });
                    }
                }
            }
        }
    }

    /// A piece that breaks in a step shakes the camera in the same step.
    pub(crate) fn hear_the_shakes_of_the_levels(&mut self) {
        for level in self.levels.values_mut() {
            let shakes = level.happened.extract_if(.., |what| matches!(what, Happening::Shake(_)));
            self.shakes.extend(
                shakes.filter_map(|what| if let Happening::Shake(toward) = what { Some(toward) } else { None }),
            );
        }
    }

    pub(crate) fn carry(&mut self, stage: &mut Stage, body: BodyId, by: Vec3) {
        let of_devices = self.devices.values_mut().map(|device| &mut device.level);
        let holder = self.levels.values_mut().chain(of_devices).find_map(|level| Some((level.node_of(body)?, level)));
        if let Some((node, level)) = holder {
            level.shift(stage, node, by);
        } else if let Some(loose) = self.loose.get(&body) {
            loose.shift(stage, by);
        } else {
            let Transform { position, rotation } = stage.scene.bodies[body].pose();
            stage.scene.place(body, &Transform { position: position + by, rotation: pose_rotation(rotation) });
        }
    }

    fn what_happened_first(&mut self) -> Option<(u64, Vec<Happening>)> {
        let (id, level) = self.levels.iter_mut().find(|(_, level)| !level.happened.is_empty())?;
        Some((*id, std::mem::take(&mut level.happened)))
    }

    pub(crate) fn piece_with(&self, body: BodyId) -> Option<(u64, usize, f32)> {
        self.levels.iter().find_map(|(id, level)| {
            let node = level.node_of(body)?;
            level.tree.nodes[node].parts.iter().find_map(|part| match part {
                Part::Destructible(piece) => Some((*id, node, piece.threshold)),
                _ => None,
            })
        })
    }

    pub(crate) fn note_who_struck(&mut self, body: BodyId, damager: Option<usize>) {
        if let Some((level, node, _)) = self.piece_with(body) {
            match damager {
                Some(damager) => self.piece_damagers.insert((level, node), damager),
                None => self.piece_damagers.remove(&(level, node)),
            };
        }
    }

    pub(crate) fn what_crushes(&self, body: BodyId) -> Option<(Vec3, Option<usize>)> {
        let (id, node, _) = self.piece_with(body)?;
        Some((self.levels.get(&id)?.middle_of(node), self.piece_damagers.get(&(id, node)).copied()))
    }

    pub(crate) fn dent(&mut self, stage: &mut Stage, body: BodyId, force: Vec3) {
        if let Some((id, node, _)) = self.piece_with(body)
            && let Some(level) = self.levels.get_mut(&id)
        {
            level.strike(stage, node, force, 1.0);
        }
    }
}
