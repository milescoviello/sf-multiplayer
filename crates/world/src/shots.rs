use glam::{Quat, Vec2, Vec3};
use rapier2d::parry::query::ShapeCastOptions;
use rapier2d::parry::shape::Ball;
use rapier2d::prelude::{Group, InteractionGroups, InteractionTestMode, Pose, QueryFilter, Ray, RigidBodyHandle};
use sf_maps::{CallAction, EffectId, Explosion, Impact, Part, Tree};

use crate::scene::NodeId;
use crate::world::World;

const FIRST_PLAYER_LAYER: u8 = 8;
const THICKNESS: f32 = 0.3;
const FARTHEST_FLIGHT_SECONDS: f32 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub from: [f32; 2],
    pub toward: [f32; 2],
    pub object: u16,
}

pub struct Flying {
    place: Vec2,
    toward: Vec2,
    speed: f32,
    friction: f32,
    hard_friction: bool,
    falling: f32,
    fall_acceleration: f32,
    bounces: i32,
    impact: Option<Impact>,
    fuse: Option<Fuse>,
    charge: Option<Explosion>,
    sticks: Option<EffectId>,
    spares_layer: Option<u8>,
    seconds_left: f32,
    stuck: bool,
}

#[derive(Clone, Copy)]
struct Fuse {
    seconds: f32,
    burning: bool,
    makes: EffectId,
}

struct Hit {
    place: Vec2,
    normal: Vec2,
    bounces_off: bool,
    body: Option<RigidBodyHandle>,
}

pub struct Sticker {
    effect: NodeId,
    body: RigidBodyHandle,
    place: Vec2,
    toward: Vec2,
    force: f32,
}

fn rotation_toward(toward: Vec2) -> Quat {
    Quat::from_rotation_arc(Vec3::Z, Vec3::new(0.0, toward.y, toward.x))
}

impl Flying {
    fn new(tree: &Tree, shooter: u8, place: Vec2, toward: Vec2) -> Option<Self> {
        let mut shot = Self {
            place,
            toward,
            speed: 0.0,
            friction: 0.0,
            hard_friction: false,
            falling: 0.0,
            fall_acceleration: 0.0,
            bounces: 0,
            impact: None,
            fuse: None,
            charge: None,
            sticks: None,
            spares_layer: Some(FIRST_PLAYER_LAYER + shooter),
            seconds_left: FARTHEST_FLIGHT_SECONDS,
            stuck: false,
        };
        let mut flies = false;
        for part in tree.nodes.iter().flat_map(|node| &node.parts) {
            match part {
                Part::Flight { speed, friction, hard_friction } => {
                    (shot.speed, shot.friction, shot.hard_friction) = (*speed, *friction, *hard_friction);
                    flies = true;
                }
                Part::Falls { acceleration, speed } => (shot.fall_acceleration, shot.falling) = (*acceleration, *speed),
                Part::Bounces { times } => shot.bounces = times + 1,
                Part::Impact(impact) => shot.impact = Some(impact.clone()),
                Part::RemoveAfter { seconds } => shot.seconds_left = shot.seconds_left.min(*seconds),
                Part::DelayedSpawn(spawn) => {
                    let (seconds, burning) = (spawn.seconds, !spawn.waits_for_start);
                    shot.fuse = spawn.makes.map(|makes| Fuse { seconds, burning, makes });
                }
                Part::Explosion(explosion) => shot.charge = Some(*explosion),
                Part::Sticks { makes } => shot.sticks = Some(*makes),
                _ => {}
            }
        }
        flies.then_some(shot)
    }

    fn travel(&mut self, seconds: f32) -> Vec2 {
        let start = self.place;
        self.falling += seconds * self.fall_acceleration;
        self.place += (self.toward * self.speed - Vec2::Y * self.falling) * seconds;
        self.speed -= self.friction * if self.hard_friction { self.speed * 0.01 } else { self.speed.powi(2) * 0.001 };
        start
    }

    fn bounce(&mut self, hit: &Hit) {
        self.bounces -= 1;
        self.toward = self.toward.reflect(hit.normal).normalize_or(self.toward);
        self.place = hit.place;
        self.spares_layer = None;
    }

    fn burnt_down(&mut self, seconds: f32) -> Option<EffectId> {
        let fuse = self.fuse.as_mut().filter(|fuse| fuse.burning)?;
        fuse.seconds -= seconds;
        (fuse.seconds < 0.0).then_some(fuse.makes)
    }
}

impl World {
    pub fn shoot(&mut self, shooter: u8, weapon: u8, shots: &[Shot]) {
        let pack = self.pack.clone();
        let fired = pack.weapons.iter().find(|candidate| candidate.id == weapon);
        let Some(tree) = fired.and_then(|weapon| weapon.server_shot.as_ref()) else { return };
        for shot in shots {
            let [y, z] = shot.from;
            let toward = Vec2::new(shot.toward[1], shot.toward[0]).normalize_or(Vec2::X);
            if let Some(flying) = Flying::new(tree, shooter, Vec2::new(z, y), toward) {
                self.shots.push(flying);
                continue;
            }
            let is_snake = tree.nodes.iter().flat_map(|node| &node.parts).any(|part| matches!(part, Part::Snake(_)));
            let object = is_snake.then_some(shot.object);
            if let Some(object) = object {
                self.object_ids.reserve(object);
            }
            self.place_spawned(tree, Vec3::new(0.0, y, z), rotation_toward(toward), object);
        }
    }

    pub(crate) fn fly_shots(&mut self, seconds: f32) {
        let mut shots = std::mem::take(&mut self.shots);
        shots.retain_mut(|shot| self.keeps_flying(shot, seconds));
        self.shots = shots;
        self.follow_stickers(seconds);
    }

    fn keeps_flying(&mut self, shot: &mut Flying, seconds: f32) -> bool {
        if let Some(effect) = shot.burnt_down(seconds) {
            self.make(effect, shot.place, rotation_toward(shot.toward));
            return false;
        }
        shot.seconds_left -= seconds;
        if shot.stuck || shot.seconds_left < 0.0 {
            return shot.seconds_left >= 0.0;
        }
        let start = shot.travel(seconds);
        let Some(hit) = self.first_hit(start, shot.place, shot.spares_layer) else { return true };
        if shot.bounces > 0 && hit.bounces_off {
            shot.bounce(&hit);
            return true;
        }
        self.strike(shot, &hit);
        true
    }

    pub(crate) fn make(&mut self, effect: EffectId, at: Vec2, rotation: Quat) -> Option<NodeId> {
        let pack = self.pack.clone();
        let tree = pack.effects.get(effect as usize)?;
        Some(self.place_spawned(tree, Vec3::new(0.0, at.y, at.x), rotation, None))
    }

    fn stick(&mut self, effect: EffectId, hit: &Hit, toward: Vec2) {
        let Some(made) = self.make(effect, hit.place, rotation_toward(toward)) else { return };
        let Some((handle, body)) = hit.body.and_then(|body| Some((body, self.scene.physics.bodies.get(body)?))) else {
            return;
        };
        let parts = self.pack.effects[effect as usize].nodes.iter().flat_map(|node| &node.parts);
        let force =
            parts.filter_map(|part| if let Part::PushesWhatItSticksTo { force } = part { Some(force) } else { None });
        self.stickers.push(Sticker {
            effect: made,
            body: handle,
            place: body.position().inverse_transform_point(hit.place),
            toward: body.rotation().inverse() * toward,
            force: force.sum(),
        });
    }

    fn follow_stickers(&mut self, seconds: f32) {
        let mut stickers = std::mem::take(&mut self.stickers);
        stickers.retain(|sticker| {
            let Some(body) = self.scene.physics.bodies.get_mut(sticker.body) else {
                self.scene.remove(sticker.effect);
                return false;
            };
            let toward = *body.rotation() * sticker.toward;
            if body.is_dynamic() && !body.is_rotation_locked() {
                body.apply_impulse(toward * sticker.force * seconds, true);
            }
            let place = body.position().transform_point(sticker.place);
            let local = &mut self.scene.nodes[sticker.effect].local;
            (local.position, local.rotation) = (Vec3::new(0.0, place.y, place.x), rotation_toward(toward));
            !self.scene.nodes[sticker.effect].gone
        });
        self.stickers = stickers;
    }

    pub(crate) fn fire_beam(&mut self, beam: NodeId, from: Vec2, to: Vec2, explosion: &Explosion) {
        const SPARES_THE_MUZZLE: f32 = 0.6;
        let muzzle = self.scene.pose(beam).0;
        for (start, end) in [(from, to), (to, from)] {
            let Some(direction) = (end - start).try_normalize() else { continue };
            let ray = Ray::new(start, direction);
            let pipeline = self.scene.physics.query_pipeline_with_filter(QueryFilter::default());
            let hits: Vec<_> = pipeline
                .intersect_ray(ray, start.distance(end), true)
                .map(|(_, _, hit)| start + direction * hit.time_of_impact)
                .collect();
            for hit in hits.into_iter().filter(|hit| hit.distance(muzzle) >= SPARES_THE_MUZZLE) {
                self.explode(hit, explosion, None);
            }
        }
    }

    fn strike(&mut self, shot: &mut Flying, hit: &Hit) {
        let Some(impact) = shot.impact.clone() else { return };
        if let Some(effect) = impact.makes {
            self.make(effect, hit.place, rotation_toward(shot.toward));
        }
        if let Some(effect) = shot.sticks {
            self.stick(effect, hit, shot.toward);
        }
        for call in &impact.calls {
            if let Some(explosion) = shot.charge.filter(|_| call.action == CallAction::Explode) {
                self.explode(hit.place, &explosion, None);
            }
            if let Some(fuse) = &mut shot.fuse {
                fuse.burning |= matches!(call.action, CallAction::StartCounting | CallAction::Spawn);
                if call.action == CallAction::Spawn {
                    fuse.seconds = 0.0;
                }
            }
        }
        if !impact.never_stops {
            (shot.stuck, shot.place) = (true, hit.place);
            shot.seconds_left = impact.removed_after.unwrap_or(shot.seconds_left).min(shot.seconds_left);
        }
    }

    /// The game looks along a thin ray first and only then with a 0.3 thick ball, so a shot grazing a ledge still goes
    /// where it was aimed.
    fn first_hit(&self, from: Vec2, to: Vec2, spares_layer: Option<u8>) -> Option<Hit> {
        let path = to - from;
        let length = path.length();
        let direction = path.try_normalize()?;
        let all_but = spares_layer.map_or(Group::ALL, |layer| Group::ALL - Group::from(1 << layer));
        let filter =
            QueryFilter::default().groups(InteractionGroups::new(Group::ALL, all_but, InteractionTestMode::And));
        let physics = &self.scene.physics;
        let thin = physics.cast_ray_and_get_normal(&Ray::new(from, direction), length, true, filter);
        let (collider, distance, normal) = if let Some((collider, hit)) = thin {
            (collider, hit.time_of_impact, hit.normal)
        } else {
            let options = ShapeCastOptions::with_max_time_of_impact(length);
            let start = Pose::from_translation(from);
            let (collider, hit) = physics.cast_shape(&start, direction, &Ball::new(THICKNESS), options, filter)?;
            (collider, hit.time_of_impact, hit.normal1)
        };
        let body = physics.colliders.get(collider).and_then(|collider| physics.bodies.get(collider.parent()?));
        let bounces_off = !self.scene.is_player(collider) || body.is_none_or(|body| !body.is_dynamic());
        let body = physics.colliders.get(collider).and_then(rapier2d::prelude::Collider::parent);
        let (place, normal) = (from + direction * distance, normal.normalize_or(-direction));
        Some(Hit { place, normal, bounces_off, body })
    }
}
