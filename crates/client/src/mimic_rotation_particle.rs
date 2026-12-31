use sf_physics::math::Quat;
use sf_physics::unity::euler_degrees;

pub struct MimicRotationParticle;

impl MimicRotationParticle {
    /// The game hands degrees to a value that the engine takes as radians.
    pub fn update(rotation: Quat) -> f32 {
        euler_degrees(rotation).x
    }
}

#[cfg(test)]
mod tests {
    use sf_physics::unity::{from_euler_degrees, stored_rotation};

    use super::MimicRotationParticle;
    use crate::answers::compare;

    #[test]
    fn a_particle_is_turned_by_its_bullet_as_in_the_game() {
        compare("MimicRotationParticle", |dice, told| {
            dice.roll(1_000_000);
            for _ in 0..12 {
                let rotation = stored_rotation(from_euler_degrees([dice.roll(1440) as f32 / 4.0, 0.0, 0.0]));
                told.say("turns by 3f800000");
                told.say(format_args!("turned {:08x}", (MimicRotationParticle::update(rotation) + 0.0).to_bits()));
            }
        });
    }
}
