use sf_maps::Explosion;
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::script::{self, direction};
use sf_physics::{BlastCenter, BodyId, Form, Push, Scene, Shape};
use sf_stage::Stage;

use crate::fighter::{Brawl, Event, Means, Piece};

const CAMERA_AT_REST: Vec3 = Vec3 { x: 6.0, y: 0.0, z: 0.0 };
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

impl Brawl {
    /// Every collider within the radius counts, so a player is hurt once per limb that is near enough.
    pub fn blast(
        &mut self,
        stage: &mut Stage,
        at: Vec3,
        explosion: &Explosion,
        by: Option<usize>,
        spares: Option<usize>,
    ) {
        const DRAG_OF_THE_BLOWN_AWAY: f32 = 2.0;
        const STOPPING_DRAG: f32 = 999.0;
        const DENTS_PER_DAMAGE: f32 = 5.0;
        let Explosion { radius, damage, shake, .. } = *explosion;
        self.blasts.push(Blast { at, radius, damage, shake });
        let camera = self.camera.map_or(CAMERA_AT_REST, |camera| stage.scene.bodies[camera.ball].pose().position);
        self.shakes.push(direction(camera - at) * shake);
        let center = BlastCenter { at, radius, from_below: 1.0 };
        let near = stage.scene.shapes.iter().filter_map(|shape| Some((shape.body?, distance(&stage.scene, shape, at))));
        let near: Vec<BodyId> = near.filter(|(_, distance)| *distance <= radius).map(|(body, _)| body).collect();
        let mut knocked = vec![false; self.fighters.len()];
        for body in near {
            let weight = (stage.scene.bodies[body].mass / 500.0).clamp(0.01, 1.0);
            let struck = self.owners.get(&body).copied().filter(|_| damage > 0.0);
            if let Some((target, piece)) = struck {
                if spares == Some(target) {
                    continue;
                }
                self.scorch(stage, by, (target, piece), damage, at);
                let depth = (radius - script::distance(at, stage.scene.bodies[body].pose().position)) / radius;
                if explosion.knocks_down_for != 0.0 && !std::mem::replace(&mut knocked[target], true) {
                    self.fighters[target].info.since_fallen = -explosion.knocks_down_for * depth;
                    for limb in self.fighters[target].bodies.clone() {
                        let limb = &mut stage.scene.bodies[limb];
                        (limb.drag, limb.spin_drag) = (DRAG_OF_THE_BLOWN_AWAY, DRAG_OF_THE_BLOWN_AWAY);
                    }
                }
            } else if damage > 0.0 && self.snake_with(body).is_some() {
                self.hurt_the_snake(body, |softness| damage * softness);
            } else {
                stage.scene.push_away(body, &center, explosion.object_force * weight, Push::Impulse);
                stage.scene.push_away(body, &center, explosion.object_velocity, Push::Velocity);
            }
            stage.scene.push_away(body, &center, explosion.force * weight, Push::Impulse);
            let is_weapon = matches!(self.owners.get(&body), Some((_, Piece::Weapon)));
            if explosion.stops_motion && !is_weapon {
                let body = &mut stage.scene.bodies[body];
                (body.velocity, body.spin) = (Vec3::ZERO, Vec3::ZERO);
                (body.drag, body.spin_drag) = (STOPPING_DRAG, STOPPING_DRAG);
            }
            let away = direction(stage.scene.bodies[body].pose().position - at);
            self.dent(stage, body, away * damage * DENTS_PER_DAMAGE);
        }
    }

    /// In the game every client reports the damage nobody caused, for everyone, so it counts once per player.
    pub(crate) fn hurt_by_nobody(&mut self, target: usize, damage: f32) {
        let takes_damage = self.takes_damage();
        let target = &mut self.fighters[target];
        if takes_damage && !target.is_moved_elsewhere() && target.hurt(damage, None) {
            target.events.push(Event::Hurt { damage, kills: target.health <= 0.0, by: None });
        }
    }

    fn scorch(&mut self, stage: &mut Stage, by: Option<usize>, (target, piece): (usize, Piece), damage: f32, at: Vec3) {
        let limb = match piece {
            Piece::Limb(limb) => limb,
            Piece::Weapon => return self.hurt_the_weapon_of(stage, target, damage),
        };
        let damage = damage * self.anatomy.softness[limb as usize];
        match by {
            Some(by) if self.fighters[by].is_moved_elsewhere() => {}
            Some(by) => self.wound(by, target, damage, Means::Shot, Some((at, UP))),
            None => self.hurt_by_nobody(target, damage),
        }
    }
}
