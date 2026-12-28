use std::collections::BTreeSet;

use glam::{Affine3A, Vec3};
use sf_maps::draw::{Art, DroppedWeapon, Image, Pictures, Scene, Shot};

use crate::board::{Board, Sheet};
use crate::devices::{self, things};
use crate::figure::{Outline, in_hand};
use crate::gestures::effects;
use crate::grading::{Grading, Neutral};
use crate::net::MovedObject;
use crate::particles::Emitter;
use crate::place::{Moved, Placed};
use crate::render::{
    Camera, DEPTH_FORMAT, Effects, Figures, Frame, Gpu, Look, Player, Props, Ribbons, SCENE_FORMAT, Sheets, Sparks,
    Stage, Surfaces,
};
use crate::shots::volleys;
use crate::swarm::Swarm;
use crate::view::View;
use crate::weapons::Model;

const BACKGROUND: wgpu::Color = wgpu::Color { r: 0.184_313_73, g: 0.184_313_73, b: 0.184_313_73, a: 0.0 };

pub const GAME_LOOK: Look = Look {
    bloom_intensity: 0.1,
    bloom_threshold: 1.233_286_4,
    bloom_radius: 6.0,
    exposure_stops: 0.5,
    grading: Grading {
        tonemapping: Neutral {
            black_in: 0.02,
            white_in: 10.0,
            black_out: 0.03,
            white_out: 10.0,
            white_level: 5.3,
            white_clip: 10.0,
        },
        saturation: 1.0,
        contrast: 1.45,
    },
};

fn report(not_drawn: &BTreeSet<String>) {
    for missing in not_drawn {
        eprintln!("not drawn yet: {missing}");
    }
}

#[derive(Default)]
pub struct Loose<'a> {
    pub models: Vec<(Model, Affine3A)>,
    pub emitters: Vec<(usize, &'a Emitter)>,
    pub ribbons: Vec<(usize, Outline)>,
    pub sheets: Vec<Sheet>,
    pub hide_world: bool,
}

struct Map {
    stage: Stage,
    sparks: Sparks,
    swarm: Swarm,
    slid: Vec3,
    background: f32,
    leaves: bool,
}

pub struct Weaponry {
    pub dropped: Vec<Option<DroppedWeapon>>,
    pub present: Scene,
    pub crown: Scene,
    pub shots: Vec<Option<Shot>>,
    pub pictures: Pictures,
}

pub struct Painter {
    pub gpu: Gpu,
    surfaces: Surfaces,
    effects: Effects,
    camera: Camera,
    map: Option<Map>,
    next_map: Option<Map>,
    shot_sparks: Option<Sparks>,
    ribbons: Option<Ribbons>,
    figures: Option<Figures>,
    props: Option<Props>,
    sheets: Option<Sheets>,
    targets: Option<[wgpu::Texture; 2]>,
    pub view: View,
    pub with_effects: bool,
}

impl Painter {
    pub fn new(gpu: Gpu, output: wgpu::TextureFormat, noise: &[Image], random_seed: Option<i32>) -> Self {
        let surfaces = Surfaces::new(&gpu);
        Self {
            camera: Camera::new(&gpu, &surfaces),
            surfaces,
            effects: Effects::new(&gpu, output, GAME_LOOK, noise, random_seed),
            map: None,
            next_map: None,
            shot_sparks: None,
            ribbons: None,
            figures: None,
            props: None,
            sheets: None,
            targets: None,
            view: View::default(),
            with_effects: true,
            gpu,
        }
    }

    fn map(&mut self, art: &Art, scene: &Scene, gravity: f32) -> Map {
        let stage = Stage::new(&self.gpu, &mut self.surfaces, art, scene);
        report(&stage.not_drawn);
        let placed = Placed::of(scene);
        let shown: Vec<_> = scene.particles.iter().filter(|particles| placed.shown[particles.node]).collect();
        let looks = shown.iter().map(|particles| &particles.look);
        let sparks = Sparks::new(&self.gpu, &mut self.surfaces, art, looks);
        let mut seeds = 0..;
        let swarm = Swarm::new(scene, &shown, &placed.world, gravity, || seeds.next().unwrap_or_default());
        Map { stage, sparks, swarm, slid: Vec3::ZERO, background: 1.0, leaves: false }
    }

    pub fn show(&mut self, art: &Art, scene: &Scene, gravity: f32) {
        self.map = Some(self.map(art, scene, gravity));
        self.next_map = None;
    }

    pub fn prepare(&mut self, art: &Art, scene: &Scene, gravity: f32) {
        let next = self.map(art, scene, gravity);
        self.next_map = Some(Map { background: 0.0, ..next });
        self.map.iter_mut().for_each(|map| map.leaves = true);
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

    pub fn meet_screens(&mut self, art: &Art, screens: &[&Board]) {
        let images = screens.iter().flat_map(|board| board.images());
        self.sheets = Some(Sheets::new(&self.gpu, &mut self.surfaces, art, images));
    }

    pub fn meet_players(&mut self, art: &Art, character: &Scene) {
        self.figures = Some(Figures::new(&self.gpu, &mut self.surfaces, art, character));
    }

    pub fn meet_weapons(&mut self, art: &Art, character: &Scene, weaponry: Weaponry) {
        let in_hand = in_hand(character);
        let held = (0..).zip(&in_hand).map(|(weapon, scene)| (Model::Held(weapon), scene.copy_of(0)));
        let dropped = weaponry.dropped.into_iter();
        let dropped = (0..).zip(dropped).filter_map(|(weapon, drop)| Some((Model::Dropped(weapon), drop?.scene)));
        let mut models: Vec<(Model, Scene)> = held
            .chain(dropped)
            .chain([(Model::Present, weaponry.present), (Model::Crown, weaponry.crown.copy_of(0))])
            .collect();
        let effects = effects(character);
        let mut looks = Vec::new();
        let mut materials = Vec::new();
        for (source, shot) in volleys(&weaponry.shots, &weaponry.pictures) {
            let bullets = (0..).zip(&shot.flights);
            models.extend(
                bullets.map(|(flight, bullet)| (Model::Shot { source, flight }, shot.scene.copy_of(bullet.node))),
            );
            looks.extend(shot.scene.particles.iter().map(|particles| &particles.look));
            materials.extend(shot.scene.trails.iter().filter_map(|(_, trail)| trail.material));
        }
        for (thing, scene) in things(&weaponry.shots, &weaponry.pictures, &in_hand) {
            models.extend(devices::models(thing, scene));
            looks.extend(scene.particles.iter().map(|particles| &particles.look));
            materials.extend(scene.trails.iter().filter_map(|(_, trail)| trail.material));
            materials.extend(scene.lines.iter().flat_map(|(_, line)| [line.material, line.hurt_material]).flatten());
        }
        looks.extend(effects.iter().flat_map(|scene| &scene.particles).map(|particles| &particles.look));
        let props = Props::new(&self.gpu, &mut self.surfaces, art, &models);
        report(&props.not_drawn);
        self.props = Some(props);
        self.shot_sparks = Some(Sparks::new(&self.gpu, &mut self.surfaces, art, looks));
        self.ribbons = Some(Ribbons::new(&self.gpu, &mut self.surfaces, art, &materials));
    }

    pub fn move_objects(&mut self, objects: &[MovedObject]) -> Option<Vec<Affine3A>> {
        let moved = objects.iter().map(|object| (object.index, Moved { position: object.position, up: object.up }));
        let map = self.next_map.as_mut().or(self.map.as_mut());
        map.map(|map| map.stage.move_objects(&self.gpu, moved))
    }

    pub fn step(&mut self, seconds: f32) {
        const FADES_PER_SECOND: f32 = 3.0;
        const LONGEST_STEP: f32 = 0.02;
        let Some(map) = &mut self.map else { return };
        map.swarm.step(seconds);
        let wanted = if map.leaves { 0.0 } else { 1.0 };
        map.background += (wanted - map.background) * seconds.min(LONGEST_STEP) * FADES_PER_SECOND;
        map.stage.slide(&self.gpu, map.slid, map.background);
    }

    pub fn paint(&mut self, target: &wgpu::TextureView, size: [u32; 2], players: &[Player], loose: Loose<'_>) {
        if self.targets.as_ref().is_none_or(|[color, _]| [color.width(), color.height()] != size) {
            self.targets = Some([self.gpu.target(size, SCENE_FORMAT), self.gpu.target(size, DEPTH_FORMAT)]);
        }
        let Some([color, depth]) = &self.targets else { return };
        let clip_from_world = self.view.clip_from_world(size[0] as f32 / size[1] as f32);
        let mut encoder = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let (gpu, surfaces, figures) = (&self.gpu, &self.surfaces, &self.figures);
        let frame = Frame { clip_from_world, background: BACKGROUND, targets: [color, depth] };
        let (props, shot_sparks, ribbons, sheets) = (&self.props, &self.shot_sparks, &self.ribbons, &self.sheets);
        let players: Vec<_> = figures.iter().flat_map(|figures| players.iter().map(|one| figures.pose(one))).collect();
        {
            let mut pass = self.camera.begin(gpu, frame, &mut encoder);
            let pass = &mut pass;
            if !loose.hide_world {
                if let Some(map) = &self.map {
                    map.stage.draw(surfaces, pass);
                }
                if let Some(props) = props {
                    props.draw(gpu, surfaces, pass, loose.models);
                }
                if let Some(ribbons) = ribbons {
                    ribbons.draw(gpu, surfaces, pass, loose.ribbons);
                }
                if let Some(Map { sparks, swarm, .. }) = &self.map {
                    sparks.draw(gpu, surfaces, pass, swarm.emitters.iter().enumerate());
                }
                if let Some(sparks) = shot_sparks {
                    sparks.draw(gpu, surfaces, pass, loose.emitters);
                }
                if let Some(figures) = figures {
                    figures.draw(gpu, surfaces, pass, &players);
                }
            }
            if let Some(sheets) = sheets {
                sheets.draw(gpu, surfaces, pass, &loose.sheets);
            }
        }
        if self.with_effects && !loose.hide_world {
            self.effects.apply(&self.gpu, &mut encoder, color, target);
        } else {
            self.effects.copy(&self.gpu, &mut encoder, color, target);
        }
        self.gpu.queue.submit([encoder.finish()]);
    }
}
