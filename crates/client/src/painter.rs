use std::collections::BTreeSet;

use glam::Affine3A;
use sf_maps::draw::{Art, DroppedWeapon, Scene};

use crate::figure::held_weapons;
use crate::grading::{Grading, Neutral};
use crate::net::MovedObject;
use crate::place::Moved;
use crate::render::{
    DEPTH_FORMAT, Effects, Figures, Frame, Gpu, Look, Player, Props, SCENE_FORMAT, Sparks, Stage, Surfaces,
};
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

pub struct Painter {
    pub gpu: Gpu,
    surfaces: Surfaces,
    effects: Effects,
    stage: Option<Stage>,
    sparks: Option<Sparks>,
    figures: Option<Figures>,
    props: Option<Props>,
    targets: Option<[wgpu::Texture; 2]>,
    pub view: View,
    pub with_effects: bool,
}

impl Painter {
    pub fn new(gpu: Gpu, output: wgpu::TextureFormat) -> Self {
        let surfaces = Surfaces::new(&gpu);
        Self {
            surfaces,
            effects: Effects::new(&gpu, output, GAME_LOOK, None),
            stage: None,
            sparks: None,
            figures: None,
            props: None,
            targets: None,
            view: View::default(),
            with_effects: true,
            gpu,
        }
    }

    pub fn show(&mut self, art: &Art, scene: &Scene, gravity: f32) {
        let stage = Stage::new(&self.gpu, &mut self.surfaces, art, scene);
        report(&stage.not_drawn);
        self.stage = Some(stage);
        self.sparks = Some(Sparks::new(&self.gpu, &mut self.surfaces, art, scene, gravity));
    }

    pub fn meet_players(&mut self, art: &Art, character: &Scene) {
        self.figures = Some(Figures::new(&self.gpu, &mut self.surfaces, art, character));
    }

    pub fn meet_weapons(&mut self, art: &Art, character: &Scene, dropped: Vec<Option<DroppedWeapon>>, present: Scene) {
        let held =
            (0..).zip(held_weapons(character)).map(|(weapon, node)| (Model::Held(weapon), character.copy_of(node)));
        let dropped = (0..).zip(dropped).filter_map(|(weapon, drop)| Some((Model::Dropped(weapon), drop?.scene)));
        let models: Vec<(Model, Scene)> = held.chain(dropped).chain([(Model::Present, present)]).collect();
        let props = Props::new(&self.gpu, &mut self.surfaces, art, &models);
        report(&props.not_drawn);
        self.props = Some(props);
    }

    pub fn move_objects(&mut self, objects: &[MovedObject]) {
        if let Some(stage) = &mut self.stage {
            let moved = objects.iter().map(|object| (object.index, Moved { position: object.position, up: object.up }));
            stage.move_objects(&self.gpu, moved);
        }
    }

    pub fn step(&mut self, seconds: f32) {
        if let Some(sparks) = &mut self.sparks {
            sparks.step(seconds);
        }
    }

    pub fn paint(
        &mut self,
        target: &wgpu::TextureView,
        size: [u32; 2],
        players: &[Player],
        loose: impl IntoIterator<Item = (Model, Affine3A)>,
    ) {
        let Some(stage) = &self.stage else { return };
        if self.targets.as_ref().is_none_or(|[color, _]| [color.width(), color.height()] != size) {
            self.targets = Some([self.gpu.target(size, SCENE_FORMAT), self.gpu.target(size, DEPTH_FORMAT)]);
        }
        let Some([color, depth]) = &self.targets else { return };
        let clip_from_world = self.view.clip_from_world(size[0] as f32 / size[1] as f32);
        let mut encoder = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let (gpu, surfaces, figures) = (&self.gpu, &self.surfaces, &self.figures);
        let frame = Frame { clip_from_world, background: BACKGROUND, targets: [color, depth] };
        let (sparks, props) = (&self.sparks, &self.props);
        let players: Vec<_> = figures.iter().flat_map(|figures| players.iter().map(|one| figures.pose(one))).collect();
        let held = players.iter().filter_map(|player| player.held.as_ref());
        let weapons = held.map(|held| (Model::Held(held.weapon), held.place)).chain(loose);
        stage.draw(gpu, surfaces, frame, &mut encoder, |pass| {
            if let Some(props) = props {
                props.draw(gpu, surfaces, pass, weapons);
            }
            if let Some(sparks) = sparks {
                sparks.draw(gpu, surfaces, pass);
            }
            if let Some(figures) = figures {
                figures.draw(gpu, surfaces, pass, &players);
            }
        });
        if self.with_effects {
            self.effects.apply(&self.gpu, &mut encoder, color, [0.0; 2], target);
        } else {
            self.effects.copy(&self.gpu, &mut encoder, color, target);
        }
        self.gpu.queue.submit([encoder.finish()]);
    }
}
