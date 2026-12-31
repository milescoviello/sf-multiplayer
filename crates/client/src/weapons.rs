use glam::{Quat, Vec2, Vec3};
use sf_characters::{PickedUp, Source, Toss};
use sf_game::{ByteVector2, ShortVector2};
use sf_physics::BodyId;
use sf_physics::math::vec3;
use sf_protocol::wire::{Reader, Writer};

use crate::arena::Arena;
use crate::net::MovedObject;
use crate::place::{facing, turned};

const HUNDREDTHS: f32 = 100.0;
const DROP_LEAP: f32 = 25.0;
const UPDATES_WAIT_AFTER_A_DROP: f32 = 0.3;
const LONGEST_GLIDE: f32 = 0.4;
const SAME_PLACE: f32 = 0.1;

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
    Wings(u8),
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
    let at = ShortVector2::new(at.to_array());
    body.i16(at.x).i16(at.y);
    put_direction(body, toward);
}

fn put_direction(body: &mut Writer, toward: Vec2) {
    let toward = ByteVector2::new(toward.to_array());
    body.i8(toward.x).i8(toward.y);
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

struct Numbered {
    ids: Ids,
    body: BodyId,
    glide: Option<Glide>,
    deaf_for: f32,
    since_update: f32,
}

impl Numbered {
    fn new(ids: Ids, body: BodyId, deaf_for: f32) -> Self {
        Self { ids, body, glide: None, deaf_for, since_update: 0.0 }
    }
}

#[derive(Default)]
pub struct Weapons {
    numbered: Vec<Numbered>,
}

impl Weapons {
    pub fn forget_all(&mut self) {
        self.numbered.clear();
    }

    pub fn add(&mut self, new: &NewWeapon, by: Option<usize>, arena: &mut Arena) {
        let made = match new.appears {
            Appears::Falling { as_present } => arena.let_a_weapon_fall(new.weapon, new.at, as_present),
            Appears::Dropped { toward } => {
                arena.lay(new.weapon, new.at, facing(toward), Toss::Drops { by: None, leaps: DROP_LEAP, spins: true })
            }
            Appears::Thrown { toward, aim } => {
                let spins = arena.game.brawl.spins_when_thrown(usize::from(new.weapon));
                let flies = by.map(|by| Toss::Flies { by, aim: vec3(0.0, aim.x, aim.y), spins });
                arena.lay(new.weapon, new.at, facing(toward), flies.unwrap_or(Toss::Falls))
            }
            Appears::PutAway { degrees } => arena.lay_empty(new.weapon, new.at, degrees),
        };
        let Some((ids, body)) = new.ids.zip(made) else { return };
        let reuses = |old: Ids| old.object == ids.object || old.weapon == ids.weapon;
        for old in self.numbered.extract_if(.., |own| reuses(own.ids)) {
            arena.take_away(old.body);
        }
        let deaf_for = if matches!(new.appears, Appears::Falling { .. }) { 0.0 } else { UPDATES_WAIT_AFTER_A_DROP };
        self.numbered.push(Numbered::new(ids, body, deaf_for));
    }

    pub fn number(&mut self, told: &[MapWeapon], arena: &mut Arena) {
        let new = arena.weapons_on_the_map().into_iter().filter(|(body, _)| self.number_of(*body).is_none());
        for (body, at) in new.collect::<Vec<_>>() {
            match told.iter().find(|weapon| weapon.at.distance(at) < SAME_PLACE) {
                Some(weapon) => self.numbered.push(Numbered::new(weapon.ids, body, UPDATES_WAIT_AFTER_A_DROP)),
                None => arena.take_away(body),
            }
        }
    }

    pub fn take(&mut self, weapon: u16, arena: &mut Arena) -> Option<PickedUp> {
        let taken = self.numbered.iter().find(|own| own.ids.weapon == weapon)?.body;
        arena.weapon_was_picked_up(taken)
    }

    pub fn number_of(&self, body: BodyId) -> Option<u16> {
        self.numbered.iter().find(|own| own.body == body).map(|own| own.ids.weapon)
    }

    pub fn follow(&mut self, update: &MovedObject, arena: &Arena) -> bool {
        let Some(own) = self.numbered.iter_mut().find(|own| own.ids.object == update.index) else { return false };
        let since = std::mem::take(&mut own.since_update).min(LONGEST_GLIDE);
        let Some(place) = arena.place_of(own.body).filter(|_| own.deaf_for <= 0.0) else { return true };
        let (_, rotation, at) = place.to_scale_rotation_translation();
        let up = rotation * Vec3::Y;
        let now = up.z.atan2(up.y);
        let wanted = update.up[1].atan2(update.up[0]);
        let turn = (wanted - now + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let (from, to) = ((Vec2::new(at.y, at.z), now), (Vec2::from(update.position), now + turn));
        own.glide = Some(Glide { from, to, seconds: since, gone: 0.0 });
        true
    }

    pub fn step(&mut self, seconds: f32, arena: &mut Arena) {
        self.numbered.retain(|own| arena.place_of(own.body).is_some());
        for own in &mut self.numbered {
            own.deaf_for -= seconds;
            own.since_update += seconds;
            if let Some(glide) = &mut own.glide {
                glide.gone += seconds;
                let (at, angle) = glide.now();
                arena.carry(own.body, at, Quat::from_mat3a(&turned([angle.cos(), angle.sin()])));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use glam::{Vec2, Vec3};
    use sf_characters::PickedUp;
    use sf_game::invented::{WEAPON_ON_THE_MAP, files};
    use sf_game::{Happening, MapWrapper};

    use super::{Appears, Ids, MapWeapon, NewWeapon, Weapons, Writer, drop_request, throw_request};
    use crate::arena::Arena;
    use crate::net::MovedObject;

    const IDS: Ids = Ids { weapon: 7, object: 900 };
    const FRAME: f32 = 1.0 / 60.0;

    fn arena() -> Arena {
        Arena::new(Arc::new(files())).expect("a start scene")
    }

    fn pass(weapons: &mut Weapons, arena: &mut Arena, frames: u32) {
        for _ in 0..frames {
            arena.step(FRAME, None);
            weapons.step(FRAME, arena);
        }
    }

    fn only(arena: &Arena) -> (Vec3, Vec3) {
        let shown: Vec<_> = arena.fight().lying().collect();
        let [(_, _, place)] = shown[..] else { panic!("{} weapons", shown.len()) };
        (place.translation.into(), place.transform_vector3(Vec3::Y))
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
        let (mut weapons, mut arena) = (Weapons::default(), arena());
        let appears = Appears::Dropped { toward: Vec2::Y };
        weapons.add(&NewWeapon { ids: Some(IDS), weapon: 0, at: Vec2::Y * 2.0, appears }, None, &mut arena);
        let update = MovedObject { index: IDS.object, position: [6.0, 2.0], up: [0.0, 1.0] };
        pass(&mut weapons, &mut arena, 6);
        assert!(weapons.follow(&update, &arena), "the update is for this weapon");
        assert!(only(&arena).0.y > 1.0, "it leaps");
        pass(&mut weapons, &mut arena, 15);
        assert!(weapons.follow(&update, &arena));
        pass(&mut weapons, &mut arena, 60);
        let (at, up) = only(&arena);
        assert!(at.abs_diff_eq(Vec3::new(0.0, 6.0, 2.0), 1e-4) && up.abs_diff_eq(Vec3::Z, 1e-4), "{at} {up}");
        assert_eq!(weapons.take(IDS.weapon, &mut arena), Some(PickedUp { weapon: 0, ability: None }));
        assert_eq!(arena.fight().lying().count(), 0);
        pass(&mut weapons, &mut arena, 1);
        assert!(!weapons.follow(&update, &arena), "a crate can have the number now");
    }

    #[test]
    fn weapons_of_the_map_lie_there_until_the_server_says_otherwise() {
        let (mut weapons, mut arena) = (Weapons::default(), arena());
        arena.game.on_map_changed(MapWrapper::of_scene(2), None);
        while !arena.game.happened.contains(&Happening::ReadyUp) {
            pass(&mut weapons, &mut arena, 1);
        }
        let [_, up, along] = WEAPON_ON_THE_MAP;
        let [(body, at)] = arena.weapons_on_the_map()[..] else { panic!("one weapon lies there") };
        assert_eq!(at, Vec2::new(up, along));
        weapons.number(&[MapWeapon { ids: IDS, at }], &mut arena);
        weapons.number(&[MapWeapon { ids: IDS, at }], &mut arena);
        assert_eq!(
            (weapons.number_of(body), weapons.numbered.len()),
            (Some(IDS.weapon), 1),
            "the server tells it again"
        );
        assert_eq!(weapons.take(IDS.weapon, &mut arena), Some(PickedUp { weapon: 0, ability: None }));
        pass(&mut weapons, &mut arena, 2);
        assert_eq!((weapons.number_of(body), arena.weapons_on_the_map().len()), (None, 0));
    }

    #[test]
    fn a_thrown_weapon_flies_as_fast_as_in_the_game() {
        let (mut weapons, mut arena) = (Weapons::default(), arena());
        arena.game.spawn_player(3, true, false);
        let appears = Appears::Thrown { toward: Vec2::NEG_Y, aim: Vec2::NEG_Y };
        let new = NewWeapon { ids: Some(IDS), weapon: 0, at: Vec2::new(200.0, 0.0), appears };
        weapons.add(&new, arena.fighter_of(3), &mut arena);
        pass(&mut weapons, &mut arena, 6);
        let (at, up) = only(&arena);
        assert!((2.8..4.2).contains(&-at.z), "{at}");
        assert!(up.z.abs() > 0.1, "it turns, {up}");
    }
}
