use sf_physics::Scene;
use sf_physics::math::Vec3;

use super::rig::{UP, change_velocity};
use super::{Event, Fighter, Input};
use crate::anatomy::Anatomy;

const FROM_A_WALL: [f32; 2] = [0.75, 0.85];

impl Fighter {
    pub(super) fn jump(&mut self, anatomy: &Anatomy, input: &Input, scene: &mut Scene) {
        const STILL_GROUNDED: f32 = 0.2;
        const BETWEEN_JUMPS: f32 = 0.3;
        let near = self.footing.since_grounded < STILL_GROUNDED || self.footing.since_wall < STILL_GROUNDED;
        if !input.jump_pressed || !near || self.since_fallen <= 0.0 || self.footing.since_jumped <= BETWEEN_JUMPS {
            return;
        }
        let wall = self.leave_the_ground(anatomy);
        self.leap(anatomy, scene, 1.0, (wall != Vec3::ZERO).then_some(wall));
        self.note_a_jump(wall != Vec3::ZERO);
    }

    /// The report of a jump stays until the next one comes, so the game jumps in every frame in between, less each time.
    pub(super) fn jump_as_told(&mut self, anatomy: &Anatomy, scene: &mut Scene, off_a_wall: bool) {
        const SHARE: f32 = 0.3;
        let wall = self.leave_the_ground(anatomy);
        self.leap(anatomy, scene, SHARE, off_a_wall.then_some(wall));
    }

    fn leave_the_ground(&mut self, anatomy: &Anatomy) -> Vec3 {
        if self.footing.since_wall > self.footing.since_grounded {
            self.footing.wall_normal = Vec3::ZERO;
        }
        (self.footing.since_grounded, self.footing.since_wall, self.footing.since_jumped) = (1.0, 1.0, 0.0);
        self.gravity = anatomy.movement.jump_time * 0.5;
        self.footing.wall_normal
    }

    fn leap(&mut self, anatomy: &Anatomy, scene: &mut Scene, share: f32, wall: Option<Vec3>) {
        let force = anatomy.movement.jump_force_multiplier;
        self.events.push(Event::Jumped { off_a_wall: wall.is_some() });
        self.shakes.push(UP * 0.01);
        for body in &self.bodies {
            scene.bodies[*body].velocity.y = 0.0;
            if let Some(wall) = wall {
                change_velocity(scene, *body, wall * share * force * FROM_A_WALL[0]);
                change_velocity(scene, *body, UP * share * force * FROM_A_WALL[1]);
            } else {
                change_velocity(scene, *body, UP * share * force);
            }
        }
    }
}
