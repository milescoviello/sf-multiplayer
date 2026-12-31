use crate::scene::Scene;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LevelObjectProperties {
    pub generate_snap_faces: bool,
    pub can_overlap: bool,
    pub has_editor_collider: bool,
}

impl LevelObjectProperties {
    pub const DEFAULT: Self = Self { generate_snap_faces: true, can_overlap: false, has_editor_collider: false };

    pub fn get_object_properties_for(object_name: &str, scene: &mut impl Scene) -> Self {
        match object_name.to_lowercase().as_str() {
            "spike" => Self { generate_snap_faces: true, can_overlap: true, has_editor_collider: true },
            "weapon" => Self { generate_snap_faces: false, can_overlap: false, has_editor_collider: false },
            _ => {
                scene.info(format!("Could not find objectProperties For: {object_name} Returning Default"));
                Self::DEFAULT
            }
        }
    }
}
