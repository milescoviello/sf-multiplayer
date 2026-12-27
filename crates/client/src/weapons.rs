use glam::{Affine3A, EulerRot, Quat, Vec2, Vec3};
use sf_characters::{Source, Toss};
use sf_maps::draw::{DroppedWeapon, LyingWeapon, Scene};
use sf_physics::BodyId;
use sf_physics::math::vec3;
use sf_protocol::wire::{Reader, Writer};

use crate::arena::Arena;
use crate::net::MovedObject;
use crate::place::{Placed, facing, turned};

const HUNDREDTHS: f32 = 100.0;
const DROP_LEAP: f32 = 25.0;
const EMPTY_TUMBLE: f32 = 20.0;
const UPDATES_WAIT_AFTER_A_DROP: f32 = 0.3;
const LONGEST_GLIDE: f32 = 0.4;
const SAME_PLACE: f32 = 0.1;
const OUT_OF_SIGHT: f32 = -50.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Model {
    Held(u8),
    Dropped(u8),
    Present,
    Crown,
    Shot { source: Source, flight: u8 },
    Part { of: Thing, node: u16 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Thing {
    Made(Source),
    InHand(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ids {
    pub weapon: u16,
    pub object: u16,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Appears {
    Falling { as_present: bool },
    Dropped { toward: Vec2 },
    Thrown { toward: Vec2, aim: Vec2 },
    PutAway { degrees: Vec2 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NewWeapon {
    pub ids: Option<Ids>,
    pub weapon: u8,
    pub at: Vec2,
    pub appears: Appears,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapWeapon {
    pub ids: Ids,
    pub at: Vec2,
}

fn hundredths(data: &mut Reader) -> Option<Vec2> {
    Some(Vec2::new(data.i16()?.into(), data.i16()?.into()) / HUNDREDTHS)
}

fn direction(data: &mut Reader) -> Option<Vec2> {
    Some(Vec2::new(data.i8()?.into(), data.i8()?.into()) / HUNDREDTHS)
}

fn ids(data: &mut Reader) -> Option<Ids> {
    Some(Ids { weapon: data.u16()?, object: data.u16()? })
}

impl NewWeapon {
    pub fn spawned(body: &[u8]) -> Option<Self> {
        let mut data = Reader::new(body);
        let weapon = data.u8()?;
        let at = Vec2::new(data.i8()?.into(), data.i8()?.into());
        let ids = ids(&mut data);
        Some(Self { weapon, at, ids, appears: Appears::Falling { as_present: data.u8()? == 1 } })
    }

    pub fn dropped(body: &[u8]) -> Option<Self> {
        let mut data = Reader::new(body);
        let weapon = data.u8()?.checked_sub(1)?;
        let at = hundredths(&mut data)?;
        let appears = Appears::Dropped { toward: direction(&mut data)? };
        Some(Self { weapon, at, appears, ids: ids(&mut data) })
    }

    pub fn thrown(body: &[u8]) -> Option<Self> {
        let mut data = Reader::new(body);
        let is_empty = data.u8()? != 0;
        let weapon = data.u8()?.checked_sub(1)?;
        let at = hundredths(&mut data)?;
        if is_empty {
            return Some(Self { weapon, at, ids: None, appears: Appears::PutAway { degrees: direction(&mut data)? } });
        }
        let appears = Appears::Thrown { toward: direction(&mut data)?, aim: direction(&mut data)? };
        Some(Self { weapon, at, appears, ids: ids(&mut data) })
    }
}

fn put_place(body: &mut Writer, at: Vec2, toward: Vec2) {
    let [up, across] = (at * HUNDREDTHS).to_array().map(|part| part as i16);
    body.i16(up).i16(across);
    put_direction(body, toward);
}

fn put_direction(body: &mut Writer, toward: Vec2) {
    let [up, across] = (toward * HUNDREDTHS).to_array().map(|part| part as i8);
    body.i8(up).i8(across);
}

pub fn drop_request(weapon: u8, at: Vec2, toward: Vec2) -> Vec<u8> {
    let mut body = Writer::default();
    body.u8(weapon + 1);
    put_place(&mut body, at, toward);
    body.finish()
}

pub fn put_away_request(weapon: u8, at: Vec2, degrees: Vec2) -> Vec<u8> {
    const EMPTY: u8 = 1;
    let mut body = Writer::default();
    body.u8(EMPTY).u8(weapon + 1);
    put_place(&mut body, at, degrees);
    body.finish()
}

pub fn throw_request(weapon: u8, at: Vec2, toward: Vec2, aim: Vec2) -> Vec<u8> {
    const STILL_LOADED: u8 = 0;
    let mut body = Writer::default();
    body.u8(STILL_LOADED).u8(weapon + 1);
    put_place(&mut body, at, toward);
    put_direction(&mut body, aim);
    body.finish()
}

impl MapWeapon {
    pub fn all(body: &[u8]) -> Option<Vec<Self>> {
        let mut data = Reader::new(body);
        let count = data.u16()?;
        (0..count).map(|_| Some(Self { at: Vec2::new(data.f32()?, data.f32()?), ids: ids(&mut data)? })).collect()
    }
}

#[derive(Clone, Copy)]
struct Glide {
    from: (Vec2, f32),
    to: (Vec2, f32),
    seconds: f32,
    gone: f32,
}

impl Glide {
    fn now(&self) -> (Vec2, f32) {
        let share = if self.seconds > 0.0 { (self.gone / self.seconds).min(1.0) } else { 1.0 };
        (self.from.0.lerp(self.to.0, share), self.from.1 + (self.to.1 - self.from.1) * share)
    }
}

#[derive(Clone, Copy)]
enum Motion {
    Lies,
    Tumbles { fall: f32 },
    Glides(Glide),
}

struct Loose {
    ids: Option<Ids>,
    model: Model,
    weapon: u8,
    body: Option<BodyId>,
    at: Vec2,
    rotation: Quat,
    motion: Motion,
    deaf_for: f32,
    since_update: f32,
    left: f32,
    stays_when_taken: bool,
}

pub struct Weapons {
    kinds: Vec<Option<LyingWeapon>>,
    gravity: f32,
    loose: Vec<Loose>,
}

impl Weapons {
    pub fn new(dropped: &[Option<DroppedWeapon>], gravity: f32) -> Self {
        let kinds = dropped.iter().map(|weapon| weapon.as_ref().map(|weapon| weapon.lying)).collect();
        Self { kinds, gravity, loose: Vec::new() }
    }

    pub fn add(&mut self, new: &NewWeapon, by: Option<usize>, arena: &mut Arena) {
        let Some(kind) = self.kinds.get(usize::from(new.weapon)).copied().flatten() else { return };
        let (rotation, toss) = match new.appears {
            Appears::Falling { .. } => (Quat::IDENTITY, Some(Toss::Falls)),
            Appears::Dropped { toward } => {
                (facing(toward), Some(Toss::Drops { by: None, leaps: DROP_LEAP, spins: true }))
            }
            Appears::Thrown { toward, aim } => {
                let flies = by.map(|by| Toss::Flies { by, aim: vec3(0.0, aim.x, aim.y) });
                (facing(toward), flies.or(Some(Toss::Falls)))
            }
            Appears::PutAway { degrees } => {
                (Quat::from_euler(EulerRot::YXZ, degrees.x.to_radians(), 0.0, degrees.y.to_radians()), None)
            }
        };
        if let Some(ids) = new.ids {
            let reuses = |old: Ids| old.object == ids.object || old.weapon == ids.weapon;
            self.remove(arena, |loose| loose.ids.is_some_and(reuses));
        }
        self.loose.push(Loose {
            ids: new.ids,
            model: match new.appears {
                Appears::Falling { as_present: true } => Model::Present,
                Appears::PutAway { .. } => Model::Held(new.weapon),
                _ => Model::Dropped(new.weapon),
            },
            weapon: new.weapon,
            body: toss.and_then(|toss| arena.lay(new.weapon, new.at, rotation, toss)),
            at: new.at,
            rotation,
            motion: if toss.is_some() { Motion::Lies } else { Motion::Tumbles { fall: 0.0 } },
            deaf_for: if matches!(new.appears, Appears::Falling { .. }) { 0.0 } else { UPDATES_WAIT_AFTER_A_DROP },
            since_update: 0.0,
            left: kind.vanishes_after_seconds.unwrap_or(f32::INFINITY),
            stays_when_taken: kind.stays_when_taken,
        });
    }

    fn remove(&mut self, arena: &mut Arena, is_gone: impl Fn(&Loose) -> bool) {
        self.loose.retain(|loose| {
            let is_gone = is_gone(loose);
            if let Some(body) = loose.body.filter(|_| is_gone) {
                arena.take_away(body);
            }
            !is_gone
        });
    }

    pub fn lie_on(&mut self, scene: &mut Scene, arena: &mut Arena) {
        self.remove(arena, |_| true);
        let placed = Placed::of(scene);
        for (node, data) in scene.nodes.iter_mut().enumerate().filter(|(node, _)| placed.shown[*node]) {
            let Some(lying) = data.weapon else { continue };
            data.active = false;
            let (_, rotation, at) = placed.world[node].to_scale_rotation_translation();
            let at = Vec2::new(at.y, at.z);
            self.loose.push(Loose {
                ids: None,
                model: Model::Dropped(lying.weapon),
                weapon: lying.weapon,
                body: arena.lay(lying.weapon, at, rotation, Toss::Falls),
                at,
                rotation,
                motion: Motion::Lies,
                deaf_for: 0.0,
                since_update: 0.0,
                left: lying.vanishes_after_seconds.unwrap_or(f32::INFINITY),
                stays_when_taken: lying.stays_when_taken,
            });
        }
    }

    pub fn number(&mut self, on_map: &[MapWeapon], arena: &mut Arena) {
        for loose in self.loose.iter_mut().filter(|loose| loose.ids.is_none() && loose.body.is_some()) {
            let same_place = |weapon: &&MapWeapon| weapon.at.distance(loose.at) < SAME_PLACE;
            loose.ids = on_map.iter().find(same_place).map(|weapon| weapon.ids);
        }
        self.remove(arena, |loose| loose.ids.is_none() && loose.body.is_some());
    }

    pub fn take(&mut self, weapon: u16, arena: &mut Arena) -> Option<u8> {
        let is_it = |loose: &Loose| loose.ids.is_some_and(|ids| ids.weapon == weapon);
        let taken = self.loose.iter().find(|loose| is_it(loose)).map(|loose| loose.weapon);
        self.remove(arena, |loose| is_it(loose) && !loose.stays_when_taken);
        taken
    }

    pub fn number_of(&self, body: BodyId) -> Option<u16> {
        self.loose.iter().find(|loose| loose.body == Some(body))?.ids.map(|ids| ids.weapon)
    }

    pub fn follow(&mut self, update: &MovedObject) -> bool {
        let is_it = |loose: &&mut Loose| loose.ids.is_some_and(|ids| ids.object == update.index);
        let Some(loose) = self.loose.iter_mut().find(is_it) else { return false };
        let since = std::mem::take(&mut loose.since_update).min(LONGEST_GLIDE);
        if loose.deaf_for > 0.0 {
            return true;
        }
        let up = loose.rotation * Vec3::Y;
        let now = up.z.atan2(up.y);
        let wanted = update.up[1].atan2(update.up[0]);
        let turn = (wanted - now + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let (from, to) = ((loose.at, now), (Vec2::from(update.position), now + turn));
        loose.motion = Motion::Glides(Glide { from, to, seconds: since, gone: 0.0 });
        true
    }

    pub fn step(&mut self, seconds: f32, arena: &mut Arena) {
        for loose in &mut self.loose {
            loose.deaf_for -= seconds;
            loose.since_update += seconds;
            loose.left -= seconds;
            match &mut loose.motion {
                Motion::Lies => {
                    if let Some(place) = loose.body.and_then(|body| arena.place_of(body)) {
                        let (_, rotation, at) = place.to_scale_rotation_translation();
                        (loose.at, loose.rotation) = (Vec2::new(at.y, at.z), rotation);
                    }
                }
                Motion::Tumbles { fall } => {
                    *fall += self.gravity * seconds;
                    loose.at.x += *fall * seconds;
                    loose.rotation = Quat::from_rotation_x(EMPTY_TUMBLE * seconds) * loose.rotation;
                }
                Motion::Glides(glide) => {
                    glide.gone += seconds;
                    let (at, angle) = glide.now();
                    loose.at = at;
                    loose.rotation = Quat::from_mat3a(&turned([angle.cos(), angle.sin()]));
                    if let Some(body) = loose.body {
                        arena.carry(body, loose.at, loose.rotation);
                    }
                }
            }
        }
        self.remove(arena, |loose| loose.left <= 0.0 || loose.at.x <= OUT_OF_SIGHT);
    }

    pub fn shown(&self) -> impl Iterator<Item = (Model, Affine3A)> {
        self.loose.iter().map(|loose| {
            let at = Vec3::new(0.0, loose.at.x, loose.at.y);
            (loose.model, Affine3A::from_rotation_translation(loose.rotation, at))
        })
    }
}

#[cfg(test)]
mod tests {
    use glam::{Vec2, Vec3};
    use sf_characters::puppet::puppet;
    use sf_maps::PhysicsSettings;
    use sf_maps::draw::{DroppedWeapon, LyingWeapon, Node, Scene};

    use super::{Appears, Ids, MapWeapon, Model, NewWeapon, Weapons, Writer, drop_request, throw_request};
    use crate::arena::Arena;
    use crate::net::MovedObject;

    const IDS: Ids = Ids { weapon: 7, object: 900 };

    fn weapons() -> Weapons {
        let lying = LyingWeapon { weapon: 0, vanishes_after_seconds: Some(60.0), stays_when_taken: false, drag: 3.0 };
        let scene = Scene::default();
        Weapons::new(&[Some(DroppedWeapon { scene, lying, spins_when_thrown: true })], -20.0)
    }

    fn arena() -> Arena {
        Arena::new(puppet(), PhysicsSettings::default())
    }

    fn pass(weapons: &mut Weapons, arena: &mut Arena, frames: u32) {
        for _ in 0..frames {
            arena.step(1.0 / 60.0, 1.0);
            weapons.step(1.0 / 60.0, arena);
        }
    }

    fn only(weapons: &Weapons) -> (Model, Vec3, Vec3) {
        let shown: Vec<_> = weapons.shown().collect();
        let [(model, place)] = shown[..] else { panic!("{} weapons", shown.len()) };
        (model, place.translation.into(), place.transform_vector3(Vec3::Y))
    }

    #[test]
    fn the_messages_are_read_as_the_game_reads_them() {
        let mut spawned = Writer::default();
        spawned.u8(5).i8(11).i8(-8).u16(7).u16(900).u8(1);
        let falling = Appears::Falling { as_present: true };
        let expected = NewWeapon { ids: Some(IDS), weapon: 5, at: Vec2::new(11.0, -8.0), appears: falling };
        assert_eq!(NewWeapon::spawned(&spawned.finish()), Some(expected));

        let (at, left) = (Vec2::new(1.5, -3.2), Vec2::new(0.0, -1.0));
        let mut dropped = Writer::default();
        dropped.bytes(&drop_request(5, at, left)).u16(7).u16(900);
        let drop = Appears::Dropped { toward: left };
        let expected = NewWeapon { ids: Some(IDS), weapon: 5, at, appears: drop };
        assert_eq!(NewWeapon::dropped(&dropped.finish()), Some(expected));

        let mut thrown = Writer::default();
        thrown.bytes(&throw_request(5, at, left, Vec2::new(0.5, -0.5))).u16(7).u16(900);
        let throw = Appears::Thrown { toward: left, aim: Vec2::new(0.5, -0.5) };
        assert_eq!(NewWeapon::thrown(&thrown.finish()), Some(NewWeapon { appears: throw, ..expected }));

        let mut empty = Writer::default();
        empty.u8(1).u8(6).i16(150).i16(-320).i8(100).i8(0).u16(7).u16(900);
        let away = Appears::PutAway { degrees: Vec2::new(1.0, 0.0) };
        assert_eq!(NewWeapon::thrown(&empty.finish()), Some(NewWeapon { ids: None, appears: away, ..expected }));

        let mut on_map = Writer::default();
        on_map.u16(1).f32(-6.6).f32(1.29).u16(7).u16(900);
        assert_eq!(MapWeapon::all(&on_map.finish()), Some(vec![MapWeapon { ids: IDS, at: Vec2::new(-6.6, 1.29) }]));
    }

    #[test]
    fn a_dropped_weapon_leaps_and_then_follows_the_server_until_it_is_taken() {
        let (mut weapons, mut arena) = (weapons(), arena());
        let appears = Appears::Dropped { toward: Vec2::Y };
        weapons.add(&NewWeapon { ids: Some(IDS), weapon: 0, at: Vec2::ZERO, appears }, None, &mut arena);
        let update = MovedObject { index: IDS.object, position: [4.0, 2.0], up: [0.0, 1.0] };
        pass(&mut weapons, &mut arena, 6);
        assert!(weapons.follow(&update), "the update is for this weapon");
        assert!(only(&weapons).1.y > 1.0, "it leaps");
        pass(&mut weapons, &mut arena, 15);
        assert!(weapons.follow(&update));
        pass(&mut weapons, &mut arena, 60);
        let (model, at, up) = only(&weapons);
        assert_eq!(model, Model::Dropped(0));
        assert!(at.abs_diff_eq(Vec3::new(0.0, 4.0, 2.0), 1e-5) && up.abs_diff_eq(Vec3::Z, 1e-5), "{at} {up}");
        assert_eq!(weapons.take(IDS.weapon, &mut arena), Some(0));
        assert_eq!(weapons.shown().count(), 0);
        assert!(!weapons.follow(&update), "a crate can have the number now");
    }

    #[test]
    fn weapons_of_the_map_lie_there_until_the_server_says_otherwise() {
        let lying = LyingWeapon { weapon: 0, vanishes_after_seconds: None, stays_when_taken: false, drag: 3.0 };
        let node = |height: f32| Node {
            name: "Gun".into(),
            parent: None,
            active: true,
            position: [0.0, height, 1.0],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            scripts: vec![],
            network_index: None,
            weapon: Some(lying),
            layer: 0,
            mass: None,
            colliders: vec![],
        };
        let nodes = vec![node(-4.0), node(6.0)];
        let mut scene = Scene { nodes, ..Scene::default() };
        let (mut weapons, mut arena) = (weapons(), arena());
        weapons.lie_on(&mut scene, &mut arena);
        assert!(scene.nodes.iter().all(|node| !node.active), "the map does not draw them a second time");
        assert_eq!(weapons.shown().count(), 2);
        weapons.number(&[MapWeapon { ids: IDS, at: Vec2::new(6.0, 1.0) }], &mut arena);
        assert_eq!(only(&weapons).1, Vec3::new(0.0, 6.0, 1.0));
        assert_eq!(weapons.take(IDS.weapon, &mut arena), Some(0));
        assert_eq!(weapons.shown().count(), 0);
    }

    #[test]
    fn a_thrown_weapon_flies_as_fast_as_in_the_game_and_vanishes_after_its_time() {
        let (mut weapons, mut arena) = (weapons(), arena());
        arena.play(3, Vec2::new(-50.0, 0.0));
        let appears = Appears::Thrown { toward: Vec2::NEG_Y, aim: Vec2::NEG_Y };
        let new = NewWeapon { ids: Some(IDS), weapon: 0, at: Vec2::new(200.0, 0.0), appears };
        weapons.add(&new, arena.fighter_of(3), &mut arena);
        pass(&mut weapons, &mut arena, 6);
        let (_, at, up) = only(&weapons);
        assert!((2.8..4.2).contains(&-at.z), "{at}");
        assert!(up.z.abs() > 0.1, "it turns, {up}");
        weapons.step(60.0, &mut arena);
        assert_eq!(weapons.shown().count(), 0);
    }
}
