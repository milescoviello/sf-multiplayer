use sf_maps::Tree;
use sf_physics::math::{Vec3, vec3};
use sf_physics::unity::stored_rotation;
use sf_physics::{BodyId, Push, Scene, Sleep, script};
use sf_stage::Stage;

use crate::Brawl;

const RIGHT: Vec3 = vec3(1.0, 0.0, 0.0);
const FORWARD: Vec3 = vec3(0.0, 0.0, 1.0);

impl Brawl {
    /// The shaking camera hangs in the same world as the fighters, and the engine solves its joint together with theirs.
    pub fn hang_the_camera(&mut self, stage: &mut Stage, base: &Tree) {
        const TOP_SPIN: f32 = 10_000.0;
        self.camera = stage.add(base, None).into_iter().flatten().next();
        if let Some(ball) = self.camera {
            let ball = &mut stage.scene.bodies[ball];
            (ball.top_spin, ball.sleep) = (TOP_SPIN, Sleep::RESTING);
        }
    }

    pub(crate) fn shake_the_camera(&mut self, scene: &mut Scene) {
        for fighter in &mut self.fighters {
            self.shakes.append(&mut fighter.shakes);
        }
        let shakes = std::mem::take(&mut self.shakes);
        let Some(ball) = self.camera else { return };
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
    let forward = script::turn_vector(stored_rotation(ball.pose().rotation), FORWARD);
    let degrees = script::angle_degrees(forward, RIGHT);
    let torque = script::cross(forward, RIGHT) * degrees * STRENGTH * seconds;
    ball.twist(torque, Push::Acceleration);
}

fn kick(scene: &mut Scene, ball: BodyId, toward: Vec3) {
    const STRENGTH: f32 = 5.0;
    const PER_SPEED: f64 = 10.0;
    let ball = &mut scene.bodies[ball];
    let toward = toward * STRENGTH;
    let flat = script::direction(vec3(0.0, toward.y, toward.z)) * script::length(toward);
    let fast = f64::from(script::length(ball.velocity)) * PER_SPEED;
    let calmed = if fast > 1.0 { (1.0 / fast) as f32 } else { 1.0 };
    ball.shove(flat * calmed, Push::Velocity);
}
