use sf_physics::math::Vec3;
use sf_protocol::wire::Writer;

use crate::binary_reader::BinaryReader;
use crate::callback::Thrown;
use crate::rounded_vectors::{ByteVector2, ShortVector2};

pub const ATTACKING: u8 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NetworkPositionPackage {
    pub position: ShortVector2,
    pub rotation: ByteVector2,
    pub y_value: i8,
    pub movement_type: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProjectilePackageStruct {
    pub shoot_position: ShortVector2,
    pub shoot_vector: ByteVector2,
    pub sync_index: u16,
}

#[derive(Clone, Debug, Default)]
pub struct ProjectilePackages(Vec<ProjectilePackageStruct>);

impl ProjectilePackages {
    pub fn add_new(&mut self, has_control: bool, [position, rotation]: [Vec3; 2], sync_index: u16) {
        if has_control {
            let (shoot_position, shoot_vector) = (ShortVector2::of(position), ByteVector2::of(rotation));
            self.0.push(ProjectilePackageStruct { shoot_position, shoot_vector, sync_index });
        }
    }

    pub fn get(&mut self) -> Vec<ProjectilePackageStruct> {
        std::mem::take(&mut self.0)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NetworkWeaponPackage {
    pub weapon_type: u8,
    pub fight_state: u8,
    pub projectile_packages: Vec<ProjectilePackageStruct>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PackageOverflow {
    pub written: usize,
    pub capacity: usize,
}

impl std::fmt::Display for PackageOverflow {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "the state of a player has {} bytes and room for {}", self.written, self.capacity)
    }
}

impl std::error::Error for PackageOverflow {}

impl NetworkPositionPackage {
    pub fn size(&self) -> usize {
        8
    }
}

impl NetworkWeaponPackage {
    /// The game makes too little room for shots: with two or more of them at once it sends nothing.
    pub fn size(&self) -> usize {
        2 + (6 + 2 * self.projectile_packages.len())
    }
}

pub fn write_state(
    position: &NetworkPositionPackage,
    weapon: &NetworkWeaponPackage,
) -> Result<Vec<u8>, PackageOverflow> {
    let capacity = position.size() + weapon.size() + 2;
    let mut data = Writer::with_capacity(capacity);
    data.i16(position.position.x).i16(position.position.y);
    data.i8(position.rotation.x).i8(position.rotation.y);
    data.i8(position.y_value).u8(position.movement_type).u8(weapon.fight_state);
    data.u16(weapon.projectile_packages.len() as u16);
    for shot in &weapon.projectile_packages {
        data.i16(shot.shoot_position.x).i16(shot.shoot_position.y);
        data.i8(shot.shoot_vector.x).i8(shot.shoot_vector.y).u16(shot.sync_index);
    }
    data.u8(weapon.weapon_type);
    let mut data = data.finish();
    if data.len() > capacity {
        return Err(PackageOverflow { written: data.len(), capacity });
    }
    data.resize(capacity, 0);
    Ok(data)
}

pub(super) fn read_state(data: &[u8]) -> Result<(NetworkPositionPackage, NetworkWeaponPackage), Thrown> {
    let mut data = BinaryReader::new(data);
    let position = NetworkPositionPackage {
        position: ShortVector2 { x: data.i16()?, y: data.i16()? },
        rotation: ByteVector2 { x: data.i8()?, y: data.i8()? },
        y_value: data.i8()?,
        movement_type: data.u8()?,
    };
    let fight_state = data.u8()?;
    let shots = data.u16()?;
    let mut shot = || {
        let shoot_position = ShortVector2 { x: data.i16()?, y: data.i16()? };
        let shoot_vector = ByteVector2 { x: data.i8()?, y: data.i8()? };
        Ok(ProjectilePackageStruct { shoot_position, shoot_vector, sync_index: data.u16()? })
    };
    let projectile_packages = (0..shots).map(|_| shot()).collect::<Result<Vec<_>, _>>()?;
    Ok((position, NetworkWeaponPackage { weapon_type: data.u8()?, fight_state, projectile_packages }))
}
