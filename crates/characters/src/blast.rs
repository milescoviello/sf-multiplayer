use sf_maps::Explosion;
use sf_physics::math::{Mat33, Quat, Transform, Vec3, vec3};
use sf_physics::{BodyId, Form, Scene, Shape};

use crate::fighter::{Brawl, Event, Means, Piece};

const CAMERA: Vec3 = Vec3 { x: 6.0, y: 0.0, z: 0.0 };
const UP: Vec3 = Vec3 { x: 0.0, y: 1.0, z: 0.0 };

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blast {
    pub at: Vec3,
    pub radius: f32,
    pub damage: f32,
    pub shake: f32,
}

fn world_place(scene: &Scene, shape: &Shape) -> Transform {
    shape.body.map_or(shape.place, |body| scene.bodies[body].pose().child(&shape.place))
}

fn into(q: Quat, v: Vec3) -> Vec3 {
    q.rotate_inverse(v)
}

fn distance(scene: &Scene, shape: &Shape, from: Vec3) -> f32 {
    let place = world_place(scene, shape);
    let local = into(place.rotation, from - place.position);
    let clamped =
        |v: Vec3, half: Vec3| vec3(v.x.clamp(-half.x, half.x), v.y.clamp(-half.y, half.y), v.z.clamp(-half.z, half.z));
    match &shape.form {
        Form::Box { half } => (local - clamped(local, *half)).magnitude(),
        Form::Sphere { radius } => (local.magnitude() - radius).max(0.0),
        Form::Capsule(capsule) => {
            let nearest = vec3(local.x.clamp(-capsule.half_height, capsule.half_height), 0.0, 0.0);
            ((local - nearest).magnitude() - capsule.radius).max(0.0)
        }
        Form::Hull(solid) => solid.distance(&place, from),
    }
}

fn around(place: &Transform, form: &Form) -> (Vec3, Vec3) {
    let [x, y, z] = Mat33::from_quat(place.rotation).columns;
    let reach = match form {
        Form::Box { half } => (x * half.x).map(f32::abs) + (y * half.y).map(f32::abs) + (z * half.z).map(f32::abs),
        Form::Sphere { radius } => vec3(*radius, *radius, *radius),
        Form::Capsule(capsule) => x.map(|part| part.abs() * capsule.half_height + capsule.radius),
        Form::Hull(solid) => return solid.around(place),
    };
    (place.position, reach)
}

fn nearest_in_bounds(scene: &Scene, body: BodyId, from: Vec3) -> Vec3 {
    let mut low = vec3(f32::MAX, f32::MAX, f32::MAX);
    let mut high = -low;
    for shape in scene.shapes.iter().filter(|shape| shape.body == Some(body)) {
        let place = world_place(scene, shape);
        let (center, reach) = around(&place, &shape.form);
        let (from, to) = (center - reach, center + reach);
        low = vec3(low.x.min(from.x), low.y.min(from.y), low.z.min(from.z));
        high = vec3(high.x.max(to.x), high.y.max(to.y), high.z.max(to.z));
    }
    if low.x > high.x {
        return scene.bodies[body].center_to_world.position;
    }
    vec3(from.x.clamp(low.x, high.x), from.y.clamp(low.y, high.y), from.z.clamp(low.z, high.z))
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Push {
    Impulse,
    Velocity,
    Force,
    Acceleration,
}

#[derive(Clone, Copy)]
pub(crate) struct Center {
    pub at: Vec3,
    pub radius: f32,
    pub from_below: f32,
}

/// The engine takes the strength from where the blast is, and pushes as if it came from a little below.
pub(crate) fn push_away(scene: &mut Scene, body: BodyId, center: &Center, force: f32, push: Push) {
    let Center { at, radius, from_below } = *center;
    if force == 0.0 || scene.bodies[body].is_kinematic {
        return;
    }
    let nearest = nearest_in_bounds(scene, body, at);
    let share = 1.0 - ((nearest - at).magnitude() / radius).clamp(0.0, 1.0);
    let below = at - UP * from_below;
    let nearest = nearest_in_bounds(scene, body, below);
    let away = nearest - below;
    let length = away.magnitude();
    let toward = if length > 0.0 { away * (1.0 / length) } else { UP };
    let force = toward * (force * share);
    let own = &mut scene.bodies[body];
    let torque = (nearest - own.center_to_world.position).cross(force);
    let by_weight = matches!(push, Push::Impulse | Push::Force);
    let (velocity, spin) = if by_weight {
        (force * own.inverse_mass, own.world_inverse_inertia().transform(torque))
    } else {
        (force, torque)
    };
    if matches!(push, Push::Impulse | Push::Velocity) {
        own.kick += velocity;
        own.spin_kick += spin;
    } else {
        own.push += velocity;
        own.spin_push += spin;
    }
    own.sleep.disturb();
}

impl Brawl {
    /// Every collider within the radius counts, so a player is hurt once per limb that is near enough.
    pub fn blast(
        &mut self,
        scene: &mut Scene,
        at: Vec3,
        explosion: &Explosion,
        by: Option<usize>,
        spares: Option<usize>,
    ) {
        const DRAG_OF_THE_BLOWN_AWAY: f32 = 2.0;
        const STOPPING_DRAG: f32 = 999.0;
        let Explosion { radius, damage, shake, .. } = *explosion;
        self.blasts.push(Blast { at, radius, damage, shake });
        let away = CAMERA - at;
        self.shakes.push(away * (shake / away.magnitude()));
        let center = Center { at, radius, from_below: 1.0 };
        let near = scene.shapes.iter().filter_map(|shape| Some((shape.body?, distance(scene, shape, at))));
        let near: Vec<BodyId> = near.filter(|(_, distance)| *distance <= radius).map(|(body, _)| body).collect();
        let mut knocked = vec![false; self.fighters.len()];
        for body in near {
            let weight = (1.0 / scene.bodies[body].inverse_mass / 500.0).clamp(0.01, 1.0);
            let struck = self.owners.get(&body).copied().filter(|_| damage > 0.0);
            if let Some((target, piece)) = struck {
                if spares == Some(target) {
                    continue;
                }
                self.scorch(by, target, piece, damage, at);
                let depth = (radius - (scene.bodies[body].pose().position - at).magnitude()) / radius;
                if explosion.knocks_down_for != 0.0 && !std::mem::replace(&mut knocked[target], true) {
                    self.fighters[target].since_fallen = -explosion.knocks_down_for * depth;
                    for limb in self.fighters[target].bodies.clone() {
                        let limb = &mut scene.bodies[limb];
                        (limb.drag, limb.spin_drag) = (DRAG_OF_THE_BLOWN_AWAY, DRAG_OF_THE_BLOWN_AWAY);
                    }
                }
            } else if damage > 0.0 && self.snake_with(body).is_some() {
                self.hurt_the_snake(body, |softness| damage * softness);
            } else {
                push_away(scene, body, &center, explosion.object_force * weight, Push::Impulse);
                push_away(scene, body, &center, explosion.object_velocity, Push::Velocity);
            }
            push_away(scene, body, &center, explosion.force * weight, Push::Impulse);
            let is_weapon = matches!(self.owners.get(&body), Some((_, Piece::Weapon)));
            if explosion.stops_motion && !is_weapon {
                let body = &mut scene.bodies[body];
                (body.velocity, body.spin) = (Vec3::ZERO, Vec3::ZERO);
                (body.drag, body.spin_drag) = (STOPPING_DRAG, STOPPING_DRAG);
            }
        }
    }

    /// In the game every client reports the damage nobody caused, for everyone, so it counts once per player.
    pub(crate) fn hurt_by_nobody(&mut self, target: usize, damage: f32) {
        let target = &mut self.fighters[target];
        if self.is_fight_on && !target.is_moved_elsewhere() && target.hurt(damage) {
            target.events.push(Event::Hurt { damage, kills: target.health <= 0.0, by: None });
        }
    }

    fn scorch(&mut self, by: Option<usize>, target: usize, piece: Piece, damage: f32, at: Vec3) {
        let limb = match piece {
            Piece::Limb(limb) => limb,
            Piece::Weapon => return self.fighters[target].hurt_the_weapon(damage),
        };
        let damage = damage * self.anatomy.softness[limb as usize];
        match by {
            Some(by) if self.fighters[by].is_moved_elsewhere() => {}
            Some(by) => self.wound(by, target, damage, Means::Shot, Some((at, UP))),
            None => self.hurt_by_nobody(target, damage),
        }
    }
}
