use sf_maps::Shake;
use sf_maps::draw::ShakingCamera;
use sf_physics::math::{Vec3, vec3};
use sf_physics::unity::{Local, Object};
use sf_physics::{
    BodyId, Push, Scene,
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
        let local = Local { scale: vec3(1.0, 1.0, 1.0), ..scene.local_of_the_object(self.ball) };
        Object::new(local, []).point(self.from_the_ball) * self.multiplier + self.stand
    }
}

fn vector([x, y, z]: [f32; 3]) -> Vec3 {
    vec3(x, y, z)
}

impl Brawl {
    /// The shaking camera hangs in the same world as the fighters, and the engine solves its joint together with theirs.
    pub fn hang_the_camera(&mut self, stage: &mut Stage, camera: &ShakingCamera) {
        let bodies = stage.add(&camera.base, None);
        self.follow_with_the_camera(stage, camera, bodies);
    }

    pub(crate) fn follow_with_the_camera(
        &mut self,
        stage: &mut Stage,
        camera: &ShakingCamera,
        bodies: Vec<Option<BodyId>>,
    ) {
        const TOP_SPIN: f32 = 10_000.0;
        self.camera = bodies.into_iter().flatten().next().map(|ball| {
            stage.scene.bodies[ball].top_spin = TOP_SPIN;
            Camera {
                ball,
                from_the_ball: vector(camera.camera),
                stand: vector(camera.stand),
                multiplier: camera.multiplier,
                at: Vec3::ZERO,
            }
        });
        stage.scene.index_everything();
        self.follow_the_ball(&stage.scene);
    }

    pub(crate) fn follow_the_ball(&mut self, scene: &Scene) {
        if let Some(camera) = &mut self.camera {
            camera.at = camera.place(scene);
        }
    }

    /// The main camera follows the ball at the end of a frame, and what is made in a frame starts only after that.
    pub(crate) fn shake_at_start(&mut self, scene: &Scene, shake: &Shake, own: &Object) {
        let camera =
            self.camera.map(|camera| if self.frame_seconds.is_some() { camera.place(scene) } else { camera.at });
        self.shake_toward(camera, shake, own);
    }

    pub(crate) fn shake_by(&mut self, shake: &Shake, own: &Object) {
        self.shake_toward(self.camera.map(|camera| camera.at), shake, own);
    }

    fn shake_toward(&mut self, camera: Option<Vec3>, shake: &Shake, own: &Object) {
        self.shakes.push(shaken(camera.unwrap_or_default(), shake, own));
    }

    pub(crate) fn hear_the_shakes_of_the_fighters(&mut self) {
        for fighter in &mut self.fighters {
            self.shakes.append(&mut fighter.shakes);
        }
    }

    pub(crate) fn shake_the_camera(&mut self, scene: &mut Scene) {
        self.hear_the_shakes_of_the_fighters();
        let shakes = std::mem::take(&mut self.shakes);
        let Some(Camera { ball, .. }) = self.camera else { return };
        for toward in shakes {
            let ball = &mut scene.bodies[ball];
            ball.shove(kick(ball.velocity, toward), Push::Velocity);
        }
    }

    pub(crate) fn turn_the_camera_back(&self, scene: &mut Scene) {
        let Some(Camera { ball, .. }) = self.camera else { return };
        if self.time_scale < 1.0 {
            scene.bodies[ball].spin *= KEPT_IN_SLOW_TIME;
            scene.slow_down(ball, KEPT_IN_SLOW_TIME);
        }
        pull_back(scene, ball);
    }
}

fn shaken(camera: Vec3, shake: &Shake, own: &Object) -> Vec3 {
    let Shake { in_the_world, in_itself, toward_the_camera, strength, .. } = *shake;
    let toward = vector(in_the_world)
        + own.turned(vector(in_itself))
        + direction(camera - own.place().position) * toward_the_camera;
    (if script::length(toward) > 1.0 { direction(toward) } else { toward }) * strength
}

const KEPT_IN_SLOW_TIME: f32 = 0.95;

fn pull_back(scene: &mut Scene, ball: BodyId) {
    const STRENGTH: f32 = 100_000.0;
    let seconds = scene.settings.step_seconds;
    let forward = turn_vector(scene.place_of_the_object(ball).rotation, FORWARD);
    let degrees = script::angle_degrees(forward, RIGHT);
    let torque = script::cross(forward, RIGHT) * degrees * STRENGTH * seconds;
    scene.bodies[ball].twist(torque, Push::Acceleration);
}

fn kick(velocity: Vec3, toward: Vec3) -> Vec3 {
    const STRENGTH: f32 = 5.0;
    const PER_SPEED: f64 = 10.0;
    let toward = toward * STRENGTH;
    let flat = direction(vec3(0.0, toward.y, toward.z)) * script::length(toward);
    let fast = f64::from(script::length(velocity)) * PER_SPEED;
    let calmed = if fast > 1.0 { (1.0 / fast) as f32 } else { 1.0 };
    flat * calmed
}

#[cfg(test)]
mod tests {
    use sf_maps::Shake;
    use sf_physics::math::{Quat, Transform, Vec3, vec3};
    use sf_physics::unity::Object;

    use super::{kick, shaken};

    #[test]
    fn needles_that_appear_push_the_camera_as_in_the_game() {
        let vector = |bits: [u32; 3]| Vec3::from_array(bits.map(f32::from_bits));
        let camera = vector([0xc11f_fcb0, 0x3c77_baa8, 0xbddc_e415]);
        let position = vector([0x3b05_597d, 0x4001_34b3, 0xc055_8885]);
        let shake = Shake {
            in_the_world: [0.0; 3],
            in_itself: [0.0; 3],
            toward_the_camera: 1.0,
            strength: 2.0,
            at_start: true,
            after_seconds: 0.0,
        };
        let toward = shaken(camera, &shake, &Object::alone(&Transform { position, rotation: Quat::IDENTITY }));
        let push = kick(vector([0x3bff_feea, 0x3d6c_7c15, 0xbef3_2aee]), toward);
        assert_eq!([push.x, push.y, push.z].map(f32::to_bits), [0, 0xbf8d_0f49, 0x3fe3_4a31]);
    }

    #[test]
    fn a_shake_in_the_world_and_along_the_object_add_up_to_one_at_most() {
        let quarter = Quat { x: 0.0, y: 0.5f32.sqrt(), z: 0.0, w: 0.5f32.sqrt() };
        let own = Object::alone(&Transform { position: Vec3::ZERO, rotation: quarter });
        let shake = Shake {
            in_the_world: [0.0, -1.0, 0.0],
            in_itself: [0.0, 0.0, 1.0],
            toward_the_camera: 0.0,
            strength: 0.5,
            at_start: true,
            after_seconds: 0.0,
        };
        let away = shaken(Vec3::ZERO, &shake, &own) - vec3(1.0, -1.0, 0.0) * (0.5 * 0.5f32.sqrt());
        assert!(away.magnitude() < 1e-6, "{away:?}");
    }
}
