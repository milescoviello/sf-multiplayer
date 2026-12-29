use sf_maps::Explosion;
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::script::{self, direction};
use sf_physics::{BlastCenter, BodyId, Form, Push, Scene, Shape};
use sf_stage::Stage;

use crate::body_part::{BodyPart, Owner};
use crate::fighter::{Brawl, Piece};

const CAMERA_AT_REST: Vec3 = Vec3 { x: 6.0, y: 0.0, z: 0.0 };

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
        let near = stage.scene.near(at, radius).into_iter().map(|shape| &stage.scene.shapes[shape]);
        let near = near.filter(|shape| distance(&stage.scene, shape, at) <= radius);
        let near: Vec<BodyId> = near.filter_map(|shape| shape.body).collect();
        let mut knocked = vec![false; self.fighters.len()];
        for body in near {
            if !stage.scene.is_here(body) {
                continue;
            }
            let weight = (stage.scene.bodies[body].told_mass() / 500.0).clamp(0.01, 1.0);
            let struck = self.body_part(body).map(|(owner, _)| owner).filter(|_| damage > 0.0);
            if let Some(owner) = struck {
                let target = match owner {
                    Owner::Player(target) => Some(target),
                    Owner::Snake(_) => None,
                };
                if target.is_some() && spares == target {
                    continue;
                }
                let away = f64::from(script::distance(at, stage.scene.place_of_the_object(body).position));
                let depth = ((f64::from(radius) - away) / f64::from(radius)) as f32;
                BodyPart::take_damage(self, stage, body, damage, by);
                if let Some(target) = target
                    && explosion.knocks_down_for != 0.0
                    && !std::mem::replace(&mut knocked[target], true)
                {
                    self.fighters[target].info.since_fallen = -explosion.knocks_down_for * depth;
                    for limb in self.fighters[target].bodies.clone() {
                        let limb = &mut stage.scene.bodies[limb];
                        (limb.drag, limb.spin_drag) = (DRAG_OF_THE_BLOWN_AWAY, DRAG_OF_THE_BLOWN_AWAY);
                    }
                }
            } else {
                stage.scene.push_away(body, &center, explosion.object_force * weight, Push::Impulse);
                stage.scene.push_away(body, &center, explosion.object_velocity, Push::Velocity);
            }
            stage.scene.push_away(body, &center, explosion.force * weight, Push::Impulse);
            let is_weapon = matches!(self.owners.get(&body), Some((_, Piece::Weapon)));
            if explosion.stops_motion && !is_weapon {
                stage.scene.set_velocity(body, Vec3::ZERO);
                let body = &mut stage.scene.bodies[body];
                body.spin = Vec3::ZERO;
                (body.drag, body.spin_drag) = (STOPPING_DRAG, STOPPING_DRAG);
            }
            let away = direction(stage.scene.bodies[body].pose().position - at);
            self.dent(stage, body, away * damage * DENTS_PER_DAMAGE);
            self.note_who_struck(body, by);
        }
    }
}
