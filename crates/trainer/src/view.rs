use std::collections::BTreeMap;

use sf_characters::{Brawl, Limb};
use sf_game::{Game, MAX_PLAYERS};
use sf_maps::Shape::Box;
use sf_maps::{Collider, Part};
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::script::direction;
use sf_physics::unity::{self, Local, Outline};
use sf_physics::{BodyId, Cast, Form, Scene};
use sf_stage::Level;

use crate::outcome::{fighter_in, seat_of};

pub const RAYS_AROUND: usize = 16;
const PLACES_TO_LOOK_DOWN: [f32; 6] = [-6.0, -3.0, -1.5, 1.5, 3.0, 6.0];
pub const RAYS: usize = RAYS_AROUND + PLACES_TO_LOOK_DOWN.len();
pub const LONGEST_RAY: f32 = 50.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ray {
    pub distance: f32,
    pub is_deadly: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thing {
    pub at: Vec3,
    pub velocity: Vec3,
    pub reach: f32,
    pub is_moved_by_others: bool,
    pub is_from_a_weapon: bool,
    pub is_snake: bool,
    pub by: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct Solid {
    pub form: Form,
    pub place: Transform,
    pub velocity: Vec3,
    pub is_on: bool,
    pub was_at: Option<(Transform, f32)>,
}

#[derive(Clone, Debug)]
pub struct View {
    pub has_a_line_of_fire: Vec<[bool; MAX_PLAYERS]>,
    pub only_ice_is_between: Vec<[bool; MAX_PLAYERS]>,
    pub barrel_reaches: Vec<f32>,
    pub rays: Vec<[Ray; RAYS]>,
    pub is_clear: Vec<[bool; MAX_PLAYERS]>,
    pub things: Vec<Thing>,
    pub dangers: Vec<Solid>,
    pub thrown: Vec<Solid>,
}

enum Asks {
    Ray { seat: usize, ray: usize },
    WayTo { seat: usize, other: usize },
}

pub fn hip(game: &Game, seat: usize) -> (Vec3, Vec3) {
    let body = &game.stage.scene.bodies[fighter_in(game, seat).bodies[Limb::Hip as usize]];
    (body.center_to_world.position, body.velocity)
}

pub fn can_move(game: &Game, seat: usize) -> bool {
    let fighter = fighter_in(game, seat);
    !fighter.info.is_dead && !game.stage.scene.bodies[fighter.bodies[Limb::Hip as usize]].is_kinematic
}

struct Lying {
    body: BodyId,
    weapon: usize,
    locked_for: f32,
}

fn weapons_that_lie(scene: &Scene, brawl: &Brawl) -> Vec<Lying> {
    let loose = brawl.loose.iter().map(|(body, loose)| Lying { body: *body, weapon: loose.weapon, locked_for: 0.0 });
    let on_the_map = brawl.levels.values().flat_map(|level| {
        level.tree.nodes.iter().enumerate().filter_map(|(node, own)| {
            let (weapon, locked_for) = own.parts.iter().find_map(|part| match part {
                Part::WeaponPickup { id, cant_be_pickled_up_for, .. } => {
                    usize::try_from(*id).ok().map(|weapon| (weapon, *cant_be_pickled_up_for))
                }
                _ => None,
            })?;
            let body = level.added.bodies.get(node).copied().flatten()?;
            (level.is_active(node) && scene.is_here(body)).then_some(Lying { body, weapon, locked_for })
        })
    });
    loose.chain(on_the_map).collect()
}

// Some weapons that lie on the maps with ghosts are locked for the first 6 to 9 seconds of a round.
pub fn weapons_to_take(game: &Game) -> Vec<(BodyId, usize)> {
    const TIME_TO_GET_THERE: f32 = 1.5;
    let soon = game.manager.match_time + TIME_TO_GET_THERE;
    let all = weapons_that_lie(&game.stage.scene, &game.brawl).into_iter();
    all.filter(|lying| lying.locked_for <= soon).map(|lying| (lying.body, lying.weapon)).collect()
}

fn belongs_to_players(scene: &Scene, brawl: &Brawl) -> Vec<bool> {
    let mut found = vec![false; scene.bodies.len()];
    for (body, found) in found.iter_mut().enumerate() {
        *found = brawl.fighters.iter().any(|fighter| fighter.holds_body(body));
    }
    for lying in weapons_that_lie(scene, brawl) {
        found[lying.body] = true;
    }
    for body in brawl.fighters.iter().flat_map(|fighter| &fighter.bodies) {
        found[*body] = true;
    }
    found
}

fn pieces_that_break(game: &Game) -> Vec<bool> {
    let mut found = vec![false; game.stage.scene.bodies.len()];
    for level in game.brawl.levels.values() {
        for (own, body) in level.tree.nodes.iter().zip(&level.added.bodies) {
            if let Some(body) = body.filter(|_| own.parts.iter().any(|part| matches!(part, Part::Destructible(_)))) {
                found[body] = true;
            }
        }
    }
    found
}

pub fn tip_of_the_gun(game: &Game, seat: usize) -> Option<Vec3> {
    let held = fighter_in(game, seat).held.as_ref()?;
    let armament = game.brawl.anatomy.armory.get(held.weapon).filter(|armament| armament.settings.is_gun)?;
    let gun = game.stage.scene.place_of_the_object(held.body());
    let below =
        |above: Transform, own: &Local| above.child(&Transform { position: own.position, rotation: own.rotation });
    let tip = armament.muzzle.iter().rev().fold(gun, below).position;
    Some(vec3(0.0, tip.y, tip.z))
}

pub fn barrel_of_the_gun(game: &Game, seat: usize) -> Option<Vec3> {
    const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };
    let held = fighter_in(game, seat).held.as_ref()?;
    let barrel = game.stage.scene.bodies[held.body()].pose().rotation.rotate(FORWARD);
    Some(direction(vec3(0.0, barrel.y, barrel.z)))
}

fn reach_of(form: &Form) -> f32 {
    match form {
        Form::Sphere { radius } => *radius,
        Form::Capsule(capsule) => capsule.radius + capsule.half_height,
        Form::Box { half } => half.y.hypot(half.z),
        Form::Hull(solid) => solid.inner_half.magnitude(),
    }
}

impl Solid {
    pub fn center(&self) -> Vec3 {
        self.place.position
    }

    pub fn reach(&self) -> f32 {
        reach_of(&self.form)
    }

    // A laser that sweeps is no body with a speed: what it does shows only in where it was before.
    pub fn velocity_at(&self, point: Vec3) -> Vec3 {
        let Some((before, seconds)) = &self.was_at else { return self.velocity };
        (point - before.point(self.place.inverse().point(point))) * (1.0 / seconds)
    }

    pub fn moves(&self) -> bool {
        const STANDS_BELOW: f32 = 2.0;
        self.was_at.is_some() || self.velocity.magnitude() > STANDS_BELOW
    }

    pub fn nearest_to(&self, from: Vec3) -> Vec3 {
        let local = self.place.inverse().point(from);
        let within = |half: Vec3| {
            let part = |value: f32, half: f32| value.clamp(-half.abs(), half.abs());
            vec3(part(local.x, half.x), part(local.y, half.y), part(local.z, half.z))
        };
        let around = |center: Vec3, radius: f32| {
            let away = local - center;
            center + away * (radius / away.magnitude().max(radius).max(f32::MIN_POSITIVE))
        };
        self.place.point(match &self.form {
            Form::Sphere { radius } => around(Vec3::ZERO, *radius),
            Form::Capsule(capsule) => around(within(vec3(capsule.half_height, 0.0, 0.0)), capsule.radius),
            Form::Box { half } => within(*half),
            Form::Hull(solid) => within(solid.inner_half),
        })
    }
}

impl View {
    pub fn of(game: &mut Game) -> Self {
        let players = game.controller_handler.players.len();
        let hips: Vec<Vec3> = (0..players).map(|seat| hip(game, seat).0).collect();
        let is_a_player = belongs_to_players(&game.stage.scene, &game.brawl);
        let (things, dangers) = (things(game, &is_a_player), dangers(game));
        let mut own = Self {
            rays: vec![[Ray { distance: LONGEST_RAY, is_deadly: false }; RAYS]; players],
            is_clear: vec![[true; MAX_PLAYERS]; players],
            things,
            dangers,
            thrown: thrown(game),
            has_a_line_of_fire: vec![[false; MAX_PLAYERS]; players],
            only_ice_is_between: vec![[false; MAX_PLAYERS]; players],
            barrel_reaches: vec![0.0; players],
        };
        own.cast(game, &hips, &is_a_player);
        own.aim_along_the_barrels(game, &hips, &is_a_player);
        own
    }

    fn cast(&mut self, game: &mut Game, hips: &[Vec3], is_a_player: &[bool]) {
        const ABOVE: f32 = 1.0;
        let (mut casts, mut asked) = (Vec::new(), Vec::new());
        for (seat, from) in hips.iter().enumerate() {
            for ray in 0..RAYS {
                let (from, along) = if ray < RAYS_AROUND {
                    let angle = ray as f32 * std::f32::consts::TAU / RAYS_AROUND as f32;
                    (*from, vec3(0.0, angle.cos(), angle.sin()))
                } else {
                    (*from + vec3(0.0, ABOVE, PLACES_TO_LOOK_DOWN[ray - RAYS_AROUND]), vec3(0.0, -1.0, 0.0))
                };
                casts.push(Cast { from, along, reach: LONGEST_RAY, radius: 0.0 });
                asked.push(Asks::Ray { seat, ray });
            }
            for (other, to) in hips.iter().enumerate().skip(seat + 1) {
                let way = *to - *from;
                let reach = way.magnitude();
                if reach > f32::EPSILON {
                    casts.push(Cast { from: *from, along: way * (1.0 / reach), reach, radius: 0.0 });
                    asked.push(Asks::WayTo { seat, other });
                }
            }
        }
        let Game { stage, brawl, .. } = game;
        let is_ground = |shape: &sf_physics::Shape| shape.body.is_none_or(|body| !is_a_player[body]);
        stage.scene.nearest_many(&casts, is_ground, |index, hit| match asked[index] {
            Asks::Ray { seat, ray } => {
                if let Some((shape, hit)) = hit {
                    let is_deadly = brawl.hazards.contains_key(&shape);
                    self.rays[seat][ray] = Ray { distance: hit.distance, is_deadly };
                }
            }
            Asks::WayTo { seat, other } => {
                self.is_clear[seat][other] = hit.is_none();
                self.is_clear[other][seat] = hit.is_none();
            }
        });
    }

    // A bullet begins at the tip of the barrel and never hits a wall from inside, so a tip that is in a wall shoots through it.
    fn aim_along_the_barrels(&mut self, game: &mut Game, hips: &[Vec3], is_a_player: &[bool]) {
        let (mut casts, mut asked) = (Vec::new(), Vec::new());
        for seat in 0..hips.len() {
            let Some((from, barrel)) = tip_of_the_gun(game, seat).zip(barrel_of_the_gun(game, seat)) else { continue };
            casts.push(Cast { from, along: barrel, reach: LONGEST_RAY, radius: 0.0 });
            asked.push((seat, None));
            for (other, to) in hips.iter().enumerate().filter(|(other, _)| *other != seat) {
                let way = *to - from;
                let reach = way.magnitude();
                if reach > f32::EPSILON {
                    casts.push(Cast { from, along: way * (1.0 / reach), reach, radius: 0.0 });
                    asked.push((seat, Some(other)));
                }
            }
        }
        if casts.is_empty() {
            return;
        }
        game.stage.scene.nearest_many(
            &casts,
            |shape| shape.body.is_none_or(|body| !is_a_player[body]),
            |index, hit| match asked[index] {
                (seat, Some(other)) => self.has_a_line_of_fire[seat][other] = hit.is_none(),
                (seat, None) => self.barrel_reaches[seat] = hit.map_or(LONGEST_RAY, |(_, hit)| hit.distance),
            },
        );
        let breaks = pieces_that_break(game);
        game.stage.scene.nearest_many(
            &casts,
            |shape| shape.body.is_none_or(|body| !is_a_player[body] && !breaks[body]),
            |index, hit| {
                if let (seat, Some(other)) = asked[index] {
                    self.only_ice_is_between[seat][other] = hit.is_none() && !self.has_a_line_of_fire[seat][other];
                }
            },
        );
    }

    pub fn solids(game: &Game) -> Vec<Solid> {
        let scene = &game.stage.scene;
        let is_a_player = belongs_to_players(scene, &game.brawl);
        let stands = scene.shapes.iter().filter(|shape| !shape.is_trigger);
        let solids = stands.filter_map(|shape| match shape.body {
            Some(body) if is_a_player[body] || !scene.is_here(body) => None,
            Some(body) => {
                let moved = &scene.bodies[body];
                Some(Solid {
                    was_at: None,
                    form: shape.form.clone(),
                    place: moved.pose().child(&shape.place),
                    velocity: moved.velocity,
                    is_on: true,
                })
            }
            None => Some(Solid {
                form: shape.form.clone(),
                place: shape.place,
                velocity: Vec3::ZERO,
                is_on: true,
                was_at: None,
            }),
        });
        solids.collect()
    }

    pub fn follow(&mut self, before: &Self, seconds: f32) {
        const A_MOMENT_AGO: std::ops::Range<f32> = 0.005..0.2;
        if !A_MOMENT_AGO.contains(&seconds) || before.dangers.len() != self.dangers.len() {
            return;
        }
        for (now, before) in self.dangers.iter_mut().zip(&before.dangers) {
            if now.velocity == Vec3::ZERO && now.place != before.place {
                now.was_at = Some((before.place, seconds));
            }
            // A laser that goes off is back after a second. Crossing it in between, a trained bot won 62 % of 615 fights on that
            // map and died there by itself in 34 %; keeping away from it all the time 97 % and 2 %.
            now.is_on |= before.is_on;
        }
    }

    pub fn dangers_near(&self, from: Vec3) -> Vec<(Vec3, &Solid)> {
        let mut near: Vec<(Vec3, &Solid)> =
            self.dangers.iter().map(|danger| (danger.nearest_to(from) - from, danger)).collect();
        near.sort_by(|(one, _), (other, _)| one.magnitude_squared().total_cmp(&other.magnitude_squared()));
        near
    }
}

fn things(game: &Game, is_a_player: &[bool]) -> Vec<Thing> {
    let scene = &game.stage.scene;
    let mut from_weapons: BTreeMap<BodyId, (bool, Option<usize>)> = BTreeMap::new();
    for device in game.brawl.devices.values() {
        let is_snake = device.snake.as_ref().is_some_and(|snake| !snake.is_dead);
        let by = device.by.and_then(|fighter| seat_of(game, fighter));
        from_weapons.extend(device.bodies().iter().flatten().map(|body| (*body, (is_snake, by))));
    }
    let mut place_of = vec![None; scene.bodies.len()];
    let mut things: Vec<Thing> = Vec::new();
    for shape in scene.shapes.iter().filter(|shape| !shape.is_trigger) {
        let Some(body) = shape.body.filter(|body| !is_a_player[*body] && scene.is_here(*body)) else { continue };
        let reach = reach_of(&shape.form);
        if let Some(place) = place_of[body] {
            let known: &mut Thing = &mut things[place];
            known.reach = known.reach.max(reach);
            continue;
        }
        place_of[body] = Some(things.len());
        let (moved, from_a_weapon) = (&scene.bodies[body], from_weapons.get(&body));
        things.push(Thing {
            at: moved.center_to_world.position,
            velocity: moved.velocity,
            reach,
            is_moved_by_others: !moved.is_kinematic,
            is_from_a_weapon: from_a_weapon.is_some(),
            is_snake: from_a_weapon.is_some_and(|(is_snake, _)| *is_snake),
            by: from_a_weapon.and_then(|(_, by)| *by),
        });
    }
    things
}

fn thrown(game: &Game) -> Vec<Solid> {
    const HALF_A_WEAPON: f32 = 0.5;
    let flying = game.brawl.loose.iter().filter(|(_, loose)| loose.pick_up.is_flying()).map(|(body, _)| {
        let body = &game.stage.scene.bodies[*body];
        let place = Transform { position: body.center_to_world.position, rotation: Quat::IDENTITY };
        let form = Form::Sphere { radius: HALF_A_WEAPON };
        Solid { form, place, velocity: body.velocity, is_on: true, was_at: None }
    });
    flying.collect()
}

fn dangers(game: &Game) -> Vec<Solid> {
    let scene = &game.stage.scene;
    let of_the_map = game.brawl.hazards.keys().filter_map(|shape| {
        let shape = scene.shapes.get(*shape)?;
        let (place, velocity) = match shape.body {
            Some(body) if !scene.is_here(body) => return None,
            Some(body) => (scene.bodies[body].pose().child(&shape.place), scene.bodies[body].velocity),
            None => (shape.place, Vec3::ZERO),
        };
        Some(Solid { form: shape.form.clone(), place, velocity, is_on: true, was_at: None })
    });
    let burnt = game.brawl.scorches.iter().map(|scorch| Solid {
        form: Form::Sphere { radius: 0.0 },
        place: Transform { position: scorch.at, rotation: Quat::IDENTITY },
        velocity: Vec3::ZERO,
        is_on: true,
        was_at: None,
    });
    let zones = game.brawl.levels.values().filter(|level| level.has_triggers()).flat_map(zones_that_hurt);
    of_the_map.chain(burnt).chain(zones).collect()
}

fn zones_that_hurt(level: &Level) -> impl Iterator<Item = Solid> {
    level.tree.nodes.iter().enumerate().filter_map(|(node, own)| {
        let hurts = |part: &Part| matches!(part, Part::BurnsInside { .. } | Part::TriggerDamageOnce { .. });
        if !own.parts.iter().any(hurts) {
            return None;
        }
        let (center, size) = own.parts.iter().find_map(|part| match part {
            Part::Collider(Collider { trigger: true, enabled: true, shape: Box { center, size }, .. }) => {
                Some((Vec3::from_array(*center), Vec3::from_array(*size)))
            }
            _ => None,
        })?;
        let (object, outline) = (level.object_of(node), Outline::Box { size });
        let place = unity::place_in_world(&object, center, outline);
        Some(Solid {
            form: unity::form(&object, outline),
            place,
            velocity: Vec3::ZERO,
            is_on: level.is_active(node),
            was_at: None,
        })
    })
}
