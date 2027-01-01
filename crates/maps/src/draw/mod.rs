mod dont_be_rude;
mod font;
mod image;
mod made;
mod material;
mod mesh;
mod numbers;
mod particles;
mod post_processing_profile;
mod prefabs;
mod renderer;
mod screen;
mod scripts;
mod selectable;
mod shader;
mod shader_utilities;
mod shots;
mod sprite;
mod voice;
mod weapons;
mod wind_zone;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::rc::Rc;

use wind_zone::WIND_ZONE;

pub use dont_be_rude::DontBeRude;
pub use font::{Font, Glyph};
pub use image::{Image, PixelFormat};
pub use made::{Pictures, ShakingCamera};
pub use material::{Material, Texturing};
pub use mesh::{Mesh, Vertex};
pub(crate) use particles::PARTICLE_SYSTEM;
pub use particles::{
    Amount, Burst, Collision, Gradient, Limit, Noise, Offspring, ParticleSystem, PerAxis, Shape, ShapeKind, Strips,
    Tint,
};
pub use post_processing_profile::{
    Bloom, ChromaticAberration, ColorGrading, ColorGradingCurve, Curves, PostProcessingProfile, Tonemapping, Vignette,
};
pub use renderer::{Drawable, LineLook, Look, ParticleLook, ParticleShape, SpriteLook, TrailLook};
pub use screen::{
    Along, Arrow, Element, Filling, Frame, Keybindings, Label, MenuScript, OptionButton, Panel, PauseMenu, Picture,
    Screen, Upward, calls, code_animation,
};
pub use selectable::{Button, Click, EventTriggerType, Navigation, Neighbours, Toggle, Trigger};
pub use shots::{
    Flight, Gravity, ProjectileBounce, ProjectileCollision, RayCastForward, Shot, ShotAnimation, ShotComponent,
    ShotEvent, ShotEventAction, ShotEvents,
};
pub use sprite::Sprite;
pub(crate) use voice::{AUDIO_SOURCE, AudioSource};
pub use voice::{Laser, OneShots, Songs, Voice};
pub use wind_zone::WindZone;

use crate::animation::{ANIMATOR, animator};
use crate::extract::components::{BODY, body};
use crate::extract::hierarchy::{Hierarchy, RawNode};
use crate::managed::{Settings, Value};
use crate::model::Part;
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
    pub layer: u8,
    pub mass: Option<f32>,
}

#[derive(Default)]
pub struct Scene {
    pub nodes: Vec<Node>,
    pub needed_objects: HashMap<usize, Vec<usize>>,
    pub sources: Vec<usize>,
    pub drawables: Vec<Drawable>,
    pub particles: Vec<Particles>,
    pub wind_zones: Vec<(usize, WindZone)>,
    pub lines: Vec<(usize, LineLook)>,
    pub trails: Vec<(usize, TrailLook)>,
    pub follows: Vec<(usize, usize)>,
    pub enabled_after: Vec<(usize, f32)>,
    pub beam_ends: Vec<(usize, usize)>,
    pub animated: BTreeSet<usize>,
    pub other_sprites: BTreeMap<usize, Vec<Option<usize>>>,
    pub switched: BTreeSet<usize>,
    pub glows: Vec<usize>,
    pub holes: Vec<(usize, usize)>,
    pub ghosts: Vec<Ghost>,
    pub voices: Vec<Voice>,
    pub one_shots: Vec<OneShots>,
    pub songs: Songs,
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
    pub on_material: Option<usize>,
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
        copy.voices = self.voices.iter().filter_map(|own| own.at_new_places(new)).collect();
        copy.one_shots = self.one_shots.iter().filter_map(|own| own.at_new_places(new)).collect();
        copy.glows = self.glows.iter().filter_map(|node| new(*node)).collect();
        copy.holes = self.holes.iter().filter_map(|(hole, sucks)| Some((new(*hole)?, new(*sucks)?))).collect();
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
        copy.voices = self.voices.iter().filter_map(|own| own.at_new_places(new)).collect();
        copy.one_shots = self.one_shots.iter().filter_map(|own| own.at_new_places(new)).collect();
        copy.glows = self.glows.iter().filter_map(|node| new(*node)).collect();
        copy.holes = self.holes.iter().filter_map(|(hole, sucks)| Some((new(*hole)?, new(*sucks)?))).collect();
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
        let (mut particles, mut wind_zones) = (Vec::new(), Vec::new());
        let mut lines = Vec::new();
        let mut trails = Vec::new();
        let (mut follows, mut sprays) = (Vec::new(), Vec::new());
        let (mut enabled_after, mut beam_ends) = (Vec::new(), Vec::new());
        let (mut glows, mut holes) = (Vec::new(), Vec::new());
        let (mut voices, mut one_shots) = (Vec::new(), Vec::new());
        let (mut animated, mut switched, mut other_sprites) = (BTreeSet::new(), BTreeSet::new(), BTreeMap::new());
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
                scripts: Self::running_scripts(raw)?,
                layer: raw.object.layer,
                mass: raw
                    .components
                    .iter()
                    .find(|part| part.class == BODY)
                    .map(|part| body(&part.at))
                    .transpose()?
                    .map(|body| body.mass),
            });
            drawables.extend(self.drawable(index, raw)?);
            lines.extend(self.line_look(hierarchy, raw)?.map(|look| (index, look)));
            trails.extend(self.trail_look(raw)?.map(|look| (index, look)));
            follows.extend(self.followed(hierarchy, raw)?.map(|other| (index, other)));
            sprays.extend(self.sprays(hierarchy, raw)?);
            enabled_after.extend(self.enabled_later(hierarchy, raw)?);
            voices.extend(self.voice(hierarchy, index)?);
            one_shots.extend(self.one_shots(hierarchy, index)?);
            glows.extend(self.glows(hierarchy, raw)?);
            holes.extend(self.what_a_hole_sucks_in(hierarchy, raw)?.map(|sucks| (index, sucks)));
            beam_ends.extend(self.beam_end(hierarchy, raw)?.map(|end| (index, end)));
            if let Some(own) = raw.components.iter().find(|part| part.class == WIND_ZONE) {
                wind_zones.extend(wind_zone::wind_zone(own.at.read()?)?.map(|wind| (index, wind)));
            }
            let system = raw.components.iter().find(|part| part.class == PARTICLE_SYSTEM);
            if let (Some(system), Some(look)) = (system, self.particle_look(raw)?) {
                let owner = |pointer| hierarchy.owner(&self.files, &system.at, pointer);
                let system = particles::particle_system(system.at.read()?, owner)?;
                particles.push(Particles { node: index, system, look });
            }
        }
        for component in hierarchy.nodes.iter().flat_map(|raw| &raw.components).filter(|part| part.class == ANIMATOR) {
            let read = animator(&self.files, hierarchy, &component.at)?;
            let sprites = read.sprites.into_iter().map(|at| at.map(|at| self.sprite_at(&at)).transpose());
            let sprites = sprites.collect::<Result<Vec<_>>>()?;
            for part in read.parts {
                if let Part::Animator(own) = part {
                    let nodes = own.nodes_with_other_sprites().into_iter();
                    other_sprites.extend(nodes.map(|node| (node as usize, sprites.clone())));
                    animated.extend(own.moved_nodes().into_iter().map(|node| node as usize));
                    switched.extend(own.switched_nodes().into_iter().map(|node| node as usize));
                }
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
            wind_zones,
            lines,
            trails,
            follows,
            sprays,
            enabled_after,
            beam_ends,
            animated,
            other_sprites,
            switched,
            glows,
            holes,
            ghosts,
            voices,
            one_shots,
            songs: self.songs(hierarchy)?,
            spawn_points: vec![],
        })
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
        self.files.follow(from, target)?.map(|at| self.sprite_at(&at)).transpose()
    }

    fn sprite_at(&mut self, at: &Pointer) -> Result<usize> {
        let (mut sprite, texture) = sprite::sprite(at.read()?)?;
        sprite.image = self.image(at, texture)?;
        if let Some(image) = sprite.image.map(|image| &self.images.items[image]) {
            for vertex in &mut sprite.mesh.vertices {
                vertex.uv = [vertex.uv[0] / image.width as f32, vertex.uv[1] / image.height as f32];
            }
        }
        self.sprites.place(at, || Ok(sprite))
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
            at: at.key(),
            shader_at: shader_at.key(),
            keywords: raw.keywords,
            queue: raw.queue,
            images,
            numbers: raw.numbers,
            colors: raw.colors,
        };
        self.materials.place(&at, || Ok(material)).map(Some)
    }
}
