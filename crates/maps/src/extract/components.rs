use crate::model::{Body, Collider, Combine, ConstantForce, Drive, Give, Hazard, Joint, Motion, Shape, Surface};
use crate::unity::{GameFiles, LocalPointer, Pointer, Reader, Result, fail};

pub const TRANSFORM: i32 = 4;
pub const BODY: i32 = 54;
pub const MESH_COLLIDER: i32 = 64;
pub const BOX_COLLIDER: i32 = 65;
pub const CONSTANT_FORCE: i32 = 75;
pub const BEHAVIOUR: i32 = 114;
pub const SPHERE_COLLIDER: i32 = 135;
pub const CAPSULE_COLLIDER: i32 = 136;
pub const CHARACTER_JOINT: i32 = 144;
pub const CONFIGURABLE_JOINT: i32 = 153;
pub const COLLIDERS: [i32; 4] = [MESH_COLLIDER, BOX_COLLIDER, SPHERE_COLLIDER, CAPSULE_COLLIDER];
pub const RECT_TRANSFORM: i32 = 224;
pub const CANVAS: i32 = 223;

#[derive(Clone, Default)]
pub struct GameObject {
    pub components: Vec<LocalPointer>,
    pub layer: u8,
    pub name: String,
    pub tag: u16,
    pub active: bool,
}

pub fn game_object(mut data: Reader) -> Result<GameObject> {
    let components = data.list(Reader::pointer)?;
    let layer = data.u32()? as u8;
    let name = data.string()?;
    let tag = data.u16()?;
    Ok(GameObject { components, layer, name, tag, active: data.flag()? })
}

#[derive(Clone, Default)]
pub struct Transform {
    pub object: LocalPointer,
    pub rotation: [f32; 4],
    pub position: [f32; 3],
    pub scale: [f32; 3],
    pub children: Vec<LocalPointer>,
    pub parent: LocalPointer,
}

pub fn transform(mut data: Reader) -> Result<Transform> {
    Ok(Transform {
        object: data.pointer()?,
        rotation: data.floats()?,
        position: data.floats()?,
        scale: data.floats()?,
        children: data.list(Reader::pointer)?,
        parent: data.pointer()?,
    })
}

pub fn body(at: &Pointer) -> Result<Body> {
    let mut data = at.read()?;
    data.pointer()?;
    let [mass, drag, angular_drag] = data.floats()?;
    let (gravity, kinematic) = (data.flag()?, data.flag()?);
    let is_smoothed = data.flag()?;
    data.align();
    let constraints = data.i32()? as u8;
    let collides_continuously = data.i32()? != 0;
    data.finish()?;
    Ok(Body {
        file_order: at.path,
        mass,
        drag,
        angular_drag,
        gravity,
        kinematic,
        is_smoothed,
        collides_continuously,
        constraints,
    })
}

fn hazard(tag: &str, name: &str) -> Option<Hazard> {
    match (tag, name) {
        ("Lava", _) => Some(Hazard::Lava),
        ("Kill", "Death") => Some(Hazard::Edge),
        ("Kill", _) => Some(Hazard::Kill),
        _ => None,
    }
}

pub fn collider(files: &GameFiles, at: &Pointer, class: i32) -> Result<Collider> {
    let mut data = at.read()?;
    let object = data.pointer()?;
    let material = data.pointer()?;
    let (trigger, enabled) = (data.flag()?, data.flag()?);
    data.align();
    let shape = match class {
        BOX_COLLIDER => {
            let size = data.floats()?;
            Shape::Box { center: data.floats()?, size }
        }
        SPHERE_COLLIDER => {
            let radius = data.f32()?;
            Shape::Sphere { center: data.floats()?, radius }
        }
        CAPSULE_COLLIDER => {
            let [radius, height] = data.floats()?;
            let axis = data.i32()? as u8;
            Shape::Capsule { center: data.floats()?, radius, height, axis }
        }
        MESH_COLLIDER => {
            let convex = data.flag()?;
            data.flag()?;
            data.align();
            data.f32()?;
            match files.follow(at, data.pointer()?)? {
                Some(mesh) => {
                    let (vertices, triangles) = super::mesh::geometry(&mesh)?;
                    Shape::Mesh { vertices, triangles, convex }
                }
                None => Shape::Mesh { vertices: vec![], triangles: vec![], convex },
            }
        }
        other => return fail(format!("class {other} is not a collider")),
    };
    data.finish()?;
    let surface =
        files.follow(at, material)?.map(|material| surface(material.read()?)).transpose()?.unwrap_or_default();
    let object = files.follow(at, object)?.map(|object| game_object(object.read()?)).transpose()?;
    let hazard = object.and_then(|object| hazard(files.tag(object.tag)?, &object.name));
    Ok(Collider { file_order: at.path, shape, trigger, enabled, surface, hazard })
}

fn surface(mut data: Reader) -> Result<Surface> {
    data.string()?;
    let [dynamic_friction, static_friction, bounciness] = data.floats()?;
    let (friction_combine, bounce_combine) = (combine(data.i32()?)?, combine(data.i32()?)?);
    data.finish()?;
    Ok(Surface { dynamic_friction, static_friction, bounciness, friction_combine, bounce_combine })
}

/// The file keeps the number of `PxCombineMode`. The engine only turns it into the one of the script's
/// `PhysicMaterialCombine`, where multiply comes before minimum, when a script asks.
fn combine(value: i32) -> Result<Combine> {
    Ok(match value {
        0 => Combine::Average,
        1 => Combine::Minimum,
        2 => Combine::Multiply,
        3 => Combine::Maximum,
        other => return fail(format!("combine mode {other}")),
    })
}

pub fn constant_force(mut data: Reader) -> Result<Option<ConstantForce>> {
    data.pointer()?;
    let enabled = data.flag()?;
    data.align();
    let force = ConstantForce {
        force: data.floats()?,
        relative_force: data.floats()?,
        torque: data.floats()?,
        relative_torque: data.floats()?,
    };
    data.finish()?;
    Ok(enabled.then_some(force))
}

fn projection_distance(is_projected: bool, distance: f32, degrees: f32) -> Result<Option<f32>> {
    const ANY_ANGLE: f32 = 180.0;
    if is_projected && degrees < ANY_ANGLE {
        return fail(format!("a joint that is turned back at {degrees} degrees"));
    }
    Ok(is_projected.then_some(distance))
}

fn motion(value: i32) -> Result<Motion> {
    Ok(match value {
        0 => Motion::Locked,
        1 => Motion::Limited,
        2 => Motion::Free,
        other => return fail(format!("joint motion {other}")),
    })
}

fn motions(data: &mut Reader) -> Result<[Motion; 3]> {
    Ok([motion(data.i32()?)?, motion(data.i32()?)?, motion(data.i32()?)?])
}

fn drive(data: &mut Reader) -> Result<Drive> {
    let [spring, damper, max_force] = data.floats()?;
    Ok(Drive { spring, damper, max_force })
}

fn limit(data: &mut Reader) -> Result<f32> {
    let [limit, bounce, contact_distance] = data.floats()?;
    if bounce != 0.0 || contact_distance != 0.0 {
        return fail(format!("a joint limit with bounce {bounce} and contact distance {contact_distance}"));
    }
    Ok(limit)
}

fn give(data: &mut Reader) -> Result<Give> {
    let [spring, damper] = data.floats()?;
    Ok(Give { spring, damper })
}

fn break_force(force: f32) -> Option<f32> {
    force.is_finite().then_some(force)
}

pub struct RawJoint {
    pub connected: LocalPointer,
    pub joint: Joint,
}

pub fn configurable_joint(at: &Pointer) -> Result<RawJoint> {
    let mut data = at.read()?;
    data.pointer()?;
    let connected = data.pointer()?;
    let (anchor, axis) = (data.floats()?, data.floats()?);
    let finds_connected_anchor = data.script_bool()?;
    let (connected_anchor, secondary_axis) = (data.floats()?, data.floats()?);
    let (linear, angular) = (motions(&mut data)?, motions(&mut data)?);
    let linear_give = give(&mut data)?;
    let linear_limit = limit(&mut data)?;
    let twist_give = give(&mut data)?;
    let twist_limits = [limit(&mut data)?, limit(&mut data)?];
    let swing_give = give(&mut data)?;
    let swing_limits = [limit(&mut data)?, limit(&mut data)?];
    let target_position = data.floats()?;
    data.floats::<3>()?;
    let linear_drives = [drive(&mut data)?, drive(&mut data)?, drive(&mut data)?];
    data.floats::<7>()?;
    data.i32()?;
    let (twist_drive, swing_drive) = (drive(&mut data)?, drive(&mut data)?);
    drive(&mut data)?;
    let is_projected = data.i32()? != 0;
    let [distance, degrees] = data.floats()?;
    let projection_distance = projection_distance(is_projected, distance, degrees)?;
    data.flag()?;
    data.script_bool()?;
    let break_at = data.f32()?;
    data.f32()?;
    let collide_connected = data.flag()?;
    data.flag()?;
    data.finish()?;
    let joint = Joint {
        file_order: at.path,
        connected: None,
        anchor,
        connected_anchor,
        finds_connected_anchor,
        axis,
        secondary_axis,
        linear,
        angular,
        linear_limit,
        linear_give,
        twist_limits,
        swing_limits,
        twist_give,
        swing_give,
        linear_drives,
        twist_drive,
        swing_drive,
        target_position,
        collide_connected,
        projection_distance,
        break_force: break_force(break_at),
    };
    Ok(RawJoint { connected, joint })
}

pub fn character_joint(at: &Pointer) -> Result<RawJoint> {
    let mut data = at.read()?;
    data.pointer()?;
    let connected = data.pointer()?;
    let (anchor, axis) = (data.floats()?, data.floats()?);
    let finds_connected_anchor = data.script_bool()?;
    let (connected_anchor, secondary_axis) = (data.floats()?, data.floats()?);
    let twist_give = give(&mut data)?;
    let twist_limits = [limit(&mut data)?, limit(&mut data)?];
    let swing_give = give(&mut data)?;
    let swing_limits = [limit(&mut data)?, limit(&mut data)?];
    let is_projected = data.script_bool()?;
    let [distance, degrees] = data.floats()?;
    let projection_distance = projection_distance(is_projected, distance, degrees)?;
    let break_at = data.f32()?;
    data.f32()?;
    let collide_connected = data.flag()?;
    data.flag()?;
    data.finish()?;
    let joint = Joint {
        file_order: at.path,
        connected: None,
        anchor,
        connected_anchor,
        finds_connected_anchor,
        axis,
        secondary_axis,
        linear: [Motion::Locked; 3],
        angular: [Motion::Limited; 3],
        linear_limit: 0.0,
        linear_give: Give::default(),
        twist_limits,
        swing_limits,
        twist_give,
        swing_give,
        linear_drives: [Drive::default(); 3],
        twist_drive: Drive::default(),
        swing_drive: Drive::default(),
        target_position: [0.0; 3],
        collide_connected,
        projection_distance,
        break_force: break_force(break_at),
    };
    Ok(RawJoint { connected, joint })
}

#[cfg(test)]
mod tests {
    use super::combine;
    use crate::model::Combine;

    #[test]
    fn a_material_keeps_the_mode_in_the_order_of_the_physics_engine() {
        let modes = [0, 1, 2, 3].map(|number| combine(number).expect("a mode"));
        assert_eq!(modes, [Combine::Average, Combine::Minimum, Combine::Multiply, Combine::Maximum]);
        assert!(combine(4).is_err());
    }
}
