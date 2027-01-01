use sf_physics::math::Vec3;

use crate::board::branch::Branch;

pub fn late_update(transform: &mut Branch) {
    transform.put_at(Vec3::ZERO);
}

#[cfg(test)]
mod tests {
    use sf_physics::math::{Quat, vec3};
    use sf_physics::unity::Local;

    use super::{Branch, late_update};
    use crate::answers::compare;

    #[test]
    fn a_canvas_stays_at_the_origin_as_in_the_game() {
        compare("OrigoMeBro", |dice, answers| {
            dice.roll(1_000_000);
            let mut part = || (dice.roll(33) as f32 - 16.0) / 4.0;
            let [above, own] = [0; 2].map(|_| {
                let position = vec3(part(), part(), part());
                Local { position, rotation: Quat::IDENTITY, scale: vec3(1.0, 1.0, 1.0) }
            });
            let mut placed = Branch::default().holding(above).holding(own);
            late_update(&mut placed);
            answers.say(
                placed
                    .world_from_local()
                    .translation
                    .to_array()
                    .map(|part| format!("{:08x}", part.to_bits()))
                    .join(" "),
            );
        });
    }
}
