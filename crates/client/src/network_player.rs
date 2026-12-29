#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetworkPositionPackage {
    pub position: [i16; 2],
    pub rotation: [i8; 2],
    pub y_value: i8,
    pub movement_type: u8,
}

impl NetworkPositionPackage {
    pub fn size(&self) -> usize {
        8
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectilePackage {
    pub shoot_position: [i16; 2],
    pub shoot_vector: [i8; 2],
    pub sync_index: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetworkWeaponPackage {
    pub weapon_type: u8,
    pub fight_state: u8,
    pub projectile_packages: Vec<ProjectilePackage>,
}

impl NetworkWeaponPackage {
    pub fn size(&self) -> usize {
        2 + (6 + 2 * self.projectile_packages.len())
    }
}

fn rounded_hundredths(value: f32) -> f32 {
    format!("{value:.2}").parse().unwrap()
}

fn short_from_vector(vector: [f32; 3]) -> [i16; 2] {
    [(rounded_hundredths(vector[1]) * 100.0) as i16, (rounded_hundredths(vector[2]) * 100.0) as i16]
}

fn byte_from_vector(vector: [f32; 3]) -> [i8; 2] {
    [
        (rounded_hundredths(vector[1]).clamp(-128.0, 127.0) * 100.0) as i8,
        (rounded_hundredths(vector[2]).clamp(-128.0, 127.0) * 100.0) as i8,
    ]
}

pub fn create_network_position_package(
    rig_positions: &[[f32; 3]],
    hip_velocity: [f32; 3],
    look_rotation: [f32; 3],
    movement_y: f32,
    movement_type: u8,
) -> NetworkPositionPackage {
    let mut center = [0.0; 3];
    for position in rig_positions {
        for axis in 0..3 {
            center[axis] += position[axis];
        }
    }
    let count = rig_positions.len() as f32;
    for (axis, value) in center.iter_mut().enumerate() {
        *value = *value / count + hip_velocity[axis] * 0.05;
    }
    NetworkPositionPackage {
        position: short_from_vector(center),
        rotation: byte_from_vector(look_rotation),
        y_value: (rounded_hundredths(movement_y) * 100.0) as i8,
        movement_type,
    }
}

pub fn create_network_weapon_package(
    fight_state: u8,
    projectile_packages: Vec<ProjectilePackage>,
    weapon_type: u8,
) -> NetworkWeaponPackage {
    NetworkWeaponPackage {
        weapon_type,
        fight_state,
        projectile_packages: if fight_state == 1 { projectile_packages } else { Vec::new() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn position_package_uses_rig_average_and_quantization() {
        let package = create_network_position_package(
            &[[1.0, 2.0, 3.0], [3.0, 4.0, 5.0]],
            [0.2, -0.4, 0.6],
            [0.1, 0.25, -0.5],
            0.75,
            2,
        );
        assert_eq!(package.position, [298, 403]);
        assert_eq!(package.rotation, [25, -50]);
        assert_eq!(package.y_value, 75);
        assert_eq!(package.movement_type, 2);
        assert_eq!(package.size(), 8);
    }

    #[test]
    fn weapon_package_only_collects_projectiles_while_attacking() {
        let projectile = ProjectilePackage { shoot_position: [10, -20], shoot_vector: [3, -4], sync_index: 9 };
        let attacking = create_network_weapon_package(1, vec![projectile.clone()], 7);
        assert_eq!(attacking.projectile_packages, vec![projectile.clone()]);
        assert_eq!(attacking.weapon_type, 7);
        assert_eq!(attacking.size(), 10);
        let idle = create_network_weapon_package(0, vec![projectile], 7);
        assert_eq!(idle.projectile_packages.len(), 0);
        assert_eq!(idle.size(), 8);
    }
}
