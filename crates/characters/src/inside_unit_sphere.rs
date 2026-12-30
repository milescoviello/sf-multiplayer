use sf_maps::UnityRandom;
use sf_physics::math::{Vec3, vec3};
use sf_physics::{cosine, cube_root, sine};

fn random_unit_vector(random: &mut UnityRandom) -> Vec3 {
    let z = random.between(-1.0, 1.0);
    let turn = random.between(0.0, std::f32::consts::TAU);
    let radius = (1.0 - z * z).sqrt();
    vec3(cosine(turn) * radius, sine(turn) * radius, z)
}

pub(crate) fn inside_unit_sphere(random: &mut UnityRandom) -> Vec3 {
    let toward = random_unit_vector(random);
    toward * cube_root(random.value())
}

#[cfg(test)]
mod tests {
    use sf_maps::UnityRandom;
    use sf_physics::math::vec3;

    use super::inside_unit_sphere;

    #[test]
    fn a_point_takes_three_numbers_and_never_a_second_try() {
        let mut random = UnityRandom::from_state([1_293_231_429, 549_180_949, 1_649_711_142, 3_186_533_316]);
        let mut after = random.clone();
        for _ in 0..3 {
            after.next_state();
        }
        let away = inside_unit_sphere(&mut random) - vec3(-0.529_113_7, 0.025_229_603, 0.087_891_52);
        assert!(away.magnitude() < 1e-6, "{away:?}");
        assert_eq!(random.next_state(), after.next_state());
    }
}
