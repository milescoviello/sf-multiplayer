use sf_maps::{Curve, evaluate};
use sf_physics::math::{Quat, Vec3};
use sf_physics::script::{direction, length, turn_vector};

use super::coroutines::{Coroutines, Yield};

#[derive(Clone, Copy, Debug)]
pub struct Surroundings {
    pub place: Vec3,
    pub rotation: Quat,
    pub target: Option<Vec3>,
}

#[derive(Clone, Debug)]
pub struct PhysicsAnimation {
    pub world_direction: Vec3,
    pub local_direction: Vec3,
    pub curve: Curve,
    pub duration: f32,
    pub force: f32,
    pub keep_going: bool,
    pub play_on_awake: bool,
    pub cap: f32,
    done: bool,
    coroutines: Coroutines<f32>,
    delta_time: f32,
    accelerations: Vec<Vec3>,
}

impl PhysicsAnimation {
    pub fn new(curve: Curve, duration: f32, force: f32) -> Self {
        Self {
            world_direction: Vec3::ZERO,
            local_direction: Vec3::ZERO,
            curve,
            duration,
            force,
            keep_going: false,
            play_on_awake: false,
            cap: 1.0,
            done: false,
            coroutines: Coroutines::default(),
            delta_time: 0.0,
            accelerations: vec![],
        }
    }

    pub fn is_done(&self) -> bool {
        self.done
    }

    pub fn take_accelerations(&mut self) -> Vec<Vec3> {
        std::mem::take(&mut self.accelerations)
    }

    pub fn begin_a_frame(&mut self, seconds: f32) {
        self.delta_time = seconds;
        self.coroutines.begin_a_frame(seconds);
    }

    pub fn start(&mut self, around: &Surroundings) {
        if self.play_on_awake {
            self.play(around);
        }
    }

    pub fn update(&mut self, around: &Surroundings) {
        if self.done && self.keep_going {
            self.add_force(around, evaluate(&self.curve, 1.0));
        }
    }

    pub fn stop(&mut self) {
        self.done = false;
    }

    pub fn play(&mut self, around: &Surroundings) {
        self.done = false;
        self.play_animation(around, 0.0);
    }

    pub fn go_on(&mut self, around: &Surroundings) {
        for share in self.coroutines.due_after_the_updates() {
            self.play_animation(around, share);
        }
    }

    fn play_animation(&mut self, around: &Surroundings, share: f32) {
        if share < 1.0 {
            let share = share + self.delta_time / self.duration;
            self.add_force(around, evaluate(&self.curve, share));
            self.coroutines.wait(Yield::Null, share);
        } else {
            self.done = true;
        }
    }

    fn add_force(&mut self, around: &Surroundings, curve_value: f32) {
        let direction = self.get_direction(around);
        self.accelerations.push(direction * curve_value * self.force * self.delta_time);
    }

    fn get_direction(&self, around: &Surroundings) -> Vec3 {
        let mut result = Vec3::ZERO + self.world_direction;
        result += turn_vector(around.rotation, self.local_direction);
        if let Some(target) = around.target {
            let toward = target - around.place;
            result += if length(toward) > 1.0 { direction(toward) } else { toward };
        }
        if length(result) > self.cap { direction(result) * self.cap } else { result }
    }
}
