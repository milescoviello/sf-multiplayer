mod font;
mod image;
mod made;
mod material;
mod mesh;
mod particles;
mod post_processing_profile;
mod prefabs;
mod renderer;
mod screen;
mod scripts;
mod shader;
mod shots;
mod sprite;
mod voice;
mod weapons;

use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

pub use font::{Font, Glyph};
pub use image::{Image, PixelFormat};
pub use made::{Pictures, ShakingCamera};
pub use material::{Material, Texturing};
pub use mesh::{Mesh, Vertex};
pub use particles::{
    Amount, Burst, Gradient, Limit, Moment, Noise, Offspring, ParticleSystem, PerAxis, Shape, ShapeKind, Tint,
};
pub use post_processing_profile::{
    Bloom, ChromaticAberration, ColorGrading, ColorGradingCurve, Curves, PostProcessingProfile, Tonemapping, Vignette,
};
pub use renderer::{Drawable, LineLook, Look, ParticleLook, ParticleShape, SpriteLook, TrailLook};
pub use screen::{
    Along, Button, ChatRules, Click, Element, Filling, Frame, Label, Neighbours, OptionButton, Panel, PauseMenu,
    Picture, Screen, Travel, Upward,
};
pub use shots::{Flight, Gravity, ProjectileBounce, ProjectileCollision, RayCastForward, Shot};
pub use sprite::Sprite;
pub(crate) use voice::AudioSource;
pub use voice::Voice;
pub use weapons::{DroppedWeapon, LyingWeapon};

use crate::extract::components::{
    BODY, BOX_COLLIDER, CAPSULE_COLLIDER, MESH_COLLIDER, SPHERE_COLLIDER, body, collider,
};
use crate::extract::hierarchy::{Hierarchy, RawNode};
use crate::managed::{Settings, Value};
use crate::model::Collider;
use crate::unity::{FormatError, GameFiles, LocalPointer, Pointer, Result, fail};

#[derive(Clone)]
pub struct Node {
    pub name: String,
    pub parent: Option<usize>,
    pub active: bool,
    pub position: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
    pub scripts: Vec<Rc<str>>,
    pub network_index: Option<u16>,
    pub weapon: Option<LyingWeapon>,
    pub layer: u8,
    pub mass: Option<f32>,
    pub colliders: Vec<Collider>,
}

#[derive(Default)]
pub struct Scene {
    pub nodes: Vec<Node>,
    pub needed_objects: HashMap<usize, Vec<usize>>,
    pub sources: Vec<usize>,
    pub drawables: Vec<Drawable>,
    pub particles: Vec<Particles>,
    pub lines: Vec<(usize, LineLook)>,
    pub trails: Vec<(usize, TrailLook)>,
    pub follows: Vec<(usize, usize)>,
    pub enabled_after: Vec<(usize, f32)>,
    pub beam_ends: Vec<(usize, usize)>,
    pub glows: Vec<usize>,
    pub ghosts: Vec<Ghost>,
    pub voices: Vec<Voice>,
    pub sprays: Vec<Vec<Spray>>,
    pub spawn_points: Vec<[f32; 3]>,
}

#[derive(Clone)]
pub struct Particles {
    pub node: usize,
    pub system: ParticleSystem,
    pub look: ParticleLook,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spray {
    pub node: usize,
    pub particles: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ghost {
    pub node: usize,
    pub off_material: Option<usize>,
    pub sprite_material: Option<usize>,
}

impl Scene {
    #[must_use]
    pub fn copy_of(&self, part: usize) -> Self {
        let mut new_places = vec![None; self.nodes.len()];
        let mut copy = Self::default();
        for (old, node) in self.nodes.iter().enumerate().skip(part) {
            let mut node = node.clone();
            node.parent = node.parent.and_then(|parent| new_places[parent]);
            if old == part {
                (node.position, node.rotation, node.active) = ([0.0; 3], [0.0, 0.0, 0.0, 1.0], true);
            } else if node.parent.is_none() {
                continue;
            }
            new_places[old] = Some(copy.nodes.len());
            copy.nodes.push(node);
        }
        let new = |node: usize| new_places[node];
        copy.drawables =
            self.drawables.iter().filter_map(|old| Some(Drawable { node: new(old.node)?, ..old.clone() })).collect();
        copy.particles = self
            .particles
            .iter()
            .filter_map(|old| {
                let mut copy = Particles { node: new(old.node)?, ..old.clone() };
                let others = &mut copy.system.others;
                *others =
                    others.iter().filter_map(|other| Some(Offspring { node: new(other.node)?, ..*other })).collect();
                Some(copy)
            })
            .collect();
        copy.trails = self.trails.iter().filter_map(|(node, trail)| Some((new(*node)?, trail.clone()))).collect();
        copy.lines = self
            .lines
            .iter()
            .filter_map(|(node, line)| {
                let through = line.through.iter().map(|node| new(*node)).collect::<Option<_>>()?;
                Some((new(*node)?, LineLook { through, ..line.clone() }))
            })
            .collect();
        copy.follows = self.follows.iter().filter_map(|(node, other)| Some((new(*node)?, new(*other)?))).collect();
        copy.beam_ends = self.beam_ends.iter().filter_map(|(beam, end)| Some((new(*beam)?, new(*end)?))).collect();
        let voices = self.voices.iter();
        copy.voices = voices.filter_map(|own| Some(Voice { node: new(own.node)?, ..own.clone() })).collect();
        copy.glows = self.glows.iter().filter_map(|node| new(*node)).collect();
        let enabled = self.enabled_after.iter();
        copy.enabled_after = enabled.filter_map(|(node, seconds)| Some((new(*node)?, *seconds))).collect();
        let sprays = |sprays: &Vec<Spray>| {
            sprays.iter().filter_map(|spray| Some(Spray { node: new(spray.node)?, ..*spray })).collect()
        };
        copy.sprays = self.sprays.iter().map(sprays).collect();
        copy.needed_objects = self
            .needed_objects
            .iter()
            .filter_map(|(node, roots)| {
                let node = new(*node)?;
                let roots = roots.iter().filter_map(|root| new(*root)).collect();
                Some((node, roots))
            })
            .collect();
        let mut sources = vec![0; copy.nodes.len()];
        for (old, new) in new_places.iter().enumerate() {
            if let Some(new) = new {
                sources[*new] = old;
            }
        }
        copy.sources = sources;
        copy
    }

    #[must_use]
    pub fn copy_of_ordered(&self, ordered: &[(usize, Option<usize>)]) -> Self {
        let mut new_places = vec![None; self.nodes.len()];
        let mut copy = Self::default();
        for (index, (old, parent)) in ordered.iter().enumerate() {
            let mut node = self.nodes[*old].clone();
            node.parent = parent.and_then(|parent| new_places[parent]);
            if index == 0 {
                (node.position, node.rotation, node.active) = ([0.0; 3], [0.0, 0.0, 0.0, 1.0], true);
            } else if node.parent.is_none() {
                continue;
            }
            new_places[*old] = Some(copy.nodes.len());
            copy.sources.push(*old);
            copy.nodes.push(node);
        }
        let new = |node: usize| new_places[node];
        copy.drawables =
            self.drawables.iter().filter_map(|old| Some(Drawable { node: new(old.node)?, ..old.clone() })).collect();
        copy.particles = self
            .particles
            .iter()
            .filter_map(|old| {
                let mut copy = Particles { node: new(old.node)?, ..old.clone() };
                let others = &mut copy.system.others;
                *others =
                    others.iter().filter_map(|other| Some(Offspring { node: new(other.node)?, ..*other })).collect();
                Some(copy)
            })
            .collect();
        copy.trails = self.trails.iter().filter_map(|(node, trail)| Some((new(*node)?, trail.clone()))).collect();
        copy.lines = self
            .lines
            .iter()
            .filter_map(|(node, line)| {
                let through = line.through.iter().map(|node| new(*node)).collect::<Option<_>>()?;
                Some((new(*node)?, LineLook { through, ..line.clone() }))
            })
            .collect();
        copy.follows = self.follows.iter().filter_map(|(node, other)| Some((new(*node)?, new(*other)?))).collect();
        copy.beam_ends = self.beam_ends.iter().filter_map(|(beam, end)| Some((new(*beam)?, new(*end)?))).collect();
        copy.voices =
            self.voices.iter().filter_map(|own| Some(Voice { node: new(own.node)?, ..own.clone() })).collect();
        copy.glows = self.glows.iter().filter_map(|node| new(*node)).collect();
        copy.enabled_after =
            self.enabled_after.iter().filter_map(|(node, seconds)| Some((new(*node)?, *seconds))).collect();
        let sprays = |sprays: &Vec<Spray>| {
            sprays.iter().filter_map(|spray| Some(Spray { node: new(spray.node)?, ..*spray })).collect()
        };
        copy.sprays = self.sprays.iter().map(sprays).collect();
        copy.needed_objects = self
            .needed_objects
            .iter()
            .filter_map(|(node, roots)| {
                let node = new(*node)?;
                let roots = roots.iter().filter_map(|root| new(*root)).collect();
                Some((node, roots))
            })
            .collect();
        copy
    }

    #[must_use]
    pub fn copy_of_with_needed(&self, part: usize, needed: &[usize]) -> Self {
        let mut included = vec![false; self.nodes.len()];
        let mut ordered = Vec::new();
        ordered_subtree(&self.nodes, part, None, &mut included, &mut ordered);
        for root in needed {
            ordered_subtree(&self.nodes, *root, Some(part), &mut included, &mut ordered);
        }
        self.copy_of_ordered(&ordered)
    }
}

fn ordered_subtree(
    nodes: &[Node],
    root: usize,
    parent: Option<usize>,
    included: &mut [bool],
    ordered: &mut Vec<(usize, Option<usize>)>,
) {
    for old in root..nodes.len() {
        let is_under = std::iter::successors(Some(old), |node| nodes[*node].parent).any(|above| above == root);
        if !is_under || included[old] {
            continue;
        }
        included[old] = true;
        let parent = if old == root { parent } else { nodes[old].parent.filter(|parent| included[*parent]) };
        ordered.push((old, parent));
    }
}

struct Shelf<T> {
    places: HashMap<(Rc<str>, i64), usize>,
    items: Vec<T>,
}

impl<T> Default for Shelf<T> {
    fn default() -> Self {
        Self { places: HashMap::new(), items: Vec::new() }
    }
}

impl<T> Shelf<T> {
    fn place(&mut self, at: &Pointer, read: impl FnOnce() -> Result<T>) -> Result<usize> {
        if let Some(place) = self.places.get(&at.key()) {
            return Ok(*place);
        }
        let item = read().map_err(|error| FormatError(format!("{} object {}: {error}", at.file_name, at.path)))?;
        self.items.push(item);
        self.places.insert(at.key(), self.items.len() - 1);
        Ok(self.items.len() - 1)
    }
}

pub struct Art {
    files: GameFiles,
    settings: Settings,
    meshes: Shelf<Mesh>,
    shaders: Shelf<String>,
    materials: Shelf<Material>,
    images: Shelf<Image>,
    sprites: Shelf<Sprite>,
    fonts: Shelf<Font>,
}

impl Art {
    pub fn open(game_data: &Path) -> Result<Self> {
        let files = GameFiles::open(game_data)?;
        Ok(Self {
            settings: Settings::new(&files),
            files,
            meshes: Shelf::default(),
            shaders: Shelf::default(),
            materials: Shelf::default(),
            images: Shelf::default(),
            sprites: Shelf::default(),
            fonts: Shelf::default(),
        })
    }

    pub fn meshes(&self) -> &[Mesh] {
        &self.meshes.items
    }

    pub fn materials(&self) -> &[Material] {
        &self.materials.items
    }

    pub fn images(&self) -> &[Image] {
        &self.images.items
    }

    pub fn dither_images(&mut self) -> Result<Vec<Image>> {
        let images = image::dither_images(&self.files);
        self.files.close("resources.assets");
        images
    }

    pub fn sprites(&self) -> &[Sprite] {
        &self.sprites.items
    }

    pub fn gravity(&self) -> Result<f32> {
        Ok(crate::extract::settings::physics(&self.files)?.gravity)
    }

    pub fn scene(&mut self, number: u32) -> Result<Scene> {
        let level = format!("level{number}");
        let hierarchy = Hierarchy::scene(&self.files, &level)?;
        let scene = self.read(&hierarchy).and_then(|scene| {
            let spawn_points = self.spawn_points(&hierarchy)?;
            Ok(Scene { spawn_points, ..scene })
        });
        self.files.close(&level);
        scene
    }

    pub fn custom_scene(&mut self, level: &crate::editor::CustomLevel) -> Result<Scene> {
        let custom = crate::editor::custom_hierarchy(&self.files, level)?;
        let mut scene = self.read(&custom.hierarchy)?;
        scene.spawn_points = level.spawn_points.iter().map(|[x, y]| [-1.0, *y, *x]).collect();
        for (start, end, network_id) in custom.networked {
            let index = u16::try_from(network_id)
                .map_err(|_| FormatError(format!("network id {network_id} does not fit in a synced index")))?;
            for node in &mut scene.nodes[start..end] {
                if node.network_index.is_some() {
                    node.network_index = Some(index);
                }
            }
        }
        Ok(scene)
    }

    fn spawn_points(&self, hierarchy: &Hierarchy) -> Result<Vec<[f32; 3]>> {
        let Ok((_, info)) = hierarchy.find_script("MapInfo") else { return Ok(vec![]) };
        let settings = self.settings.read(&self.files, &info.at)?.values;
        let Value::List(points) = settings.get("spawnPoints")? else { return fail("no list of spawn points") };
        let place = |point: &Value| {
            let Value::Reference(point) = point else { return fail("a spawn point that is not an object") };
            let Some(node) = hierarchy.owner(&self.files, &info.at, *point)? else {
                return fail("missing spawn point");
            };
            Ok(hierarchy.nodes[node].transform.position)
        };
        points.iter().map(place).collect()
    }

    fn needed_objects(&self, hierarchy: &Hierarchy, raw: &RawNode) -> Result<Vec<usize>> {
        let Some(weapon) = raw.components.iter().find(|part| part.script.as_deref() == Some("Weapon")) else {
            return Ok(vec![]);
        };
        let settings = self.settings.read(&self.files, &weapon.at)?;
        let Value::List(objects) = settings.values.get("neededObjects")? else {
            return fail("a weapon without needed objects");
        };
        objects
            .iter()
            .map(|object| {
                let Value::Reference(target) = object else { return fail("a needed object that is not a reference") };
                let Some(node) = hierarchy.owner(&self.files, &weapon.at, *target)? else {
                    return fail("a needed object outside the character");
                };
                Ok(node)
            })
            .collect()
    }

    fn read(&mut self, hierarchy: &Hierarchy) -> Result<Scene> {
        let mut nodes = Vec::with_capacity(hierarchy.nodes.len());
        let mut needed_objects = HashMap::new();
        let mut drawables = Vec::new();
        let mut particles = Vec::new();
        let mut lines = Vec::new();
        let mut trails = Vec::new();
        let (mut follows, mut sprays) = (Vec::new(), Vec::new());
        let (mut enabled_after, mut beam_ends) = (Vec::new(), Vec::new());
        let (mut glows, mut voices) = (Vec::new(), Vec::new());
        for (index, raw) in hierarchy.nodes.iter().enumerate() {
            let needed = self.needed_objects(hierarchy, raw)?;
            if !needed.is_empty() {
                needed_objects.insert(index, needed);
            }
            nodes.push(Node {
                name: raw.object.name.clone(),
                parent: raw.parent,
                active: raw.object.active,
                position: raw.transform.position,
                rotation: raw.transform.rotation,
                scale: raw.transform.scale,
                scripts: raw.components.iter().filter_map(|component| component.script.clone()).collect(),
                network_index: self.network_index(raw)?,
                weapon: self.lying_weapon(raw)?,
                layer: raw.object.layer,
                mass: raw
                    .components
                    .iter()
                    .find(|part| part.class == BODY)
                    .map(|part| body(&part.at))
                    .transpose()?
                    .map(|body| body.mass),
                colliders: self.colliders(raw)?,
            });
            drawables.extend(self.drawable(index, raw)?);
            lines.extend(self.line_look(hierarchy, raw)?.map(|look| (index, look)));
            trails.extend(self.trail_look(raw)?.map(|look| (index, look)));
            follows.extend(self.followed(hierarchy, raw)?.map(|other| (index, other)));
            sprays.extend(self.sprays(hierarchy, raw)?);
            enabled_after.extend(self.enabled_later(hierarchy, raw)?);
            voices.extend(self.voice(index, raw)?);
            glows.extend(self.glows(hierarchy, raw)?);
            beam_ends.extend(self.beam_end(hierarchy, raw)?.map(|end| (index, end)));
            let system = raw.components.iter().find(|part| part.class == particles::PARTICLE_SYSTEM);
            if let (Some(system), Some(look)) = (system, self.particle_look(raw)?) {
                let owner = |pointer| hierarchy.owner(&self.files, &system.at, pointer);
                let system = particles::particle_system(system.at.read()?, owner)?;
                particles.push(Particles { node: index, system, look });
            }
        }
        let mut ghosts = Vec::new();
        for (index, raw) in hierarchy.nodes.iter().enumerate() {
            ghosts.extend(self.ghost(index, raw)?);
        }
        let sources = (0..nodes.len()).collect();
        drawables.sort_by_key(|own| own.place_in_file);
        Ok(Scene {
            nodes,
            needed_objects,
            sources,
            drawables,
            particles,
            lines,
            trails,
            follows,
            sprays,
            enabled_after,
            beam_ends,
            glows,
            ghosts,
            voices,
            spawn_points: vec![],
        })
    }

    fn network_index(&self, raw: &RawNode) -> Result<Option<u16>> {
        const NOT_NUMBERED: i64 = u16::MAX as i64;
        for component in &raw.components {
            if !matches!(component.script.as_deref(), Some("NetworkSyncableObject" | "DestructiblePiece")) {
                continue;
            }
            let index = self.settings.read(&self.files, &component.at)?.values.integer("m_Index")?;
            if index != NOT_NUMBERED {
                return Ok(Some(index as u16));
            }
        }
        Ok(None)
    }

    fn colliders(&self, raw: &RawNode) -> Result<Vec<Collider>> {
        let shapes = [BOX_COLLIDER, SPHERE_COLLIDER, CAPSULE_COLLIDER, MESH_COLLIDER];
        let colliders = raw.components.iter().filter(|part| shapes.contains(&part.class));
        colliders.map(|part| collider(&self.files, &part.at, part.class)).collect()
    }

    fn mesh(&mut self, from: &Pointer, target: LocalPointer) -> Result<Option<usize>> {
        let Some(at) = self.files.follow(from, target)? else { return Ok(None) };
        self.meshes.place(&at, || mesh::mesh(at.read()?)).map(Some)
    }

    fn image(&mut self, from: &Pointer, target: LocalPointer) -> Result<Option<usize>> {
        let Some(at) = self.files.follow(from, target)? else { return Ok(None) };
        self.images.place(&at, || image::image(&self.files, at.read()?)).map(Some)
    }

    fn sprite(&mut self, from: &Pointer, target: LocalPointer) -> Result<Option<usize>> {
        let Some(at) = self.files.follow(from, target)? else { return Ok(None) };
        let (mut sprite, texture) = sprite::sprite(at.read()?)?;
        sprite.image = self.image(&at, texture)?;
        if let Some(image) = sprite.image.map(|image| &self.images.items[image]) {
            for vertex in &mut sprite.mesh.vertices {
                vertex.uv = [vertex.uv[0] / image.width as f32, vertex.uv[1] / image.height as f32];
            }
        }
        self.sprites.place(&at, || Ok(sprite)).map(Some)
    }

    fn material(&mut self, from: &Pointer, target: LocalPointer) -> Result<Option<usize>> {
        let Some(at) = self.files.follow(from, target)? else { return Ok(None) };
        let raw = material::material(at.read()?)?;
        let Some(shader_at) = self.files.follow(&at, raw.shader)? else { return Ok(None) };
        let shader = self.shaders.place(&shader_at, || shader::name(shader_at.read()?))?;
        let mut images = Vec::new();
        for (name, target, scale, offset) in raw.images {
            if let Some(image) = self.image(&at, target)? {
                images.push((name, Texturing { image, scale, offset }));
            }
        }
        let material = Material {
            name: raw.name,
            shader: self.shaders.items[shader].clone(),
            keywords: raw.keywords,
            queue: raw.queue,
            images,
            numbers: raw.numbers,
            colors: raw.colors,
        };
        self.materials.place(&at, || Ok(material)).map(Some)
    }
}
