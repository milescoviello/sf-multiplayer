use std::error::Error;
use std::sync::Arc;

use glam::Mat4;
use sf_maps::draw::Art;
use sf_stage::PictureNoise;

use super::{BACKGROUND, Loose, Painter, Targets, turned_over};
use crate::board::Sheet;
use crate::picture;
use crate::post_processing::ScreenEffects;
use crate::render::{DEPTH_FORMAT, Frame, Gpu, Player, Recording, SCENE_FORMAT, SeenInTheLight, Target};

const PHOTOGRAPH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

struct EffectsOfTheMainCamera {
    on_a_part: ScreenEffects,
    from_the_screen: ScreenEffects,
    on_the_whole_screen: ScreenEffects,
}

pub struct EditorEffects {
    main: EffectsOfTheMainCamera,
    pause: ScreenEffects,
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
    pub players: Vec<Player>,
    pub loose: Loose<'a>,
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

impl EffectsOfTheMainCamera {
    /// While it fills only a part of the screen, the effects of the main camera see nothing but that part, and its picture
    /// goes to the next camera in the 8 bits of the window. On the whole screen both share one picture in 16-bit floats.
    fn show(
        &mut self,
        gpu: &Gpu,
        recording: &mut Recording,
        (held, screen): (&EditorTargets, &Target),
        ([x, y], noise): ([u32; 2], PictureNoise),
    ) {
        if held.scene.size() == screen.size() {
            self.on_a_part.count_a_picture();
            self.on_the_whole_screen.on_render_image(gpu, recording, &held.scene, screen, noise.main_camera);
            return;
        }
        self.on_the_whole_screen.count_a_picture();
        self.on_a_part.on_render_image(gpu, recording, &held.scene, &held.on_the_screen, noise.main_camera);
        self.from_the_screen.turn_over(gpu, recording, &held.on_the_screen, &held.taken_back.view);
        let to = wgpu::TexelCopyTextureInfo { origin: wgpu::Origin3d { x, y, z: 0 }, ..screen.texture.as_image_copy() };
        let taken_back = &held.taken_back.texture;
        recording.encoder.copy_texture_to_texture(taken_back.as_image_copy(), to, taken_back.size());
    }
}

impl Painter {
    pub fn meet_the_editor(&mut self, art: &mut Art) -> Result<(), Box<dyn Error>> {
        let [main, pause, photograph] = art.editor_camera_profiles()?;
        let noise = art.dither_images()?;
        self.surfaces.stand_in_the_light(&self.gpu, Some(&art.light_of_the_editor()?));
        let (gpu, images) = (&self.gpu, art.images());
        self.editor_effects = Some(EditorEffects {
            main: EffectsOfTheMainCamera {
                on_the_whole_screen: ScreenEffects::new(gpu, SCENE_FORMAT, std::slice::from_ref(&main), &noise, images),
                on_a_part: ScreenEffects::upright(gpu, self.output, &[main], &noise, images),
                from_the_screen: ScreenEffects::new(gpu, SCENE_FORMAT, &[], &noise, images),
            },
            pause: ScreenEffects::upright(gpu, self.output, &[pause], &noise, images),
            photograph: ScreenEffects::new(gpu, PHOTOGRAPH_FORMAT, &[photograph], &noise, images),
            targets: None,
        });
        Ok(())
    }

    fn draw_what_a_camera_sees(
        &mut self,
        recording: &mut Recording,
        [scene, depth]: [&Target; 2],
        SeenByACamera { camera_from_world, clip_from_camera, light, players, loose, size }: SeenByACamera<'_>,
    ) {
        if let Some(own) = self.surfaces.light() {
            own.see(&mut recording.uploads, light);
        }
        let eye = self.view.distance_of_the_eye();
        self.map.iter_mut().for_each(|map| map.stage.look_from(eye));
        let clip_from_world = turned_over(clip_from_camera * camera_from_world);
        let frame = Frame { clip_from_world, background: wgpu::LoadOp::Clear(BACKGROUND), targets: [scene, depth] };
        let drawing = &mut self.camera.begin((&self.gpu, &self.surfaces), frame, recording);
        self.draw_the_scene(drawing, &players, &loose, (&camera_from_world.into(), (clip_from_world, size)));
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
            effects.main.show(gpu, &mut recording, (held, &targets.screen), (picture.from, noise));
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
