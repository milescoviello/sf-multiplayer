mod dont_be_rude;
mod editor_sounds;
mod font;
mod grid_layout;
mod image;
mod layout_group;
mod made;
mod material;
mod mesh;
mod numbers;
mod particles;
mod post_processing_profile;
mod prefabs;
mod renderer;
mod scene_light;
mod screen;
mod scripts;
mod scroll_view;
mod selectable;
mod selection_pages;
mod shader;
mod shader_utilities;
mod shots;
mod sprite;
mod to_play;
mod voice;
mod weapons;
mod wind_zone;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::rc::Rc;

use wind_zone::WIND_ZONE;

pub use dont_be_rude::DontBeRude;
pub use editor_sounds::EditorSounds;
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
    Bloom, ChromaticAberration, ColorGrading, ColorGradingCurve, Curves, DepthOfField, PostProcessingProfile,
    Tonemapping, Vignette,
};
pub(crate) use renderer::bounds_of_a_sprite_renderer;
pub use renderer::{Drawable, LineLook, Look, ParticleLook, ParticleShape, SpriteLook, TrailLook};
pub use scene_light::{Cubemap, SceneLight};
pub use screen::{
    Above, Along, Arrow, Element, Filling, Frame, Keybindings, Label, Mask, MenuScript, OptionButton, Panel, PauseMenu,
    Picture, Screen, Upward, calls, code_animation,
};
pub use scroll_view::{ScrollView, Scrollbar};
pub use selectable::{Button, Click, EventTriggerType, Navigation, Neighbours, Toggle, Trigger};
pub use selection_pages::{CategoryRow, LabeledToggle, MapPage, PreviewCanvas, SelectionPage};
pub use shots::{
    Flight, Gravity, ProjectileBounce, ProjectileCollision, RayCastForward, Shot, ShotAnimation, ShotComponent,
    ShotEvent, ShotEventAction, ShotEvents,
};
pub use sprite::Sprite;
pub use to_play::MadeTree;
pub(crate) use voice::{AUDIO_SOURCE, AudioSource};
pub use voice::{Laser, OneShots, Songs, Voice};
pub use wind_zone::WindZone;

use crate::animation::{ANIMATOR, animator};
use crate::assets::{AssetFiles, Assets, EditorScene, Placed};
use crate::extract::components::{BODY, CONFIGURABLE_JOINT, body};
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
    pub listed: Vec<usize>,
    pub tied: Vec<usize>,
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

impl Particles {
    fn at_new_places(&self, new: impl Fn(usize) -> Option<usize>) -> Option<Self> {
        let mut copy = Self { node: new(self.node)?, ..self.clone() };
        let others = copy.system.others.iter();
        copy.system.others = others.filter_map(|other| Some(Offspring { node: new(other.node)?, ..*other })).collect();
        Some(copy)
    }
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
        self.copy_of_with_needed(part, &[])
    }

    fn copy_of_ordered(&self, ordered: &[(usize, Option<usize>)]) -> Self {
        let mut new_places = vec![None; self.nodes.len()];
        let (mut nodes, mut sources) = (Vec::new(), Vec::new());
        for (index, (old, parent)) in ordered.iter().enumerate() {
            let mut node = self.nodes[*old].clone();
            node.parent = parent.and_then(|parent| new_places[parent]);
            if index == 0 {
                (node.position, node.rotation, node.active) = ([0.0; 3], [0.0, 0.0, 0.0, 1.0], true);
            } else if node.parent.is_none() {
                continue;
            }
            new_places[*old] = Some(nodes.len());
            sources.push(*old);
            nodes.push(node);
        }
        let new = |node: usize| new_places[node];
        let both = |(one, other): &(usize, usize)| Some((new(*one)?, new(*other)?));
        let drawable = |old: &Drawable| Some(Drawable { node: new(old.node)?, ..old.clone() });
        let spray = |spray: &Spray| Some(Spray { node: new(spray.node)?, ..*spray });
        let needed = |(node, roots): (&usize, &Vec<usize>)| {
            Some((new(*node)?, roots.iter().filter_map(|root| new(*root)).collect()))
        };
        Self {
            nodes,
            sources,
            needed_objects: self.needed_objects.iter().filter_map(needed).collect(),
            drawables: self.drawables.iter().filter_map(drawable).collect(),
            listed: self.listed.iter().filter_map(|node| new(*node)).collect(),
            tied: self.tied.iter().filter_map(|node| new(*node)).collect(),
            particles: self.particles.iter().filter_map(|own| own.at_new_places(new)).collect(),
            wind_zones: self.wind_zones.iter().filter_map(|(node, wind)| Some((new(*node)?, *wind))).collect(),
            lines: self.lines.iter().filter_map(|(node, line)| Some((new(*node)?, line.at_new_places(new)?))).collect(),
            trails: self.trails.iter().filter_map(|(node, trail)| Some((new(*node)?, trail.clone()))).collect(),
            follows: self.follows.iter().filter_map(both).collect(),
            enabled_after: self.enabled_after.iter().filter_map(|(node, after)| Some((new(*node)?, *after))).collect(),
            beam_ends: self.beam_ends.iter().filter_map(both).collect(),
            animated: self.animated.iter().filter_map(|node| new(*node)).collect(),
            other_sprites: self
                .other_sprites
                .iter()
                .filter_map(|(node, sprites)| Some((new(*node)?, sprites.clone())))
                .collect(),
            switched: self.switched.iter().filter_map(|node| new(*node)).collect(),
            glows: self.glows.iter().filter_map(|node| new(*node)).collect(),
            holes: self.holes.iter().filter_map(both).collect(),
            ghosts: self.ghosts.iter().filter_map(|ghost| Some(Ghost { node: new(ghost.node)?, ..*ghost })).collect(),
            voices: self.voices.iter().filter_map(|own| own.at_new_places(new)).collect(),
            one_shots: self.one_shots.iter().filter_map(|own| own.at_new_places(new)).collect(),
            songs: Songs::default(),
            sprays: self.sprays.iter().map(|sprays| sprays.iter().filter_map(spray).collect()).collect(),
            spawn_points: vec![],
        }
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
    map_images: HashMap<u32, Pointer>,
    default_map_image: Option<Pointer>,
    seed_of_particles: Option<u32>,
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
            map_images: HashMap::new(),
            default_map_image: None,
            seed_of_particles: None,
        })
    }

    fn seeded(&self, system: ParticleSystem) -> ParticleSystem {
        match self.seed_of_particles {
            Some(random_seed) => ParticleSystem { random_seed, use_auto_random_seed: false, ..system },
            None => system,
        }
    }

    #[must_use]
    pub fn with_one_seed_for_all_particles(self, seed: u32) -> Self {
        Self { seed_of_particles: Some(seed), ..self }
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

    pub fn assets(&self) -> Result<(Assets, AssetFiles)> {
        Assets::read(&self.files, &self.settings)
    }

    pub fn editor_scene(&self) -> Result<(EditorScene, AssetFiles)> {
        EditorScene::read(&self.files, &self.settings)
    }

    pub fn canvas_of(&mut self, files: &AssetFiles, placed: &[Placed]) -> Result<Screen> {
        self.screen_of(&files.hierarchy.arranged(placed))
    }

    pub fn scene_of(&mut self, files: &AssetFiles, placed: &[Placed]) -> Result<Scene> {
        let mut scene = self.read(&files.hierarchy.arranged(placed))?;
        scene.drawables.sort_by_key(|drawable| drawable.node);
        for drawable in &mut scene.drawables {
            let Some(name) = &placed[drawable.node].material else { continue };
            let Some(at) = files.materials.get(name) else { return fail(format!("no theme has the material {name}")) };
            drawable.materials = vec![self.material_at(at)?];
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
                let system = self.seeded(particles::particle_system(system.at.read()?, owner)?);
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
            listed: renderer::listed(hierarchy)?,
            tied: hierarchy.nodes_with(CONFIGURABLE_JOINT).collect(),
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
        let at = self.files.follow(from, target)?;
        at.map_or(Ok(None), |at| self.material_at(&at))
    }

    fn material_at(&mut self, at: &Pointer) -> Result<Option<usize>> {
        let raw = material::material(at.read()?)?;
        let Some(shader_at) = self.files.follow(at, raw.shader)? else { return Ok(None) };
        let shader = self.shaders.place(&shader_at, || shader::name(shader_at.read()?))?;
        let mut images = Vec::new();
        for (name, target, scale, offset) in raw.images {
            if let Some(image) = self.image(at, target)? {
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
        self.materials.place(at, || Ok(material)).map(Some)
    }
}
