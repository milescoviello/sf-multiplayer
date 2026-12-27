use std::path::Path;

use crate::extract::components::{self, RawJoint};
use crate::extract::hierarchy::Hierarchy;
use crate::extract::{MAIN_SCENE, prefabs};
use crate::managed::{ScriptSettings, Settings};
use crate::model::{Body, Collider, ConstantForce, Joint};
use crate::unity::{GameFiles, Result};

pub struct CharacterPart {
    pub name: String,
    pub parent: Option<usize>,
    pub active: bool,
    pub layer: u8,
    pub position: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
    pub body: Option<Body>,
    pub colliders: Vec<Collider>,
    pub joints: Vec<PartJoint>,
    pub constant_force: Option<ConstantForce>,
    pub scripts: Vec<ScriptSettings>,
}

pub struct PartJoint {
    pub connected: Option<usize>,
    pub joint: Joint,
    pub finds_connected_anchor: bool,
}

fn joint(raw: RawJoint, connected: Option<usize>) -> PartJoint {
    PartJoint { connected, joint: raw.joint, finds_connected_anchor: raw.finds_connected_anchor }
}

pub fn character(game_data: &Path) -> Result<Vec<CharacterPart>> {
    let files = GameFiles::open(game_data)?;
    let settings = Settings::new(&files);
    let main = Hierarchy::scene(&files, MAIN_SCENE)?;
    let prefab = Hierarchy::prefab(&files, &prefabs(&files, &main)?.character)?;
    prefab
        .nodes
        .iter()
        .map(|node| {
            let mut part = CharacterPart {
                name: node.object.name.clone(),
                parent: node.parent,
                active: node.object.active,
                layer: node.object.layer,
                position: node.transform.position,
                rotation: node.transform.rotation,
                scale: node.transform.scale,
                body: None,
                colliders: Vec::new(),
                joints: Vec::new(),
                constant_force: None,
                scripts: Vec::new(),
            };
            for component in &node.components {
                match component.class {
                    components::BODY => part.body = Some(components::body(&component.at)?),
                    class @ (components::BOX_COLLIDER
                    | components::SPHERE_COLLIDER
                    | components::CAPSULE_COLLIDER
                    | components::MESH_COLLIDER) => {
                        part.colliders.push(components::collider(&files, &component.at, class)?);
                    }
                    components::CONFIGURABLE_JOINT => {
                        let raw = components::configurable_joint(&component.at)?;
                        let connected = prefab.owner(&files, &component.at, raw.connected)?;
                        part.joints.push(joint(raw, connected));
                    }
                    components::CHARACTER_JOINT => {
                        let raw = components::character_joint(&component.at)?;
                        let connected = prefab.owner(&files, &component.at, raw.connected)?;
                        part.joints.push(joint(raw, connected));
                    }
                    components::CONSTANT_FORCE => {
                        part.constant_force = components::constant_force(component.at.read()?)?;
                    }
                    components::BEHAVIOUR => {
                        let mut script = settings.read(&files, &component.at)?;
                        let resolve = |target| prefab.owner(&files, &component.at, target).ok().flatten();
                        script.values = script.values.resolved(&resolve);
                        part.scripts.push(script);
                    }
                    _ => {}
                }
            }
            Ok(part)
        })
        .collect()
}
