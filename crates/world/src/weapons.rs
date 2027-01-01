use sf_characters::{MAP, Toss};
use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::unity::look_along;
use sf_protocol::wire::{Reader, Writer};

use crate::objects::Thing;
use crate::world::World;

const HUNDREDTHS: f32 = 100.0;
const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };

pub(crate) struct OnGround {
    pub thing: Option<Thing>,
    object: u16,
    stays: bool,
    on_map: Option<[f32; 2]>,
}

impl OnGround {
    pub fn of(thing: Option<Thing>, object: u16) -> Self {
        Self { thing, object, stays: false, on_map: None }
    }
}

struct Lying<'a> {
    number: u16,
    object: u16,
    weapon: usize,
    name: &'a str,
    at: Vec3,
}

fn direction(reader: &mut Reader) -> Option<Vec3> {
    let toward = vec3(0.0, f32::from(reader.i8()?) / HUNDREDTHS, f32::from(reader.i8()?) / HUNDREDTHS);
    Some(if toward == Vec3::ZERO { FORWARD } else { toward })
}

fn spawned((id, y, z): (u8, i8, i8), (weapon, object): (u16, u16), as_present: bool) -> Vec<u8> {
    let mut out = Writer::with_capacity(8);
    out.u8(id).i8(y).i8(z).u16(weapon).u16(object).u8(u8::from(as_present));
    out.finish()
}

impl World {
    pub(crate) fn register_a_map_weapon(&mut self, node: usize, stays: bool, at: Vec3) {
        let (weapon, object) = (self.weapon_ids.next(), self.object_ids.next_from_the_end());
        let thing = Thing::Node { level: MAP, node };
        self.follow(object, thing);
        self.weapons.insert(weapon, OnGround { thing: Some(thing), object, stays, on_map: Some([at.y, at.z]) });
    }

    pub fn ground_weapons(&self) -> Option<Vec<u8>> {
        let left = self.weapons.iter().filter_map(|(weapon, own)| Some((*weapon, own.object, own.on_map?)));
        let left: Vec<_> = left.collect();
        if left.is_empty() {
            return None;
        }
        let mut out = Writer::with_capacity(2 + left.len() * 12);
        out.u16(left.len() as u16);
        for (weapon, object, [y, z]) in left {
            out.f32(y).f32(z).u16(weapon).u16(object);
        }
        Some(out.finish())
    }

    fn lying(&self) -> impl Iterator<Item = Lying<'_>> {
        self.weapons.iter().filter_map(|(number, own)| {
            let Some(Thing::Loose(body)) = own.thing else { return None };
            let weapon = self.brawl.loose.get(&body)?.weapon;
            let name = &self.brawl.anatomy.armory[weapon].drop.as_ref()?.nodes.first()?.name;
            let at = self.stage.scene.bodies[body].pose().position;
            Some(Lying { number: *number, object: own.object, weapon, name, at })
        })
    }

    pub fn spawned_weapons(&self) -> Vec<u8> {
        let tiers = &self.files.pack.weapon_tiers;
        let known = self.lying().filter_map(|gun| Some((gun.number, gun.object, tiers.number_of(gun.name)?)));
        let known: Vec<_> = known.collect();
        let mut out = Writer::with_capacity(2 + known.len() * 5);
        out.u16(known.len() as u16);
        for (number, object, id) in known {
            out.u16(number).u16(object).u8(id);
        }
        out.finish()
    }

    /// `GameManager` lists no laser, god pistol or flying snake, so its newcomers never see one that lies there.
    pub fn spawned_weapons_without_an_id(&self) -> Vec<Vec<u8>> {
        let tiers = &self.files.pack.weapon_tiers;
        let unknown = self.lying().filter(|gun| tiers.number_of(gun.name).is_none());
        unknown
            .map(|gun| spawned((gun.weapon as u8, gun.at.y as i8, gun.at.z as i8), (gun.number, gun.object), false))
            .collect()
    }

    pub(crate) fn is_a_weapon(&self, thing: Thing) -> bool {
        self.weapons.values().any(|own| own.thing == Some(thing))
    }

    pub(crate) fn is_in_the_air(&self, thing: Thing) -> bool {
        matches!(thing, Thing::Loose(body) if self.brawl.loose.get(&body).is_some_and(|loose| loose.pick_up.is_flying()))
    }

    /// Weapons also drop before the first map comes in, where nothing simulates them.
    fn lay(&mut self, weapon: u8, at: Vec3, rotation: Quat, toss: Toss) -> (u16, u16) {
        let (number, object) = self.register_a_weapon();
        if self.map.is_some()
            && let Some(body) = self.brawl.lay(&mut self.stage, usize::from(weapon), at, rotation, toss)
        {
            let thing = Thing::Loose(body);
            self.follow(object, thing);
            self.weapons.insert(number, OnGround::of(Some(thing), object));
        }
        (number, object)
    }

    fn register_a_weapon(&mut self) -> (u16, u16) {
        let (weapon, object) = (self.weapon_ids.next(), self.object_ids.next());
        self.weapons.insert(weapon, OnGround::of(None, object));
        (weapon, object)
    }

    pub fn spawn_weapon(&mut self, id: u8, [y, z]: [f32; 2], as_present: bool) -> Vec<u8> {
        let (y, z) = (y as i8, z as i8);
        let (weapon, object) = self.lay(id, vec3(0.0, y.into(), z.into()), Quat::IDENTITY, Toss::Falls);
        if as_present && let Some(OnGround { thing: Some(Thing::Loose(body)), .. }) = self.weapons.get(&weapon) {
            self.stage.stop_constant_forces(*body);
        }
        spawned((id, y, z), (weapon, object), as_present)
    }

    pub fn take_weapon(&mut self, weapon: u16) -> bool {
        let Some(own) = self.weapons.get(&weapon) else { return false };
        if own.stays {
            return true;
        }
        let thing = own.thing;
        self.weapons.remove(&weapon);
        match thing {
            Some(Thing::Loose(body)) if !self.brawl.loose.contains_key(&body) => return false,
            Some(Thing::Loose(body)) => self.brawl.take_away(&mut self.stage, body),
            Some(Thing::Node { level, node }) => {
                if let Some(level) = self.brawl.levels.get_mut(&level) {
                    level.destroy(node);
                }
            }
            Some(Thing::Device(_)) | None => {}
        }
        true
    }

    pub fn drop_weapon(&mut self, request: &[u8]) -> Vec<u8> {
        const LEAPS: f32 = 25.0;
        let mut reader = Reader::new(request);
        let ids = self.held_weapon(&mut reader).and_then(|(weapon, at)| {
            let turn = look_along(direction(&mut reader)?);
            Some(self.lay(weapon, at, turn, Toss::Drops { layer: None, leaps: LEAPS, spins: true }))
        });
        self.with_ids(request, ids)
    }

    pub fn throw_weapon(&mut self, slot: u8, request: &[u8]) -> Vec<u8> {
        let mut reader = Reader::new(request);
        let is_empty = reader.u8() != Some(0);
        let by = self.seats.get(&slot).map(|seat| seat.fighter);
        let thrown = self.held_weapon(&mut reader).zip(by).filter(|_| !is_empty);
        let ids = thrown.and_then(|((weapon, at), by)| {
            let (turn, aim) = (look_along(direction(&mut reader)?), direction(&mut reader)?);
            let spins = self.brawl.spins_when_thrown(usize::from(weapon));
            Some(self.lay(weapon, at, turn, Toss::thrown_by(by, aim, spins)))
        });
        self.with_ids(request, ids)
    }

    fn held_weapon(&self, reader: &mut Reader) -> Option<(u8, Vec3)> {
        let weapon = reader.u8()?.checked_sub(1)?;
        let at = vec3(0.0, f32::from(reader.i16()?) / HUNDREDTHS, f32::from(reader.i16()?) / HUNDREDTHS);
        self.brawl.anatomy.armory.get(usize::from(weapon))?;
        Some((weapon, at))
    }

    fn with_ids(&mut self, request: &[u8], ids: Option<(u16, u16)>) -> Vec<u8> {
        let (weapon, object) = ids.unwrap_or_else(|| self.register_a_weapon());
        let mut out = Writer::with_capacity(request.len() + 4);
        out.bytes(request).u16(weapon).u16(object);
        out.finish()
    }
}
