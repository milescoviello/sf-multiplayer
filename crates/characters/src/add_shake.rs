use sf_maps::Shake;
use sf_physics::math::{Vec3, vec3};
use sf_physics::script::{direction, length};
use sf_physics::unity::Object;

fn vector([x, y, z]: [f32; 3]) -> Vec3 {
    vec3(x, y, z)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AddShake(pub Shake);

impl AddShake {
    pub fn update(&mut self, seconds: f32) {
        self.0.after_seconds -= seconds;
    }

    pub fn shake(&self, camera: Vec3, own: &Object) -> Option<Vec3> {
        let is_to_wait = self.0.after_seconds > 0.0;
        (!is_to_wait).then(|| self.get_direction(camera, own) * self.0.strength)
    }

    fn get_direction(&self, camera: Vec3, own: &Object) -> Vec3 {
        let Shake { in_the_world, in_itself, toward_the_camera, .. } = self.0;
        let toward = vector(in_the_world)
            + own.turned(vector(in_itself))
            + direction(camera - own.place().position) * toward_the_camera;
        if length(toward) > 1.0 { direction(toward) } else { toward }
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::Shake;
    use sf_physics::math::{Vec3, vec3};
    use sf_physics::unity::{Local, Object, from_euler_degrees, stored_rotation};

    use super::AddShake;
    use crate::answers::compare;
    use crate::dice::Dice;

    fn spot(dice: &mut Dice) -> Vec3 {
        let y = (dice.roll(33) as f32 - 16.0) / 8.0;
        vec3(0.0, y, (dice.roll(33) as f32 - 16.0) / 4.0)
    }

    fn words(value: Vec3) -> String {
        value.to_array().map(|part| format!("{:08x}", (part + 0.0).to_bits())).join(",")
    }

    #[test]
    fn a_shake_waits_its_time_and_goes_where_the_game_shakes() {
        compare("AddShake", |dice, told| {
            dice.roll(1_000_000);
            let camera = spot(dice);
            let mut part_of = |parts: f32| dice.roll(17) as f32 / parts;
            let (toward_the_camera, strength, wait) = (part_of(8.0), part_of(4.0), part_of(20.0));
            let at_start = dice.chance();
            let (in_the_world, in_itself) = (spot(dice).to_array(), spot(dice).to_array());
            let shake = Shake { in_the_world, in_itself, toward_the_camera, strength, at_start, after_seconds: wait };
            let mut own = AddShake(shake);
            for turn in 0..20 {
                let position = spot(dice);
                let rotation = stored_rotation(from_euler_degrees([dice.roll(1440) as f32 / 4.0, 0.0, 0.0]));
                let place = Object::world().holding(Local { position, rotation, scale: vec3(1.0, 1.0, 1.0) });
                if turn > 0 {
                    own.update(dice.of(&[1.0 / 64.0, 1.0 / 60.0, 1.0 / 30.0]));
                }
                if let Some(toward) = own.shake(camera, &place).filter(|_| turn > 0 || at_start) {
                    told.say(format_args!("shakes {}", words(toward)));
                }
            }
        });
    }
}
