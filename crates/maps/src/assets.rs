use std::collections::HashMap;
use std::rc::Rc;

use crate::extract::components::{
    self, BEHAVIOUR, BODY, BOX_COLLIDER, CONFIGURABLE_JOINT, CONSTANT_FORCE, GameObject, Transform,
};
use crate::extract::hierarchy::{Component, Hierarchy, RawNode};
use crate::extract::{MAIN_SCENE, Prefabs, SelectableDrop, mesh, prefabs, selectable_drops};
use crate::managed::{Settings, Value};
use crate::model::{Collider, Joint};
use crate::unity::{GameFiles, Pointer, Result, fail};

const MESH_RENDERER: i32 = 23;
const MESH_FILTER: i32 = 33;
const OTHER_RENDERERS: [i32; 5] = [96, 120, 137, 199, 212];
const OTHER_JOINTS: [i32; 4] = [59, 138, 144, 145];
const GROUND: &str = "GROUND";

pub struct AssetFiles {
    pub(crate) hierarchy: Hierarchy,
    pub(crate) materials: HashMap<String, Pointer>,
}

#[derive(Clone, Debug)]
pub struct Assets {
    pub things: Vec<Asset>,
    pub character: usize,
    pub placeable: Vec<usize>,
    pub spawnable: Vec<usize>,
    pub themes: Vec<Theme>,
    pub weapons: Vec<AssetWeapon>,
    pub cube: usize,
}

#[derive(Clone, Debug)]
pub struct AssetWeapon {
    pub index: i32,
    pub name: String,
    pub thing: usize,
}

#[derive(Clone, Debug)]
pub struct Theme {
    pub name: String,
    pub shall_tile: bool,
    pub background: usize,
    pub ground_material: Option<String>,
    pub theme_material: Option<String>,
    pub vegetation: Vec<usize>,
}

#[derive(Clone, Debug)]
pub struct Asset {
    pub name: String,
    pub children: Vec<usize>,
    pub is_active: bool,
    pub position: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
    pub parts: Vec<AssetPart>,
}

#[derive(Clone, Debug)]
pub enum AssetPart {
    Script { name: Rc<str>, enables: Option<usize> },
    Collider(Collider),
    MeshRenderer { middle: [f32; 3], half: [f32; 3] },
    OtherRenderer,
    ConfigurableJoint(Box<Joint>),
    OtherJoint,
    ConstantForce,
    Body,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub of: Option<usize>,
    pub name: String,
    pub parent: Option<usize>,
    pub is_active: bool,
    pub position: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
    pub material: Option<String>,
}

impl Placed {
    pub(crate) fn node(&self, source: Option<&RawNode>) -> RawNode {
        let object = GameObject { name: self.name.clone(), active: self.is_active, ..GameObject::default() };
        let transform = Transform {
            position: self.position,
            rotation: self.rotation,
            scale: self.scale,
            ..source.map(|source| source.transform.clone()).unwrap_or_default()
        };
        RawNode {
            object: GameObject { layer: source.map_or(0, |own| own.object.layer), ..object },
            transform,
            parent: self.parent,
            children: vec![],
            components: source.map(|source| source.components.clone()).unwrap_or_default(),
        }
    }
}

fn hang_up(hierarchy: &mut Hierarchy, files: &GameFiles, prefab: &Pointer) -> Result<usize> {
    let root = hierarchy.nodes.len();
    hierarchy.extend(Hierarchy::prefab(files, prefab)?);
    Ok(root)
}

impl Assets {
    pub(crate) fn read(files: &GameFiles, settings: &Settings) -> Result<(Self, AssetFiles)> {
        let main = Hierarchy::scene(files, MAIN_SCENE)?;
        let Prefabs { character, spawnable, placeable, themes } = prefabs(files, &main)?;
        let mut hierarchy = Hierarchy::default();
        let mut materials = HashMap::new();
        let weapons =
            selectable_drops(files, &main, &character)?.into_iter().map(|SelectableDrop { index, name, drop }| {
                Ok(AssetWeapon { index: i32::from(index), name, thing: hang_up(&mut hierarchy, files, &drop)? })
            });
        let weapons = weapons.collect::<Result<_>>()?;
        let character = hang_up(&mut hierarchy, files, &character)?;
        let mut all = |prefabs: &[Pointer]| -> Result<Vec<usize>> {
            prefabs.iter().map(|prefab| hang_up(&mut hierarchy, files, prefab)).collect()
        };
        let [placeable, spawnable] =
            [placeable, spawnable].map(|own| own.into_iter().map(|(_, prefab)| prefab).collect::<Vec<_>>());
        let (placeable, spawnable) = (all(&placeable)?, all(&spawnable)?);
        let mut named = |material: Option<Pointer>| -> Result<Option<String>> {
            let Some(at) = material else { return Ok(None) };
            let name = at.read()?.string()?;
            materials.insert(name.clone(), at);
            Ok(Some(name))
        };
        let themes = themes.into_iter().map(|theme| {
            Ok(Theme {
                name: theme.name,
                shall_tile: theme.shall_tile,
                background: all(&[theme.background])?[0],
                ground_material: named(theme.ground_material)?,
                theme_material: named(theme.theme_material)?,
                vegetation: all(&theme.vegetation)?,
            })
        });
        let themes = themes.collect::<Result<_>>()?;
        let Some(ground) = placeable.iter().find(|own| hierarchy.nodes[**own].object.name == GROUND) else {
            return fail("the level editor has no ground");
        };
        let cube = hierarchy.nodes.len();
        hierarchy.extend(hierarchy.alone_with(*ground, &[MESH_FILTER, MESH_RENDERER, BOX_COLLIDER]));
        let things = (0..hierarchy.nodes.len()).map(|node| thing(files, settings, &hierarchy, node));
        let things = things.collect::<Result<_>>()?;
        let assets = Self { things, character, placeable, spawnable, themes, weapons, cube };
        Ok((assets, AssetFiles { hierarchy, materials }))
    }
}

fn thing(files: &GameFiles, settings: &Settings, hierarchy: &Hierarchy, node: usize) -> Result<Asset> {
    let raw = &hierarchy.nodes[node];
    let parts = raw.components.iter().map(|component| part(files, settings, hierarchy, (node, component)));
    Ok(Asset {
        name: raw.object.name.clone(),
        children: raw.children.clone(),
        is_active: raw.object.active,
        position: raw.transform.position,
        rotation: raw.transform.rotation,
        scale: raw.transform.scale,
        parts: parts.collect::<Result<Vec<_>>>()?.into_iter().flatten().collect(),
    })
}

fn part(
    files: &GameFiles,
    settings: &Settings,
    hierarchy: &Hierarchy,
    (node, component): (usize, &Component),
) -> Result<Option<AssetPart>> {
    let at = &component.at;
    Ok(Some(match component.class {
        BEHAVIOUR => {
            let Some(name) = component.script.clone() else { return Ok(None) };
            let enables = if &*name == "EnableAfterFrame" {
                let settings = settings.read(files, at)?.values;
                let Value::Reference(object) = settings.get("obj")? else { return fail("nothing to enable") };
                hierarchy.owner_beside(node, files, at, *object)?
            } else {
                None
            };
            AssetPart::Script { name, enables }
        }
        MESH_RENDERER => {
            let filter = hierarchy.nodes[node].components.iter().find(|part| part.class == MESH_FILTER);
            let bounds = filter.map(|filter| mesh::bounds_of_the_filter(files, &filter.at)).transpose()?;
            let [middle, half] = bounds.unwrap_or_default();
            AssetPart::MeshRenderer { middle, half }
        }
        BODY => AssetPart::Body,
        CONSTANT_FORCE => AssetPart::ConstantForce,
        CONFIGURABLE_JOINT => AssetPart::ConfigurableJoint(Box::new(components::configurable_joint(at)?.joint)),
        class if components::COLLIDERS.contains(&class) => AssetPart::Collider(components::collider(files, at, class)?),
        class if OTHER_RENDERERS.contains(&class) => AssetPart::OtherRenderer,
        class if OTHER_JOINTS.contains(&class) => AssetPart::OtherJoint,
        _ => return Ok(None),
    }))
}
