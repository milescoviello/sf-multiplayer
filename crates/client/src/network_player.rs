use crate::net::PlayerState;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PackageOverflow {
    pub written: usize,
    pub capacity: usize,
}

impl std::fmt::Display for PackageOverflow {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "client state package overflow at byte {} of {}", self.written, self.capacity)
    }
}

impl std::error::Error for PackageOverflow {}

struct FixedBuffer {
    bytes: Vec<u8>,
    position: usize,
}

impl FixedBuffer {
    fn new(capacity: usize) -> Self {
        Self { bytes: vec![0; capacity], position: 0 }
    }

    fn write(&mut self, bytes: &[u8]) -> Result<(), PackageOverflow> {
        let capacity = self.bytes.len();
        let end = self.position + bytes.len();
        if end > capacity {
            return Err(PackageOverflow { written: self.position, capacity });
        }
        self.bytes[self.position..end].copy_from_slice(bytes);
        self.position = end;
        Ok(())
    }
}

fn write_client_state_package(
    buffer: &mut FixedBuffer,
    position: NetworkPositionPackage,
    weapon: &NetworkWeaponPackage,
) -> Result<(), PackageOverflow> {
    buffer.write(&position.position[0].to_le_bytes())?;
    buffer.write(&position.position[1].to_le_bytes())?;
    buffer.write(&position.rotation[0].to_le_bytes())?;
    buffer.write(&position.rotation[1].to_le_bytes())?;
    buffer.write(&position.y_value.to_le_bytes())?;
    buffer.write(&position.movement_type.to_le_bytes())?;
    buffer.write(&weapon.fight_state.to_le_bytes())?;
    buffer.write(&(weapon.projectile_packages.len() as u16).to_le_bytes())?;
    for projectile in &weapon.projectile_packages {
        buffer.write(&projectile.shoot_position[0].to_le_bytes())?;
        buffer.write(&projectile.shoot_position[1].to_le_bytes())?;
        buffer.write(&projectile.shoot_vector[0].to_le_bytes())?;
        buffer.write(&projectile.shoot_vector[1].to_le_bytes())?;
        buffer.write(&projectile.sync_index.to_le_bytes())?;
    }
    buffer.write(&weapon.weapon_type.to_le_bytes())?;
    Ok(())
}

pub fn send_new_client_state_package(
    position: &NetworkPositionPackage,
    weapon: &NetworkWeaponPackage,
) -> Result<Vec<u8>, PackageOverflow> {
    let capacity = position.size() + weapon.size() + 2;
    let mut buffer = FixedBuffer::new(capacity);
    write_client_state_package(&mut buffer, *position, weapon)?;
    Ok(buffer.bytes)
}

pub fn client_state_package_written_len(weapon: &NetworkWeaponPackage) -> usize {
    12 + 8 * weapon.projectile_packages.len()
}

#[derive(Clone, Debug, PartialEq)]
pub struct LerpState {
    pub is_lerping: bool,
    pub time_started_lerping: f32,
    pub time_taken_during_lerp: f32,
    pub start_pos: [f32; 3],
    pub end_pos: [f32; 3],
    pub dont_sync_for_frames: i32,
    pub last_package_position: [f32; 3],
}

impl Default for LerpState {
    fn default() -> Self {
        Self {
            is_lerping: false,
            time_started_lerping: 0.0,
            time_taken_during_lerp: 1.0 / 50.0,
            start_pos: [0.0; 3],
            end_pos: [0.0; 3],
            dont_sync_for_frames: 0,
            last_package_position: [0.0; 3],
        }
    }
}

fn add_vectors(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|axis| left[axis] + right[axis])
}

fn subtract_vectors(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|axis| left[axis] - right[axis])
}

fn scale_vector(vector: [f32; 3], scale: f32) -> [f32; 3] {
    std::array::from_fn(|axis| vector[axis] * scale)
}

pub fn calculate_difference(vec1: [f32; 3], vec2: [f32; 3]) -> [f32; 3] {
    subtract_vectors(vec1, vec2)
}

fn lerp_vectors(from: [f32; 3], to: [f32; 3], amount: f32) -> [f32; 3] {
    let amount = amount.clamp(0.0, 1.0);
    std::array::from_fn(|axis| from[axis] + (to[axis] - from[axis]) * amount)
}

impl LerpState {
    pub fn sync_client_state(
        &mut self,
        state: &PlayerState,
        rig_average: [f32; 3],
        current_position: [f32; 3],
    ) -> [f32; 3] {
        let package_position = [0.0, state.position[0], state.position[1]];
        let package_delta = scale_vector(subtract_vectors(package_position, self.last_package_position), 0.5);
        self.last_package_position = package_position;
        let difference = calculate_difference(package_position, rig_average);
        self.is_lerping = true;
        self.start_pos = current_position;
        self.end_pos = add_vectors(current_position, difference);
        package_delta
    }

    pub fn lerp_local_dummy(&mut self, current_position: [f32; 3], time: f32, delta_time: f32) -> [f32; 3] {
        let elapsed = time - self.time_started_lerping;
        let progress = elapsed / self.time_taken_during_lerp;
        let position = if self.dont_sync_for_frames > 0 {
            self.dont_sync_for_frames -= 1;
            current_position
        } else {
            lerp_vectors(current_position, self.end_pos, delta_time * 10.0)
        };
        if progress >= 1.0 {
            self.is_lerping = false;
        }
        position
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn position_package() -> NetworkPositionPackage {
        NetworkPositionPackage { position: [0, 0], rotation: [0, 0], y_value: 0, movement_type: 0 }
    }

    fn weapon_package(projectile_count: usize) -> NetworkWeaponPackage {
        NetworkWeaponPackage {
            weapon_type: 7,
            fight_state: 1,
            projectile_packages: (0..projectile_count)
                .map(|_| ProjectilePackage { shoot_position: [1, 2], shoot_vector: [3, 4], sync_index: 5 })
                .collect(),
        }
    }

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

    #[test]
    fn client_state_package_matches_fixed_buffer_allocation() {
        let position = position_package();
        let empty = send_new_client_state_package(&position, &weapon_package(0)).expect("an empty package");
        assert_eq!(empty, [0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 7, 0, 0, 0, 0, 0, 0]);
        let one = send_new_client_state_package(&position, &weapon_package(1)).expect("one projectile");
        assert_eq!(one, [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 1, 0, 2, 0, 3, 4, 5, 0, 7]);
        for (count, written, capacity) in [(2, 21, 22), (3, 24, 24)] {
            let error =
                send_new_client_state_package(&position, &weapon_package(count)).expect_err("fixed buffer overflow");
            assert_eq!(error, PackageOverflow { written, capacity });
        }
    }

    #[test]
    fn sync_client_state_preserves_package_delta_and_lerp_target() {
        let mut lerp = LerpState::default();
        let state = PlayerState { position: [4.0, 5.0], ..PlayerState::default() };
        let delta = lerp.sync_client_state(&state, [1.0, 2.0, 3.0], [10.0, 20.0, 30.0]);
        assert_eq!(delta, [0.0, 2.0, 2.5]);
        assert_eq!(lerp.last_package_position, [0.0, 4.0, 5.0]);
        assert_eq!(lerp.start_pos, [10.0, 20.0, 30.0]);
        assert_eq!(lerp.end_pos, [9.0, 22.0, 32.0]);
        assert!(lerp.is_lerping);
        assert_eq!(lerp.time_started_lerping, 0.0);
        assert_eq!(lerp.time_taken_during_lerp, 1.0 / 50.0);
        let next = PlayerState { position: [6.0, 8.0], ..state };
        let delta = lerp.sync_client_state(&next, [1.0, 2.0, 3.0], [9.0, 22.0, 32.0]);
        assert_eq!(delta, [0.0, 1.0, 1.5]);
        assert_eq!(lerp.end_pos, [8.0, 26.0, 37.0]);
    }

    #[test]
    fn lerp_local_dummy_honors_frame_delay_and_completes_after_send_rate() {
        let mut lerp =
            LerpState { is_lerping: true, end_pos: [10.0, 0.0, 0.0], dont_sync_for_frames: 1, ..LerpState::default() };
        assert_eq!(lerp.lerp_local_dummy([0.0; 3], 0.01, 0.05), [0.0; 3]);
        assert_eq!(lerp.dont_sync_for_frames, 0);
        assert!(lerp.is_lerping);
        assert_eq!(lerp.lerp_local_dummy([0.0; 3], 0.01, 0.05), [5.0, 0.0, 0.0]);
        assert_eq!(lerp.lerp_local_dummy([5.0, 0.0, 0.0], 0.02, 0.05), [7.5, 0.0, 0.0]);
        assert!(!lerp.is_lerping);
        let mut clamped = LerpState { end_pos: [10.0, 0.0, 0.0], ..LerpState::default() };
        assert_eq!(clamped.lerp_local_dummy([0.0; 3], 0.0, 1.0), [10.0, 0.0, 0.0]);
    }
}
