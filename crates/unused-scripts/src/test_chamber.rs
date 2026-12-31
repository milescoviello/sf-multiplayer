use sf_maps::UnityRandom;
use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::script::{angle_degrees, clamp, cross, direction, length, lerp, product, turn_vector};

const UP: Vec3 = vec3(0.0, 1.0, 0.0);

pub trait Engine {
    fn rotate_towards(&mut self, from: Vec3, to: Vec3, most_radians: f32, most_length: f32) -> Vec3;
    fn look_rotation(&mut self, forward: Vec3, upwards: Vec3) -> Quat;
}

#[derive(Clone, Copy, Debug)]
pub struct TestChamberSyncObjectSender {
    pub position: Vec3,
    pub rotation: Quat,
    destination: Vec3,
}

impl TestChamberSyncObjectSender {
    pub fn start(position: Vec3, rotation: Quat) -> Self {
        Self { position, rotation, destination: vec3(0.0, 5.0, 0.0) }
    }

    pub fn fake_random_movement(&mut self, delta_time: f32) {
        let (from, to, share) = (self.position, self.destination, delta_time * 10.0);
        self.position = vec3(lerp(from.x, to.x, share), lerp(from.y, to.y, share), lerp(from.z, to.z, share));
    }

    pub fn assign_new_destination(&mut self, random: &mut UnityRandom) {
        let across = random.between(-2.0, 2.0);
        random.between(-2.0, 2.0);
        let across = clamp(self.destination.z + across, -20.0, 20.0);
        self.destination = vec3(0.0, clamp(across, -20.0, 20.0), across);
    }

    pub fn get_new_position_package(&self) -> Vec3 {
        self.position
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TestChamberSyncObjectReciever {
    pub position: Vec3,
    pub rotation: Quat,
    time_of_last_package: f32,
    distance_to_travel: Vec3,
    speed: f32,
    rotation_speed: f32,
    target_angle: Vec3,
}

impl TestChamberSyncObjectReciever {
    pub fn new(position: Vec3, rotation: Quat) -> Self {
        Self {
            position,
            rotation,
            time_of_last_package: 0.0,
            distance_to_travel: Vec3::ZERO,
            speed: 0.0,
            rotation_speed: 0.0,
            target_angle: Vec3::ZERO,
        }
    }

    pub fn update(&mut self, delta_time: f32, engine: &mut impl Engine) {
        self.lerp_local_object(delta_time, engine);
    }

    fn lerp_local_object(&mut self, delta_time: f32, engine: &mut impl Engine) {
        const RADIANS_FOR_A_DEGREE: f32 = 0.01;
        let way = direction(self.distance_to_travel);
        self.position += way.map(|part| part * self.speed).map(|part| part * delta_time);
        let radians = product([self.rotation_speed, RADIANS_FOR_A_DEGREE, delta_time]) as f32;
        let upwards = engine.rotate_towards(turn_vector(self.rotation, UP), self.target_angle, radians, 0.0);
        self.rotation = engine.look_rotation(cross(vec3(1.0, 0.0, 0.0), upwards), upwards);
    }

    pub fn assign_new_point(&mut self, position: Vec3, up: Vec3, time: f32) {
        let time_between_packages = time - self.time_of_last_package;
        self.time_of_last_package = time;
        self.distance_to_travel = position - self.position;
        self.speed = length(self.distance_to_travel) / time_between_packages;
        let angle_to_travel = angle_degrees(turn_vector(self.rotation, UP), up);
        self.rotation_speed = angle_to_travel / time_between_packages;
        self.target_angle = up;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Package {
    position: Vec3,
    up: Vec3,
    pub arrives_after: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct TestChamberSyncHandler {
    simulated_ms: u32,
    messages_per_second: u32,
    send_rate: f32,
    current_send_tick: f32,
    local_position_diff: Vec3,
}

impl TestChamberSyncHandler {
    pub fn start(
        [simulated_ms, messages_per_second]: [u32; 2],
        receiver: &TestChamberSyncObjectReciever,
        sender: &TestChamberSyncObjectSender,
    ) -> Self {
        let local_position_diff = receiver.position - sender.position;
        Self { simulated_ms, messages_per_second, send_rate: 0.0, current_send_tick: 0.0, local_position_diff }
    }

    pub fn late_update(&mut self, sender: &TestChamberSyncObjectSender, delta_time: f32) -> Option<Package> {
        self.send_rate = 1.0 / self.messages_per_second as f32;
        self.tick_current_send_timer(sender, delta_time)
    }

    fn tick_current_send_timer(&mut self, sender: &TestChamberSyncObjectSender, delta_time: f32) -> Option<Package> {
        self.current_send_tick += delta_time;
        (self.current_send_tick >= self.send_rate).then(|| {
            let package = self.send_new_position_package(sender);
            self.reset_current_send_timer();
            package
        })
    }

    fn reset_current_send_timer(&mut self) {
        self.current_send_tick = 0.0;
    }

    fn send_new_position_package(&self, sender: &TestChamberSyncObjectSender) -> Package {
        let up = turn_vector(sender.rotation, UP);
        Package { position: sender.get_new_position_package(), up, arrives_after: self.simulated_ms as f32 / 1000.0 }
    }

    pub fn send_package_with_ms(&self, package: Package, receiver: &mut TestChamberSyncObjectReciever, time: f32) {
        receiver.assign_new_point(package.position + self.local_position_diff, package.up, time);
    }
}
