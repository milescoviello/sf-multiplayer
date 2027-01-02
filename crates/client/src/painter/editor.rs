use std::error::Error;
use std::sync::Arc;

use glam::Mat4;
use sf_maps::draw::Art;
use sf_stage::PictureNoise;

use super::{BACKGROUND, Loose, Painter, Targets, turned_over};
use crate::board::Sheet;
use crate::line::Stroke;
use crate::picture;
use crate::post_processing::ScreenEffects;
use crate::render::{DEPTH_FORMAT, Frame, Recording, SCENE_FORMAT, SeenInTheLight, Target};

const PHOTOGRAPH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

pub struct EditorEffects {
    main: ScreenEffects,
    pause: ScreenEffects,
    from_the_screen: ScreenEffects,
    photograph: ScreenEffects,
    targets: Option<EditorTargets>,
}

struct EditorTargets {
    scene: Target,
    depth: Target,
    on_the_screen: Target,
    taken_back: Target,
    finished: Target,
}

pub struct SeenByACamera<'a> {
    pub camera_from_world: Mat4,
    pub clip_from_camera: Mat4,
    pub light: SeenInTheLight,
    pub ribbons: Vec<Stroke<'a>>,
    pub size: [u32; 2],
}

pub struct EditorPicture<'a> {
    pub main: SeenByACamera<'a>,
    pub from: [u32; 2],
    pub clip_from_canvas: Mat4,
    pub sheets: Arc<[Sheet]>,
    pub noise: Option<PictureNoise>,
    pub is_the_camera_for_photographs_on: bool,
}

impl Painter {
    pub fn meet_the_editor(&mut self, art: &mut Art) -> Result<(), Box<dyn Error>> {
        let [main, pause, photograph] = art.editor_camera_profiles()?;
        let noise = art.dither_images()?;
        self.surfaces.stand_in_the_light(&self.gpu, Some(&art.light_of_the_editor()?));
        self.editor_effects = Some(EditorEffects {
            main: ScreenEffects::upright(&self.gpu, self.output, &[main], &noise, art.images()),
            pause: ScreenEffects::upright(&self.gpu, self.output, &[pause], &noise, art.images()),
            from_the_screen: ScreenEffects::new(&self.gpu, SCENE_FORMAT, &[], &noise, art.images()),
            photograph: ScreenEffects::new(&self.gpu, PHOTOGRAPH_FORMAT, &[photograph], &noise, art.images()),
            targets: None,
        });
        Ok(())
    }

    fn draw_what_a_camera_sees(
        &mut self,
        recording: &mut Recording,
        [scene, depth]: [&Target; 2],
        SeenByACamera { camera_from_world, clip_from_camera, light, ribbons, size }: SeenByACamera<'_>,
    ) {
        if let Some(own) = self.surfaces.light() {
            own.see(&mut recording.uploads, light);
        }
        let eye = self.view.distance_of_the_eye();
        self.map.iter_mut().for_each(|map| map.stage.look_from(eye));
        let clip_from_world = turned_over(clip_from_camera * camera_from_world);
        let frame = Frame { clip_from_world, background: wgpu::LoadOp::Clear(BACKGROUND), targets: [scene, depth] };
        let drawing = &mut self.camera.begin((&self.gpu, &self.surfaces), frame, recording);
        let loose = Loose { ribbons, ..Loose::default() };
        self.draw_the_scene(drawing, &[], &loose, (&camera_from_world.into(), (clip_from_world, size)));
    }

    pub fn photograph(
        &mut self,
        seen: SeenByACamera<'_>,
        offset_of_the_noise: [f32; 2],
    ) -> Result<Vec<u8>, Box<dyn Error>> {
        let mut effects = self.editor_effects.take().ok_or("only the level editor takes photographs")?;
        let gpu = self.gpu.clone();
        let target = |format| Target::new(&gpu, seen.size, format);
        let [scene, depth] = [SCENE_FORMAT, DEPTH_FORMAT].map(target);
        let [developed, upright] = [PHOTOGRAPH_FORMAT; 2].map(target);
        let mut recording = self.finisher.begin(&gpu);
        self.draw_what_a_camera_sees(&mut recording, [&scene, &depth], seen);
        effects.photograph.on_render_image(&gpu, &mut recording, &scene, &developed, offset_of_the_noise);
        effects.photograph.turn_over(&gpu, &mut recording, &developed, &upright.view);
        self.finisher.finish(recording, None);
        self.finisher.wait();
        self.editor_effects = Some(effects);
        picture::pixels(&gpu, &upright.texture)
    }

    /// The main camera fills a part of the screen only, and its effects see nothing but that part.
    pub fn paint_the_editor(&mut self, size: [u32; 2], picture: EditorPicture<'_>) -> Recording {
        let mut recording = self.finisher.begin(&self.gpu);
        let Some(mut effects) = self.editor_effects.take() else { return recording };
        if self.targets.as_ref().is_none_or(|held| held.scene.size() != size) {
            self.targets = Some(Targets::of(&self.gpu, size, self.output));
        }
        if picture.is_the_camera_for_photographs_on {
            effects.photograph.count_a_picture();
        }
        let part = picture.main.size;
        let gpu = &self.gpu.clone();
        if effects.targets.as_ref().is_none_or(|held| held.scene.size() != part) {
            effects.targets = Some(EditorTargets {
                scene: Target::new(gpu, part, SCENE_FORMAT),
                depth: Target::new(gpu, part, DEPTH_FORMAT),
                on_the_screen: Target::new(gpu, part, self.output),
                taken_back: Target::new(gpu, part, SCENE_FORMAT),
                finished: Target::new(gpu, size, self.output),
            });
        }
        let noise = picture.noise.unwrap_or_else(|| PictureNoise::drawn(&mut self.random));
        if let Some(held) = &effects.targets {
            self.draw_what_a_camera_sees(&mut recording, [&held.scene, &held.depth], picture.main);
        }
        if let (Some(held), Some(targets)) = (&effects.targets, &self.targets) {
            effects.main.on_render_image(gpu, &mut recording, &held.scene, &held.on_the_screen, noise.main_camera);
            effects.from_the_screen.turn_over(gpu, &mut recording, &held.on_the_screen, &held.taken_back.view);
            let [x, y] = picture.from;
            let to = wgpu::TexelCopyTextureInfo {
                origin: wgpu::Origin3d { x, y, z: 0 },
                ..targets.screen.texture.as_image_copy()
            };
            let taken_back = &held.taken_back.texture;
            recording.encoder.copy_texture_to_texture(taken_back.as_image_copy(), to, taken_back.size());
            let clip_from_canvas = turned_over(picture.clip_from_canvas);
            let frame = Frame {
                clip_from_world: clip_from_canvas,
                background: wgpu::LoadOp::Load,
                targets: [&targets.screen, &targets.depth],
            };
            if let Some(sheets) = &self.sheets {
                let mut drawing = self.menu_camera.begin((gpu, &self.surfaces), frame, &mut recording);
                sheets.draw(&mut drawing, &picture.sheets, (clip_from_canvas, size));
            }
            let (screen, finished) = (&targets.screen, &targets.finished);
            effects.pause.on_render_image(gpu, &mut recording, screen, &held.finished, noise.camera_pause);
            effects.pause.turn_over(gpu, &mut recording, &held.finished, &finished.view);
        }
        self.editor_effects = Some(effects);
        recording
    }
}
