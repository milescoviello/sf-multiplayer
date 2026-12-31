use sf_maps::UnityRandom;
use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::script::turn_vector;
use sf_unused_scripts::test_chamber::{
    Engine, Package, TestChamberSyncHandler, TestChamberSyncObjectReciever, TestChamberSyncObjectSender,
};

use crate::answers::{Answers, compare};
use crate::dynamic_cam::{bits, somewhere};

struct Told<'a>(&'a mut Answers);

impl Engine for Told<'_> {
    fn rotate_towards(&mut self, from: Vec3, to: Vec3, most_radians: f32, most_length: f32) -> Vec3 {
        let [from, target] = [from, to].map(|own| bits(own.to_array()));
        self.0.say(format_args!("turns {from} {target} {} {}", bits([most_radians]), bits([most_length])));
        to.map(|part| part * 0.5)
    }

    fn look_rotation(&mut self, forward: Vec3, upwards: Vec3) -> Quat {
        let [forward, upwards] = [forward, upwards].map(|own| bits(own.to_array()));
        self.0.say(format_args!("looks {forward} {upwards}"));
        Quat { x: 0.6, y: 0.0, z: 0.0, w: 0.8 }
    }
}

#[test]
fn the_copy_follows_the_object_as_in_the_game() {
    compare("TestChamberSyncHandler", |dice, answers| {
        let mut random = UnityRandom::new(dice.roll(1_000_000) as i32);
        let mut sender = TestChamberSyncObjectSender::start(somewhere(dice), Quat::IDENTITY);
        let mut receiver = TestChamberSyncObjectReciever::new(somewhere(dice), Quat::IDENTITY);
        let settings = [dice.roll(200), 1 + dice.roll(30)];
        let mut own = TestChamberSyncHandler::start(settings, &receiver, &sender);
        let mut on_the_way: Vec<(Package, usize, f32)> = vec![];
        let (mut time, mut real_time) = (0.0_f32, 0.0_f32);
        for frame in 0..30 {
            let (seconds, real) = (dice.of(&[1.0 / 64.0, 1.0 / 60.0, 0.1]), dice.of(&[1.0 / 64.0, 0.05]));
            time += seconds;
            real_time += real;
            if dice.one_in(4) {
                sender.assign_new_destination(&mut random);
            }
            if dice.chance() {
                sender.fake_random_movement(seconds);
            }
            receiver.update(seconds, &mut Told(answers));
            on_the_way.retain(|(package, since, due)| {
                let waits = *since == frame || real_time < *due;
                if !waits {
                    own.send_package_with_ms(*package, &mut receiver, time);
                }
                waits
            });
            if let Some(package) = own.late_update(&sender, seconds) {
                on_the_way.push((package, frame, real_time + package.arrives_after));
            }
            let up = turn_vector(receiver.rotation, vec3(0.0, 1.0, 0.0));
            let [sent, own_place, up] = [sender.position, receiver.position, up].map(|own| bits(own.to_array()));
            answers.say(format_args!("{sent} {own_place} {up}"));
        }
    });
}
