use crate::model::PhysicsSettings;
use crate::unity::{GameFiles, Pointer, Result, fail};

const TIME_MANAGER: i32 = 5;
const PHYSICS_MANAGER: i32 = 55;
const LAYERS: usize = 32;

pub fn physics(files: &GameFiles) -> Result<PhysicsSettings> {
    let name = "globalgamemanagers";
    let file = files.file(name)?;
    let find = |class: i32| {
        let path = file.order.iter().copied().find(|path| file.class(*path) == Some(class));
        path.map(|path| Pointer { file: file.clone(), file_name: name.into(), path })
    };
    let (Some(time), Some(physics)) = (find(TIME_MANAGER), find(PHYSICS_MANAGER)) else {
        return fail("no physics or time settings");
    };
    let step_seconds = time.read()?.f32()?;
    let mut data = physics.read()?;
    let [_, gravity, _] = data.floats()?;
    data.pointer()?;
    let matrix_at = data.remaining() - LAYERS * 4;
    let _tuning = data.bytes(matrix_at)?;
    let layer_masks = (0..LAYERS).map(|_| data.u32()).collect::<Result<_>>()?;
    data.finish()?;
    Ok(PhysicsSettings { gravity, step_seconds, layer_masks, player_mass: 0.0 })
}
