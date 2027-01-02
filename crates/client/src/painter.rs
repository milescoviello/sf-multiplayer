mod editor;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::error::Error;
use std::sync::Arc;

use glam::{Affine3A, Mat4, Vec3};
use sf_maps::UnityRandom;
use sf_maps::draw::{Art, Image, Pictures, Scene, Shot};
use sf_physics::math::vec3;
use sf_physics::unity::{Local, Object};
use sf_stage::{Look, PictureNoise};

use crate::back_ground::BackGround;
use crate::board::{Board, Sheet, drawn_as_one, middle_of};
use crate::devices::{self, things};
use crate::figure::in_hand;
use crate::gestures::effects;
use crate::line::{CameraMatrices, Stroke};
use crate::particles::{Carrier, Emitter, Obstacles};
use crate::place::Placed;
use crate::post_processing::ScreenEffects;
use crate::render::{
    Camera, DEPTH_FORMAT, Draw, Drawing, Figures, Finisher, Frame, Gpu, Overlay, PictureOfAMap, Player, Props,
    Recording, RenderObjectData, Ribbons, RuntimeNumbers, SCENE_FORMAT, Sheets, Sparks, Stage, Surfaces, Target,
    view_of,
};
use crate::shots::{shot_part_models, volleys};
use crate::swarm::{Cue, Cued, Swarm};
use crate::view::View;
use crate::weapons::Model;

use editor::EditorEffects;
pub use editor::{EditorPicture, SeenByACamera};

const BACKGROUND: wgpu::Color = wgpu::Color { r: 0.184_313_73, g: 0.184_313_73, b: 0.184_313_73, a: 0.0 };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    Scene,
    Screen,
}

fn turned_over(clip_from_world: Mat4) -> Mat4 {
    Mat4::from_scale(Vec3::new(1.0, -1.0, 1.0)) * clip_from_world
}

fn report(not_drawn: &BTreeSet<String>) {
    for missing in not_drawn {
        eprintln!("not drawn yet: {missing}");
    }
}

#[derive(Default)]
pub struct Loose<'a> {
    pub models: Vec<(Model, Affine3A)>,
    pub emitters: Vec<(usize, &'a Emitter)>,
    pub ribbons: Vec<Stroke<'a>>,
    pub sheets: Vec<Arc<[Sheet]>>,
    pub menu: Arc<[Sheet]>,
    pub noise: Option<PictureNoise>,
}

#[derive(Default)]
pub struct MapNow {
    pub places: HashMap<usize, Object>,
    pub before_they_moved: HashMap<usize, Object>,
    pub speeds: HashMap<usize, Option<Vec3>>,
    pub animated: HashMap<usize, Local>,
    pub switched: HashMap<usize, bool>,
    pub looks: HashMap<usize, Look>,
    pub stand_ins: HashSet<usize>,
    pub playing_particles: Vec<usize>,
    pub cues: Vec<Cued>,
}

fn by_their_numbers<T>(all: HashMap<usize, T>, number: impl Fn(usize) -> Option<usize>) -> HashMap<usize, T> {
    all.into_iter().filter_map(|(place, own)| Some((number(place)?, own))).collect()
}

impl MapNow {
    #[must_use]
    pub fn with_numbers(self, number: impl Fn(usize) -> Option<usize>) -> Self {
        let Self { places, before_they_moved, speeds, animated, switched, looks, stand_ins, playing_particles, cues } =
            self;
        Self {
            places: by_their_numbers(places, &number),
            before_they_moved: by_their_numbers(before_they_moved, &number),
            speeds: by_their_numbers(speeds, &number),
            animated: by_their_numbers(animated, &number),
            switched: by_their_numbers(switched, &number),
            looks: by_their_numbers(looks, &number),
            stand_ins: stand_ins.into_iter().filter_map(&number).collect(),
            playing_particles: playing_particles.into_iter().filter_map(&number).collect(),
            cues: cues.into_iter().filter_map(|own| Some(Cued { node: number(own.node)?, ..own })).collect(),
        }
    }

    #[must_use]
    pub fn over(self, below: Self) -> Self {
        fn laid<T>(above: HashMap<usize, T>, mut below: HashMap<usize, T>) -> HashMap<usize, T> {
            below.extend(above);
            below
        }
        Self {
            places: laid(self.places, below.places),
            animated: laid(self.animated, below.animated),
            switched: laid(self.switched, below.switched),
            looks: laid(self.looks, below.looks),
            ..self
        }
    }

    pub fn is_empty(&self) -> bool {
        self.places.is_empty()
    }
}

struct Map {
    stage: Stage,
    sparks: Sparks,
    swarm: Swarm,
    particles: Vec<usize>,
    moves_to: Option<Vec<Affine3A>>,
    was_hidden: bool,
    slid: Vec3,
    backgrounds: Vec<BackGround>,
    nodes_of_the_backgrounds: Vec<usize>,
}

pub struct Weaponry {
    pub dropped: Vec<Option<Scene>>,
    pub presents: Vec<Scene>,
    pub crown: Scene,
    pub shots: Vec<Option<Shot>>,
    pub pictures: Pictures,
    pub wings: Vec<Scene>,
    pub camera_rig: Scene,
}

enum Thing<'a> {
    Draw(Draw),
    Canvas(&'a [Sheet]),
}

struct Targets {
    scene: Target,
    depth: Target,
    screen: Target,
    finished: Target,
}

impl Targets {
    fn of(gpu: &Gpu, size: [u32; 2], output: wgpu::TextureFormat) -> Self {
        Self {
            scene: Target::new(gpu, size, SCENE_FORMAT),
            depth: Target::new(gpu, size, DEPTH_FORMAT),
            screen: Target::new(gpu, size, SCENE_FORMAT),
            finished: Target::new(gpu, size, output),
        }
    }
}

pub struct Painter {
    pub gpu: Gpu,
    surfaces: Surfaces,
    finisher: Finisher,
    main_effects: ScreenEffects,
    menu_effects: ScreenEffects,
    editor_effects: Option<EditorEffects>,
    random: UnityRandom,
    random_seed: Option<i32>,
    time: f32,
    pub draws_particles: bool,
    camera: Camera,
    menu_camera: Camera,
    output: wgpu::TextureFormat,
    map: Option<Map>,
    next_map: Option<Map>,
    last_applied_scale: f32,
    shot_sparks: Option<Sparks>,
    ribbons: Option<Ribbons>,
    figures: Option<Figures>,
    props: Option<Props>,
    sheets: Option<Sheets>,
    pub overlay: Overlay,
    targets: Option<Targets>,
    pub view: View,
    pub shown: Shown,
    pub is_blurred: bool,
    pub recorded_numbers: Option<RuntimeNumbers>,
}

impl Map {
    fn let_the_particles_follow(&mut self) {
        if let Some(world) = self.moves_to.take() {
            self.swarm.place(&self.particles, &world, self.slid);
        }
    }

    fn go_on_from(&mut self, before: Self, nodes_before: &[Option<usize>]) {
        let place_before = |node: usize, all: &[usize]| all.iter().position(|own| Some(*own) == nodes_before[node]);
        for (own, node) in self.backgrounds.iter_mut().zip(&self.nodes_of_the_backgrounds) {
            if let Some(place) = place_before(*node, &before.nodes_of_the_backgrounds) {
                own.clone_from(&before.backgrounds[place]);
            }
        }
        let mut emitters: Vec<_> = before.swarm.emitters.into_iter().map(Some).collect();
        for (own, node) in self.swarm.emitters.iter_mut().zip(&self.particles) {
            let there = place_before(*node, &before.particles).and_then(|place| emitters[place].take());
            if let Some(emitter) = there {
                *own = emitter;
            }
        }
    }
}

impl Painter {
    pub fn new(
        gpu: Gpu,
        output: wgpu::TextureFormat,
        art: &mut Art,
        random_seed: Option<i32>,
    ) -> Result<Self, Box<dyn Error>> {
        let finisher = Finisher::new(&gpu)?;
        let surfaces = Surfaces::new(&gpu);
        let (main, blurred, menu) = (art.main_camera_profile()?, art.blurred_profile()?, art.menu_camera_profile()?);
        let noise = art.dither_images()?;
        Ok(Self {
            camera: Camera::new(&gpu, &surfaces),
            menu_camera: Camera::new(&gpu, &surfaces),
            overlay: Overlay::new(&gpu, &surfaces.images, output),
            surfaces,
            finisher,
            main_effects: ScreenEffects::new(&gpu, SCENE_FORMAT, &[main, blurred], &noise, art.images()),
            menu_effects: ScreenEffects::new(&gpu, output, &[menu], &noise, art.images()),
            editor_effects: None,
            random: UnityRandom::new(random_seed.unwrap_or_else(|| fastrand::i32(..))),
            random_seed,
            time: 0.0,
            draws_particles: random_seed.is_none(),
            output,
            map: None,
            next_map: None,
            last_applied_scale: 1.0,
            shot_sparks: None,
            ribbons: None,
            figures: None,
            props: None,
            sheets: None,
            targets: None,
            view: View::default(),
            shown: Shown::Screen,
            is_blurred: false,
            recorded_numbers: None,
            gpu,
        })
    }

    pub fn enable_antialiasing(&mut self, is_enabled: bool) {
        self.menu_effects.enable_antialiasing(is_enabled);
    }

    fn map(&mut self, art: &Art, scene: &Scene, gravity: f32) -> Map {
        let numbers = self.recorded_numbers.take().unwrap_or_else(|| RuntimeNumbers::in_our_order(art));
        let stage = Stage::new(&self.gpu, &mut self.surfaces, art, &numbers, scene);
        report(&stage.not_drawn);
        let placed = Placed::of(scene);
        let looks = scene.particles.iter().map(|particles| &particles.look);
        let sparks = Sparks::new(&self.gpu, &mut self.surfaces, art, looks);
        let mut seeds = 0..;
        let own: Vec<_> = scene.particles.iter().collect();
        let mut swarm =
            Swarm::new(scene, &own, &placed.world, [gravity, self.time], || seeds.next().unwrap_or_default());
        let particles: Vec<_> = own.iter().map(|particles| particles.node).collect();
        swarm.switch(&particles, &placed.shown);
        let (nowhere, unit) = (vec3(0.0, 0.0, 0.0), vec3(1.0, 1.0, 1.0));
        let start = |sprites| BackGround::start(nowhere, unit, sprites, self.last_applied_scale);
        let (at, sprites): (_, Vec<_>) = stage.sprites_of_each_background().into_iter().unzip();
        let backgrounds = sprites.into_iter().map(start).collect();
        Map {
            stage,
            sparks,
            swarm,
            particles,
            moves_to: None,
            was_hidden: false,
            slid: Vec3::ZERO,
            backgrounds,
            nodes_of_the_backgrounds: at,
        }
    }

    pub fn show(&mut self, art: &Art, scene: &Scene, gravity: f32) {
        let mut map = self.map(art, scene, gravity);
        map.backgrounds.iter_mut().for_each(BackGround::come_at_once);
        self.map = Some(map);
        self.next_map = None;
    }

    pub fn show_again(&mut self, art: &Art, scene: &Scene, gravity: f32, nodes_before: &[Option<usize>]) {
        let mut map = self.map(art, scene, gravity);
        if let Some(before) = self.map.take() {
            map.go_on_from(before, nodes_before);
        }
        self.map = Some(map);
    }

    pub fn prepare(&mut self, art: &Art, scene: &Scene, gravity: f32) {
        self.next_map = Some(self.map(art, scene, gravity));
    }

    pub fn change_map_size(&mut self, scale: f32) {
        if std::mem::replace(&mut self.last_applied_scale, scale).to_bits() != scale.to_bits() {
            let maps = self.map.iter_mut().chain(&mut self.next_map);
            maps.flat_map(|map| &mut map.backgrounds).for_each(|own| own.grow_with_the_map(scale));
        }
    }

    pub fn draw_in_the_order_of_picture(&mut self, picture: usize) {
        for (map, is_next) in [(&mut self.map, false), (&mut self.next_map, true)] {
            if let Some(map) = map {
                map.stage.draw_in_the_order_of_picture(PictureOfAMap { picture, is_next });
            }
        }
    }

    pub fn let_the_map_leave(&mut self) {
        self.map.iter_mut().for_each(|map| BackGround::leave_with_the_map(&mut map.backgrounds));
    }

    pub fn change_maps(&mut self) {
        self.map = self.next_map.take();
    }

    pub fn slide(&mut self, to: Option<Vec3>) {
        match (to, &mut self.map) {
            (Some(to), Some(map)) if map.slid != to => {
                map.slid = to;
                map.swarm.slide(to);
            }
            (None, map) => *map = None,
            _ => {}
        }
    }

    pub fn meet_ribbons(&mut self, art: &Art, materials: &[usize]) {
        self.ribbons = Some(Ribbons::new(&self.gpu, &mut self.surfaces, art, materials));
    }

    pub fn meet_screens(&mut self, art: &Art, screens: &[&Board]) {
        let images = screens.iter().flat_map(|board| board.images());
        self.sheets = Some(Sheets::new(&self.gpu, &mut self.surfaces, art, images));
    }

    pub fn lay_over(&mut self, image: Option<&Image>) {
        self.overlay.show(&self.gpu, &self.surfaces.images, image);
    }

    pub fn meet_fighters(&mut self, art: &mut Art, camera_rig: Scene) -> Result<(), Box<dyn Error>> {
        let character = art.character()?;
        let (dropped, presents, shots) = (art.dropped_weapons()?, art.presents()?, art.shots()?);
        let (crown, (_, pictures), wings) = (art.crown()?, art.makes()?, art.wings()?);
        self.meet_players(art, &character);
        let weaponry = Weaponry { dropped, presents, crown, shots, pictures, wings, camera_rig };
        self.meet_weapons(art, &character, weaponry);
        Ok(())
    }

    pub fn meet_players(&mut self, art: &Art, character: &Scene) {
        self.figures = Some(Figures::new(&self.gpu, &mut self.surfaces, art, character));
    }

    pub fn meet_weapons(&mut self, art: &Art, character: &Scene, weaponry: Weaponry) {
        let in_hand = in_hand(character);
        let held = (0..).zip(&in_hand).map(|(weapon, scene)| (Model::Held(weapon), scene.copy_of(0)));
        let dropped = (0..).zip(&weaponry.dropped);
        let dropped = dropped.filter_map(|(weapon, drop)| Some((Model::Dropped(weapon), drop.as_ref()?.copy_of(0))));
        let mut models: Vec<(Model, Scene)> = held
            .chain(dropped)
            .chain((0..).zip(weaponry.presents).map(|(paper, scene)| (Model::Present(paper), scene)))
            .chain([(Model::Crown, weaponry.crown.copy_of(0))])
            .collect();
        let effects = effects(character);
        let mut looks = Vec::new();
        let mut materials = Vec::new();
        for (source, shot) in volleys(&weaponry.shots, &weaponry.pictures) {
            for flight in 0..shot.flights.len() {
                models.extend(shot_part_models(source, shot, flight));
            }
            looks.extend(shot.scene.particles.iter().map(|particles| &particles.look));
            materials.extend(shot.scene.trails.iter().filter_map(|(_, trail)| trail.material));
        }
        for (thing, scene) in things(&weaponry.shots, &weaponry.pictures, &in_hand, &weaponry.wings, &weaponry.dropped)
        {
            models.extend(devices::models(thing, scene));
            looks.extend(scene.particles.iter().map(|particles| &particles.look));
            materials.extend(scene.trails.iter().filter_map(|(_, trail)| trail.material));
            materials.extend(scene.lines.iter().flat_map(|(_, line)| [line.material, line.hurt_material]).flatten());
        }
        let lines = weaponry.dropped.iter().flatten().flat_map(|scene| &scene.lines);
        materials.extend(lines.filter_map(|(_, line)| line.material));
        looks.extend(effects.iter().flat_map(|scene| &scene.particles).map(|particles| &particles.look));
        looks.extend(weaponry.camera_rig.particles.iter().map(|particles| &particles.look));
        let props = Props::new(&self.gpu, &mut self.surfaces, art, &models);
        report(&props.not_drawn);
        self.props = Some(props);
        self.shot_sparks = Some(Sparks::new(&self.gpu, &mut self.surfaces, art, looks));
        self.meet_ribbons(art, &materials);
    }

    pub fn move_maps(&mut self, [leaving, newest]: [Option<MapNow>; 2]) {
        if let (Some(leaving), Some(_)) = (leaving, &self.next_map) {
            self.map = self.map.take().map(|map| Self::move_objects(map, leaving));
        }
        let Some(newest) = newest else { return };
        let is_next = self.next_map.is_some();
        let Some(map) = self.next_map.take().or_else(|| self.map.take()) else { return };
        let map = Self::move_objects(map, newest);
        *(if is_next { &mut self.next_map } else { &mut self.map }) = Some(map);
    }

    fn move_objects(mut map: Map, now: MapNow) -> Map {
        let MapNow { places, before_they_moved, speeds, animated, switched, looks, stand_ins, playing_particles, cues } =
            now;
        for particle in map.stage.switch_materials(&looks) {
            if let Some(emitter) = map.particles.iter().position(|node| *node == particle.node) {
                map.swarm.emitters[emitter].let_emit(particle.emits);
            }
        }
        map.stage.switch_nodes(&switched);
        map.stage.put_copies_in_place_of(&stand_ins);
        let before = (!before_they_moved.is_empty()).then(|| {
            let mut before = places.clone();
            before.extend(before_they_moved);
            before
        });
        let world = map.stage.place_nodes(places, animated);
        let before = before.map(|before| map.stage.placed_with(&before));
        map.swarm.place(&map.particles, before.as_ref().unwrap_or(&world), map.slid);
        for (emitter, node) in map.particles.iter().enumerate() {
            let shows = map.stage.with_all_above(*node).any(|node| stand_ins.contains(&node));
            map.swarm.let_a_stand_in_show(emitter, shows);
            let body = map.stage.with_all_above(*node).find(|node| speeds.contains_key(node));
            map.swarm.emitters[emitter].hang_on(body.and_then(|body| {
                Some(Carrier { at: Vec3::from(world[body].translation) + map.slid, speed: speeds[&body]? })
            }));
        }
        map.swarm.switch(&map.particles, map.stage.shown());
        map.was_hidden |= map.stage.shown().first() == Some(&false);
        for (node, emitter) in map.particles.iter().zip(&mut map.swarm.emitters) {
            if playing_particles.contains(node) {
                emitter.keep_playing();
            }
        }
        for Cued { node, cue } in &cues {
            for (index, own) in map.particles.iter().enumerate() {
                let emitter = &mut map.swarm.emitters[index];
                match cue {
                    Cue::Sprinkle(sprinkle) if own == node => map.swarm.sprinkle(index, sprinkle),
                    Cue::Play if map.stage.is_under(*own, *node) && map.stage.shown()[*own] => emitter.play(),
                    Cue::Stop if map.stage.is_under(*own, *node) => emitter.stop_emitting(),
                    _ => {}
                }
            }
        }
        map.moves_to = before.map(|_| world);
        map
    }

    pub fn step(&mut self, seconds: f32) {
        self.time += seconds;
        let Some(map) = &mut self.map else { return };
        map.backgrounds.iter_mut().for_each(|own| own.late_update(false, seconds));
        map.stage.slide(map.slid, &map.backgrounds);
    }

    pub fn has_cold_particles(&self) -> bool {
        self.map.iter().chain(&self.next_map).flat_map(|map| &map.swarm.emitters).any(Emitter::is_cold)
    }

    /// The engine begins with the particles after the updates, so what a script switches on counts in the same frame. The next
    /// map has its colliders in the physics only for the two frames before it hides.
    pub fn move_the_particles(&mut self, seconds: f32, obstacles: &Obstacles) {
        if let Some(next) = &mut self.next_map {
            next.swarm.warm_up(obstacles);
            next.let_the_particles_follow();
        }
        let Some(map) = &mut self.map else { return };
        let cold = map.particles.iter().zip(&mut map.swarm.emitters).filter(|(_, own)| map.was_hidden && own.is_cold());
        cold.for_each(|(node, emitter)| emitter.warm_up(&obstacles.awake_before(*node)));
        map.swarm.step(seconds, self.time, obstacles);
        map.let_the_particles_follow();
    }

    pub fn paint(&mut self, size: [u32; 2], players: &[Player], loose: &Loose<'_>) -> Recording {
        let mut recording = self.finisher.begin(&self.gpu);
        if self.targets.as_ref().is_none_or(|held| held.scene.size() != size) {
            self.targets = Some(Targets::of(&self.gpu, size, self.output));
        }
        let Some(Targets { scene, depth, screen, finished }) = &self.targets else {
            return recording;
        };
        if let Some(seed) = self.random_seed {
            self.random = UnityRandom::new(seed);
            self.main_effects.start_noise_again();
            self.menu_effects.start_noise_again();
        }
        let noise = loose.noise.unwrap_or_else(|| PictureNoise::drawn(&mut self.random));
        let aspect = size[0] as f32 / size[1] as f32;
        let clip_from_world = turned_over(self.view.clip_from_world(aspect));
        let eye = self.view.distance_of_the_eye();
        self.map.iter_mut().for_each(|map| map.stage.look_from(eye));
        let (gpu, surfaces) = (&self.gpu, &self.surfaces);
        let frame = Frame { clip_from_world, background: wgpu::LoadOp::Clear(BACKGROUND), targets: [scene, depth] };
        {
            let drawing = &mut self.camera.begin((gpu, surfaces), frame, &mut recording);
            let camera = &self.view.camera_matrices();
            self.draw_the_scene(drawing, players, loose, (camera, (clip_from_world, size)));
        }
        if self.shown == Shown::Screen {
            self.main_effects.show_with_profile(usize::from(self.is_blurred));
            self.main_effects.on_render_image(gpu, &mut recording, scene, screen, noise.main_camera);
            if let Some(sheets) = self.sheets.as_ref().filter(|_| !loose.menu.is_empty()) {
                let clip_from_menu = turned_over(View::clip_from_menu(aspect));
                let frame =
                    Frame { clip_from_world: clip_from_menu, background: wgpu::LoadOp::Load, targets: [screen, depth] };
                let mut drawing = self.menu_camera.begin((gpu, surfaces), frame, &mut recording);
                sheets.draw(&mut drawing, &loose.menu, (clip_from_menu, size));
            }
            self.menu_effects.on_render_image(gpu, &mut recording, screen, finished, noise.camera_pause);
        }
        recording
    }

    fn draw_the_scene(
        &self,
        drawing: &mut Drawing<'_>,
        players: &[Player],
        loose: &Loose<'_>,
        (camera, seen_by): (&CameraMatrices, (Mat4, [u32; 2])),
    ) {
        let mut draws = self.ribbons.as_ref().map_or_else(Vec::new, |own| own.draws(drawing, &loose.ribbons, camera));
        draws.extend(self.props.iter().flat_map(|own| own.draws(drawing, &loose.models)));
        draws.extend(self.figures.iter().flat_map(|own| own.draws(drawing, players, camera)));
        if self.draws_particles {
            let (map, seen_from) = (self.map.iter(), (self.view.eye(), camera));
            draws.extend(
                map.flat_map(|map| map.sparks.draws(drawing, map.swarm.emitters.iter().enumerate(), seen_from)),
            );
            let shots = self.shot_sparks.iter();
            draws.extend(shots.flat_map(|own| own.draws(drawing, loose.emitters.iter().copied(), seen_from)));
        }
        let mut things: Vec<_> = draws.into_iter().map(|draw| (draw.data, Thing::Draw(draw))).collect();
        let canvases = loose.sheets.iter().flat_map(|screen| drawn_as_one(screen));
        things.extend(canvases.map(|canvas| (RenderObjectData::of_a_canvas(middle_of(canvas)), Thing::Canvas(canvas))));
        things.sort_by(|(a, _), (b, _)| a.in_the_order_of_drawing(b, self.view.distance_of_the_eye()));
        let mut stage = self.map.as_ref().map(|map| (&map.stage, map.stage.begin(drawing)));
        for (data, thing) in &things {
            if let Some((stage, so_far)) = &mut stage {
                stage.draw_what_comes_before(data, drawing, so_far);
            }
            match (thing, &self.sheets) {
                (Thing::Draw(draw), _) => drawing.draw(draw),
                (Thing::Canvas(canvas), Some(sheets)) => sheets.draw(drawing, canvas, seen_by),
                (Thing::Canvas(_), None) => {}
            }
        }
        if let Some((stage, so_far)) = &mut stage {
            stage.draw_the_rest(drawing, so_far);
        }
    }

    pub fn wait(&mut self) {
        self.finisher.wait();
    }

    pub fn show_in(&mut self, frame: Option<wgpu::SurfaceTexture>, mut recording: Recording) {
        if let Some(frame) = &frame {
            self.turn_over(&view_of(&frame.texture), &mut recording);
        }
        self.finisher.finish(recording, frame);
    }

    pub fn keep_in(&mut self, target: &wgpu::Texture, mut recording: Recording) {
        self.turn_over(&view_of(target), &mut recording);
        self.finisher.finish(recording, None);
        self.finisher.wait();
    }

    fn turn_over(&mut self, target: &wgpu::TextureView, recording: &mut Recording) {
        let Some(Targets { scene, finished, .. }) = &self.targets else { return };
        let shown = match self.shown {
            Shown::Scene => scene,
            Shown::Screen => finished,
        };
        self.menu_effects.turn_over(&self.gpu, recording, shown, target);
        if self.shown == Shown::Screen {
            self.overlay.draw(&self.gpu, recording, target, finished.size());
        }
    }
}
