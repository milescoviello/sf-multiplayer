use sf_maps::Shake;
use sf_maps::draw::ShakingCamera;
use sf_physics::math::{Transform, Vec3, vec3};
use sf_physics::unity::{Local, Object, stored_rotation};
use sf_physics::{
    BodyId, Push, Scene, Sleep,
    script::{self, direction, turn_vector},
};
use sf_stage::Stage;

use crate::Brawl;

const RIGHT: Vec3 = vec3(1.0, 0.0, 0.0);
const FORWARD: Vec3 = vec3(0.0, 0.0, 1.0);

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub ball: BodyId,
    from_the_ball: Vec3,
    stand: Vec3,
    multiplier: f32,
    at: Vec3,
}

impl Camera {
    pub fn place(&self, scene: &Scene) -> Vec3 {
        let Transform { position, rotation } = scene.bodies[self.ball].pose();
        let local = Local { position, rotation: stored_rotation(rotation), scale: vec3(1.0, 1.0, 1.0) };
        Object::new(local, []).point(self.from_the_ball) * self.multiplier + self.stand
    }
}

fn vector([x, y, z]: [f32; 3]) -> Vec3 {
    vec3(x, y, z)
}

impl Brawl {
    /// The shaking camera hangs in the same world as the fighters, and the engine solves its joint together with theirs.
    pub fn hang_the_camera(&mut self, stage: &mut Stage, camera: &ShakingCamera) {
        const TOP_SPIN: f32 = 10_000.0;
        let ball = stage.add(&camera.base, None).into_iter().flatten().next();
        self.camera = ball.map(|ball| {
            let body = &mut stage.scene.bodies[ball];
            (body.top_spin, body.sleep) = (TOP_SPIN, Sleep::RESTING);
            Camera {
                ball,
                from_the_ball: vector(camera.camera),
                stand: vector(camera.stand),
                multiplier: camera.multiplier,
                at: Vec3::ZERO,
            }
        });
        self.follow_the_ball(&stage.scene);
    }

    pub(crate) fn follow_the_ball(&mut self, scene: &Scene) {
        if let Some(camera) = &mut self.camera {
            camera.at = camera.place(scene);
        }
    }

    /// The main camera follows the ball at the end of a frame, and what is made in a frame starts only after that.
    pub(crate) fn shake_at_start(&mut self, scene: &Scene, shake: &Shake, own: &Transform) {
        let camera = self.camera.map(|camera| if self.is_in_a_frame { camera.place(scene) } else { camera.at });
        self.shake_toward(camera, shake, own);
    }

    pub(crate) fn shake_by(&mut self, shake: &Shake, own: &Transform) {
        self.shake_toward(self.camera.map(|camera| camera.at), shake, own);
    }

    fn shake_toward(&mut self, camera: Option<Vec3>, shake: &Shake, own: &Transform) {
        let Shake { in_the_world, in_itself, toward_the_camera, strength, .. } = *shake;
        let toward = vector(in_the_world)
            + turn_vector(own.rotation, vector(in_itself))
            + direction(camera.unwrap_or_default() - own.position) * toward_the_camera;
        let toward = if script::length(toward) > 1.0 { direction(toward) } else { toward };
        self.shakes.push(toward * strength);
    }

    pub(crate) fn shake_the_camera(&mut self, scene: &mut Scene) {
        for fighter in &mut self.fighters {
            self.shakes.append(&mut fighter.shakes);
        }
        let shakes = std::mem::take(&mut self.shakes);
        let Some(Camera { ball, .. }) = self.camera else { return };
        if self.is_slow {
            let ball = &mut scene.bodies[ball];
            (ball.velocity, ball.spin) = (ball.velocity * KEPT_IN_SLOW_TIME, ball.spin * KEPT_IN_SLOW_TIME);
        }
        pull_back(scene, ball);
        for toward in shakes {
            kick(scene, ball, toward);
        }
    }
}

const KEPT_IN_SLOW_TIME: f32 = 0.95;

fn pull_back(scene: &mut Scene, ball: BodyId) {
    const STRENGTH: f32 = 100_000.0;
    let seconds = scene.settings.step_seconds;
    let ball = &mut scene.bodies[ball];
    let forward = turn_vector(stored_rotation(ball.pose().rotation), FORWARD);
    let degrees = script::angle_degrees(forward, RIGHT);
    let torque = script::cross(forward, RIGHT) * degrees * STRENGTH * seconds;
    ball.twist(torque, Push::Acceleration);
}

fn kick(scene: &mut Scene, ball: BodyId, toward: Vec3) {
    const STRENGTH: f32 = 5.0;
    const PER_SPEED: f64 = 10.0;
    let ball = &mut scene.bodies[ball];
    let toward = toward * STRENGTH;
    let flat = direction(vec3(0.0, toward.y, toward.z)) * script::length(toward);
    let fast = f64::from(script::length(ball.velocity)) * PER_SPEED;
    let calmed = if fast > 1.0 { (1.0 / fast) as f32 } else { 1.0 };
    ball.shove(flat * calmed, Push::Velocity);
}
