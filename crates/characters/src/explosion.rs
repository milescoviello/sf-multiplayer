use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::script::{self, direction};
use sf_physics::{BlastCenter, BodyId, Form, Push, Scene, Shape};
use sf_stage::Stage;

use crate::body_part::{BodyPart, Owner};
use crate::drag_handler::DragHandler;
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

#[derive(Clone, Debug)]
pub struct Explosion {
    own: sf_maps::Explosion,
    stop_after: f32,
    damager: Option<usize>,
    spared: Option<usize>,
    root: Option<u64>,
}

impl Explosion {
    pub fn new(own: &sf_maps::Explosion, damager: Option<usize>) -> Self {
        Self { own: *own, stop_after: own.stop_after, damager, spared: None, root: None }
    }

    pub(crate) fn of_a_device(self, root: u64, spared: Option<usize>) -> Self {
        Self { root: Some(root), spared, ..self }
    }

    pub(crate) fn start(&self, brawl: &mut Brawl, stage: &mut Stage, at: Vec3) {
        if self.own.auto {
            self.explode(brawl, stage, at);
        }
    }

    pub(crate) fn fixed_update(&mut self, brawl: &mut Brawl, stage: &mut Stage, at: Vec3) {
        self.stop_after -= stage.scene.settings.step_seconds;
        if self.own.spam && self.stop_after > 0.0 {
            self.explode(brawl, stage, at);
        }
    }

    pub fn explode(&self, brawl: &mut Brawl, stage: &mut Stage, at: Vec3) {
        let sf_maps::Explosion { radius, damage, screen_shake_force: shake, .. } = self.own;
        brawl.blasts.push(Blast { at, radius, damage, shake });
        let camera =
            brawl.camera.map_or(CAMERA_AT_REST, |camera| stage.scene.place_of_the_object(camera.ball).position);
        brawl.shakes.push(direction(camera - at) * shake);
        let mut list = Vec::new();
        for body in self.overlap_sphere(stage, at) {
            if self.concerns(brawl, stage, body) {
                self.reach(brawl, stage, (at, body), &mut list);
            }
        }
    }

    /// Every collider within the radius counts, so a player is hurt once per limb that is near enough.
    fn overlap_sphere(&self, stage: &mut Stage, at: Vec3) -> Vec<BodyId> {
        let radius = self.own.radius;
        let near = stage.scene.near(at, radius).into_iter().map(|shape| &stage.scene.shapes[shape]);
        near.filter(|shape| distance(&stage.scene, shape, at) <= radius).filter_map(|shape| shape.body).collect()
    }

    fn concerns(&self, brawl: &Brawl, stage: &Stage, body: BodyId) -> bool {
        const EVERY_LAYER: i32 = -1;
        let is_of_this_root = self.root.is_some() && brawl.device_bodies.get(&body).copied() == self.root;
        let is_on_the_layer = || {
            let mut shapes =
                stage.scene.shapes_of(body).into_iter().map(|shape| i32::from(stage.scene.shapes[shape].layer));
            shapes.any(|layer| layer == self.own.only_this_layer)
        };
        stage.scene.is_here(body) && !is_of_this_root && (self.own.only_this_layer == EVERY_LAYER || is_on_the_layer())
    }

    fn reach(&self, brawl: &mut Brawl, stage: &mut Stage, (at, body): (Vec3, BodyId), list: &mut Vec<usize>) {
        const STOPPING_DRAG: f32 = 999.0;
        let own = &self.own;
        let center = BlastCenter { at, radius: own.radius, from_below: 1.0 };
        let share = (stage.scene.bodies[body].told_mass() / 500.0).clamp(0.01, 1.0);
        let struck = brawl.body_part(body).map(|(owner, _)| owner).filter(|_| own.damage > 0.0);
        if let Some(owner) = struck {
            let player = if let Owner::Player(player) = owner { Some(player) } else { None };
            if player.is_some() && player == self.spared {
                return;
            }
            let away = f64::from(script::distance(at, stage.scene.place_of_the_object(body).position));
            let depth = ((f64::from(own.radius) - away) / f64::from(own.radius)) as f32;
            BodyPart::take_damage(brawl, stage, body, own.damage, self.damager);
            if let Some(player) = player.filter(|player| own.fall != 0.0 && !list.contains(player)) {
                list.push(player);
                self.knock_down(brawl, stage, player, depth);
            }
        } else {
            stage.scene.push_away(body, &center, own.non_player_force * share, Push::Impulse);
            stage.scene.push_away(body, &center, own.non_player_velocity_change, Push::Velocity);
        }
        stage.scene.push_away(body, &center, own.force * share, Push::Impulse);
        let is_weapon = matches!(brawl.owners.get(&body), Some((_, Piece::Weapon)));
        if own.remove_force && !is_weapon {
            stage.scene.set_velocity(body, Vec3::ZERO);
            let body = &mut stage.scene.bodies[body];
            body.spin = Vec3::ZERO;
            (body.drag, body.spin_drag) = (STOPPING_DRAG, STOPPING_DRAG);
        }
        let away = direction(stage.scene.place_of_the_object(body).position - at);
        brawl.dent(stage, body, away * own.damage * 5.0);
        brawl.note_who_struck(body, self.damager);
    }

    fn knock_down(&self, brawl: &mut Brawl, stage: &mut Stage, player: usize, depth: f32) {
        const DRAG_OF_THE_BLOWN_AWAY: f32 = 2.0;
        for limb in &brawl.fighters[player].bodies {
            DragHandler::set_drag_now(&mut stage.scene.bodies[*limb], DRAG_OF_THE_BLOWN_AWAY);
        }
        brawl.fighters[player].info.since_fallen = -self.own.fall * depth;
    }
}
