mod editor_scene;

use std::collections::HashMap;
use std::rc::Rc;

use crate::draw::bounds_of_a_sprite_renderer;
use crate::extract::components::{
    self, BEHAVIOUR, BODY, BOX_COLLIDER, CONFIGURABLE_JOINT, CONSTANT_FORCE, GameObject, Transform,
};
use crate::extract::hierarchy::{Component, Hierarchy, RawNode};
use crate::extract::{MAIN_SCENE, Prefabs, SelectableDrop, mesh, prefabs, selectable_drops, spawnable_names};
use crate::managed::{Settings, Value};
use crate::model::{Collider, Joint};
use crate::unity::{GameFiles, Pointer, Reader, Result, fail};

pub use editor_scene::{EditorScene, Setting};

pub const DEFAULT_MATERIAL: &str = "Default-Material";
const CAMERA: i32 = 20;
const MATERIAL: i32 = 21;
const MESH_RENDERER: i32 = 23;
const MESH_FILTER: i32 = 33;
const OTHER_RENDERERS: [i32; 3] = [96, 120, 137];
const PARTICLE_SYSTEM_RENDERER: i32 = 199;
const SPRITE_RENDERER: i32 = 212;
const OTHER_JOINTS: [i32; 4] = [59, 138, 144, 145];
const GROUND: &str = "GROUND";

pub struct AssetFiles {
    pub(crate) hierarchy: Hierarchy,
    pub(crate) materials: HashMap<String, Pointer>,
    pub(crate) spawnables: HashMap<String, u16>,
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
    pub layer: u8,
    pub position: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
    pub parts: Vec<AssetPart>,
}

#[derive(Clone, Debug)]
pub enum AssetPart {
    Script { name: Rc<str>, points_at: Option<usize>, mask: u32 },
    Collider(Collider),
    MeshRenderer { middle: [f32; 3], half: [f32; 3] },
    SpriteRenderer { middle: [f32; 3], half: [f32; 3] },
    ParticleSystemRenderer,
    OtherRenderer,
    ConfigurableJoint(Box<Joint>),
    OtherJoint,
    ConstantForce,
    Body,
    Camera { view: [f32; 4], near: f32, far: f32, half_height: f32 },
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
    pub made_as_number: u32,
    pub size_of_the_prefab: Option<[f32; 3]>,
    pub has_lost_its_colliders: bool,
    pub box_collider: Option<BoxInTheWorld>,
    pub joints: Vec<JointInTheWorld>,
    pub network_index: Option<u16>,
    pub is_ground_weapon: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxInTheWorld {
    pub center: [f32; 3],
    pub size: [f32; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct JointInTheWorld {
    pub connected_anchor: [f32; 3],
    pub axis: [f32; 3],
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

/// The engine gives a new cube the standard shader with its own settings. The game's files hold a material of just that.
fn default_material(files: &GameFiles) -> Result<Pointer> {
    const FILE: &str = "sharedassets0.assets";
    let file = files.file(FILE)?;
    for path in file.order.iter().filter(|path| file.class(**path) == Some(MATERIAL)) {
        if file.object(*path)?.string()? == DEFAULT_MATERIAL {
            return Ok(Pointer { file: file.clone(), file_name: FILE.into(), path: *path });
        }
    }
    fail(format!("no material named {DEFAULT_MATERIAL}"))
}

impl Assets {
    pub(crate) fn read(files: &GameFiles, settings: &Settings) -> Result<(Self, AssetFiles)> {
        let main = Hierarchy::scene(files, MAIN_SCENE)?;
        Self::with_a_scene(files, settings, &main, Hierarchy::default())
    }

    fn with_a_scene(
        files: &GameFiles,
        settings: &Settings,
        with_the_resources: &Hierarchy,
        scene: Hierarchy,
    ) -> Result<(Self, AssetFiles)> {
        let main = Hierarchy::scene(files, MAIN_SCENE)?;
        let prefabs = prefabs(files, with_the_resources)?;
        let spawnables = spawnable_names(&prefabs);
        let Prefabs { character, spawnable, placeable, themes } = prefabs;
        let mut hierarchy = Hierarchy::default();
        let mut materials = HashMap::from([(DEFAULT_MATERIAL.to_owned(), default_material(files)?)]);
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
        hierarchy.extend(scene);
        let things = (0..hierarchy.nodes.len()).map(|node| thing(files, settings, &hierarchy, node));
        let things = things.collect::<Result<_>>()?;
        let assets = Self { things, character, placeable, spawnable, themes, weapons, cube };
        Ok((assets, AssetFiles { hierarchy, materials, spawnables }))
    }
}

fn thing(files: &GameFiles, settings: &Settings, hierarchy: &Hierarchy, node: usize) -> Result<Asset> {
    let raw = &hierarchy.nodes[node];
    let parts = raw.components.iter().map(|component| part(files, settings, hierarchy, (node, component)));
    Ok(Asset {
        name: raw.object.name.clone(),
        children: raw.children.clone(),
        is_active: raw.object.active,
        layer: raw.object.layer,
        position: raw.transform.position,
        rotation: raw.transform.rotation,
        scale: raw.transform.scale,
        parts: parts.collect::<Result<Vec<_>>>()?.into_iter().flatten().collect(),
    })
}

fn camera(mut data: Reader) -> Result<AssetPart> {
    data.pointer()?;
    data.script_bool()?;
    data.u32()?;
    data.floats::<4>()?;
    let view = data.floats()?;
    let [near, far, _] = data.floats()?;
    data.script_bool()?;
    Ok(AssetPart::Camera { view, near, far, half_height: data.f32()? })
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
            let (pointer, mask) = match &*name {
                "EnableAfterFrame" => ("obj", None),
                "LaserSpecialBehaviour" => ("targetToPosition", Some("mask")),
                _ => return Ok(Some(AssetPart::Script { name, points_at: None, mask: 0 })),
            };
            let settings = settings.read(files, at)?.values;
            let Value::Reference(object) = settings.get(pointer)? else {
                return fail("a script that points at nothing");
            };
            let points_at = hierarchy.owner_beside(node, files, at, *object)?;
            let mask = mask.map_or(Ok(0), |mask| settings.integer(mask))? as u32;
            AssetPart::Script { name, points_at, mask }
        }
        MESH_RENDERER => {
            let filter = hierarchy.nodes[node].components.iter().find(|part| part.class == MESH_FILTER);
            let bounds = filter.map(|filter| mesh::bounds_of_the_filter(files, &filter.at)).transpose()?;
            let [middle, half] = bounds.unwrap_or_default();
            AssetPart::MeshRenderer { middle, half }
        }
        SPRITE_RENDERER => {
            let [middle, half] = bounds_of_a_sprite_renderer(files, at)?;
            AssetPart::SpriteRenderer { middle, half }
        }
        PARTICLE_SYSTEM_RENDERER => AssetPart::ParticleSystemRenderer,
        CAMERA => camera(at.read()?)?,
        BODY => AssetPart::Body,
        CONSTANT_FORCE => AssetPart::ConstantForce,
        CONFIGURABLE_JOINT => AssetPart::ConfigurableJoint(Box::new(components::configurable_joint(at)?.joint)),
        class if components::COLLIDERS.contains(&class) => AssetPart::Collider(components::collider(files, at, class)?),
        class if OTHER_RENDERERS.contains(&class) => AssetPart::OtherRenderer,
        class if OTHER_JOINTS.contains(&class) => AssetPart::OtherJoint,
        _ => return Ok(None),
    }))
}
