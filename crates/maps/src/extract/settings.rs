use crate::model::PhysicsSettings;
use crate::unity::{GameFiles, Result};

const TIME_MANAGER: i32 = 5;
const PHYSICS_MANAGER: i32 = 55;
const LAYERS: usize = 32;

pub fn physics(files: &GameFiles) -> Result<PhysicsSettings> {
    let step_seconds = files.manager(TIME_MANAGER)?.read()?.f32()?;
    let physics = files.manager(PHYSICS_MANAGER)?;
    let mut data = physics.read()?;
    let [_, gravity, _] = data.floats()?;
    data.pointer()?;
    let matrix_at = data.remaining() - LAYERS * 4;
    let _tuning = data.bytes(matrix_at)?;
    let layer_masks = (0..LAYERS).map(|_| data.u32()).collect::<Result<_>>()?;
    data.finish()?;
    Ok(PhysicsSettings { gravity, step_seconds, layer_masks, player_mass: 0.0 })
}
