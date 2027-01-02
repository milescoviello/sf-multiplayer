mod canvas;
mod name_field;
mod photograph;
mod surroundings;
mod trial;
pub mod visit;

use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;

use glam::{Mat4, Vec2, Vec3};
use sf_game::tmp_input_field::KeyEvent;
use sf_game::{Passed, Preferences, TimeManager};
use sf_incontrol::KeyCode;
use sf_level_editor::input::Input;
use sf_level_editor::opening::{Folders, OpenEditor};
use sf_level_editor::scene::{Scene, Thing};
use sf_level_editor::screenshot_handler::scale_texture;
use sf_level_editor::world::{Photograph, Seen};
use sf_maps::UnityRandom;
use sf_maps::assets::{AssetFiles, EditorScene};
use sf_maps::draw::{Art, LineLook};
use sf_physics::math;
use sf_stage::{Frame, PictureNoise};
use sf_world::GameFiles;

use crate::event_system::{Mouse, Scene as _, StandaloneInputModule};
use crate::inputs::Inputs;
use crate::line::Stroke;
use crate::painter::{EditorPicture, Loose, MapNow, Painter, SeenByACamera};
use crate::particles::Obstacles;
use crate::render::SeenInTheLight;
use crate::set_line_positions::{LineRenderer, SetLinePositions};
use crate::view::clip_from_camera;
use crate::without_steam::WithoutSteam;

pub use surroundings::Heard;

use canvas::Canvas;
use photograph::get_pixel_bilinear;
use surroundings::{Surroundings, Undeveloped};
pub use trial::Trial;

pub struct LevelEditor {
    files: AssetFiles,
    open: OpenEditor<Surroundings>,
    canvas: Canvas,
    has_a_new_canvas: bool,
    seen: Seen,
    lines: Vec<(usize, LineLook)>,
    mouse: Vec2,
    gravity: f32,
    game_files: Arc<GameFiles>,
    trial: Option<Trial>,
    standalone_input_module: StandaloneInputModule,
    pub clock: TimeManager,
}

pub struct Moved<'a, I> {
    pub seconds: f32,
    pub unscaled_seconds: f32,
    pub unscaled_time: f32,
    pub input: &'a I,
    pub mouse: &'a Mouse,
    pub keys: &'a [KeyEvent],
}

struct NoHands;

impl Input for NoHands {
    fn key(&self, _: KeyCode) -> bool {
        false
    }

    fn key_down(&self, _: KeyCode) -> bool {
        false
    }

    fn mouse_button(&self, _: i32) -> bool {
        false
    }

    fn mouse_button_down(&self, _: i32) -> bool {
        false
    }

    fn mouse_button_up(&self, _: i32) -> bool {
        false
    }

    fn mouse_position(&self) -> math::Vec3 {
        math::Vec3::ZERO
    }

    fn axis(&self, _: &str) -> f32 {
        0.0
    }
}

type Done = Result<(), Box<dyn Error>>;

impl LevelEditor {
    pub fn open(
        art: &mut Art,
        painter: &mut Painter,
        size: [u32; 2],
        folders: &Folders,
        game_files: Arc<GameFiles>,
        input: &impl Input,
    ) -> Result<Self, Box<dyn Error>> {
        let (scene, files): (EditorScene, AssetFiles) = art.editor_scene()?;
        let screen = size.map(|side| side as i32);
        let surroundings = Surroundings::default();
        let open = OpenEditor::open(&scene, surroundings, screen, folders, (input, &mut WithoutSteam))?;
        let canvas = Canvas::of(art, &files, &scene, &open)?;
        painter.meet_the_editor(art)?;
        let camera_rig = art.camera_rig()?;
        painter.meet_fighters(art, camera_rig)?;
        let gravity = art.gravity()?;
        let has_a_new_canvas = true;
        Ok(Self {
            files,
            open,
            canvas,
            has_a_new_canvas,
            seen: Seen::default(),
            lines: vec![],
            mouse: Vec2::ZERO,
            gravity,
            clock: TimeManager::new(game_files.pack.physics.step_seconds),
            game_files,
            trial: None,
            standalone_input_module: StandaloneInputModule::default(),
        })
    }

    pub fn stretch(&mut self, size: [u32; 2]) {
        self.open.world.screen = size.map(|side| side as i32);
    }

    pub fn fixed_update(&mut self) {
        self.open.fixed_update();
    }

    pub fn update(&mut self, art: &mut Art, moved: &Moved<'_, impl Input>) -> Done {
        let &Moved { seconds, unscaled_seconds, unscaled_time, input, mouse, keys } = moved;
        self.open.world.outside.unscaled_time = unscaled_time;
        self.mouse = mouse.position;
        let clip_from_pause = self.clip_from_pause();
        let eye = self.open.world.eye_of(self.open.pause_camera);
        self.canvas.look_through(clip_from_pause, eye, self.open.world.screen);
        self.canvas.board.begin_a_frame(unscaled_seconds);
        self.canvas.name_field.shift_is_held = input.key(KeyCode::LeftShift) || input.key(KeyCode::RightShift);
        self.canvas.name_field.time = self.clock.time as f32;
        self.canvas.take_the_keys(keys.to_vec(), unscaled_time);
        self.standalone_input_module.process(&mut self.canvas, input, mouse, unscaled_time);
        let done = self.canvas.hand_over_the_name(&mut self.open, input);
        self.open.go_on_after(done);
        for click in self.canvas.take_the_clicks() {
            let done = canvas::do_what_was_clicked(&click, &mut self.canvas, &mut self.open, input);
            self.open.go_on_after(done);
        }
        self.open.update(seconds, input, &mut WithoutSteam);
        self.canvas.go_on_selecting_letters(mouse.position);
        self.canvas.color_the_texts();
        self.canvas.name_field.field.set_text(&self.open.editor.load_save_ui.save_name);
        self.canvas.name_field.late_update();
        self.has_a_new_canvas |= self.canvas.follow(art, &self.files, &self.open)?;
        self.canvas.board.step(Frame { seconds, unscaled_seconds, ..Frame::of(seconds) });
        Ok(())
    }

    pub fn end_of_frame(&mut self) {
        if let Some(mouse) = self.canvas.ray_through(self.mouse) {
            self.canvas.board.repeat_the_clicks_on_bars(mouse);
        }
        self.canvas.board.end_of_frame();
        self.open.end_the_frame();
    }

    pub fn set_the_dice(&mut self, state: [u32; 4]) {
        self.open.world.random = UnityRandom::from_state(state);
        self.trial.iter_mut().for_each(|own| own.set_the_dice(UnityRandom::from_state(state)));
    }

    pub fn set_the_clock(&mut self, ticks: i64) {
        self.open.world.outside.ticks = Some(ticks);
    }

    pub fn write_the_name(&mut self, letters: &str) {
        let field = &mut self.canvas.name_field.field;
        field.set_text(&(field.text.clone() + letters));
    }

    pub fn heard(&mut self) -> Vec<Heard> {
        std::mem::take(&mut self.open.world.outside.heard)
    }

    pub fn show(&mut self, art: &mut Art, painter: &mut Painter) -> Done {
        if std::mem::take(&mut self.has_a_new_canvas) {
            let mut boards = vec![&self.canvas.board];
            boards.extend(self.trial.iter().flat_map(Trial::boards));
            painter.meet_screens(art, &boards);
        }
        for Undeveloped { photograph, prints } in std::mem::take(&mut self.open.world.outside.photographs) {
            self.develop(art, painter, photograph, prints)?;
        }
        self.put_on_the_stage(art, painter, self.open.world.seen())
    }

    fn develop(
        &mut self,
        art: &mut Art,
        painter: &mut Painter,
        photograph: Photograph,
        prints: Vec<(PathBuf, [i32; 2])>,
    ) -> Done {
        let Photograph { seen, eye, half_height, aspect, camera_from_world, offset_of_the_noise, size } = photograph;
        self.put_on_the_stage(art, painter, seen)?;
        let seen = SeenByACamera {
            camera_from_world: Mat4::from_cols_array(&camera_from_world),
            clip_from_camera: clip_from_camera(half_height, aspect),
            light: self.light_at(eye),
            players: vec![],
            loose: Loose { ribbons: self.ribbons(), ..Loose::default() },
            size: size.map(|side| side as u32),
        };
        let pixels = painter.photograph(seen, offset_of_the_noise)?;
        for (path, smaller) in prints {
            let print = scale_texture(size, smaller, |u, v| get_pixel_bilinear(&pixels, size, [u, v]));
            photograph::save(&path, smaller, &print)?;
        }
        Ok(())
    }

    fn put_on_the_stage(&mut self, art: &mut Art, painter: &mut Painter, seen: Seen) -> Done {
        if seen.things != self.seen.things {
            let scene = art.scene_of(&self.files, &seen.placed)?;
            let places: HashMap<_, _> =
                self.seen.things.iter().enumerate().map(|(place, thing)| (*thing, place)).collect();
            let before: Vec<_> = seen.things.iter().map(|thing| places.get(thing).copied()).collect();
            painter.show_again(art, &scene, self.gravity, &before);
            let materials: Vec<_> = scene.lines.iter().filter_map(|(_, look)| look.material).collect();
            painter.meet_ribbons(art, &materials);
            self.lines = scene.lines;
        }
        let as_built = MapNow {
            animated: seen.backgrounds.iter().copied().collect(),
            places: seen.objects.iter().cloned().enumerate().collect(),
            switched: seen.placed.iter().map(|own| own.is_active).enumerate().collect(),
            looks: HashMap::new(),
            stand_ins: HashSet::new(),
            ..MapNow::default()
        };
        let now = match &self.trial {
            Some(trial) => trial.move_the_map(&seen.things, as_built),
            None => as_built,
        };
        painter.move_maps([None, Some(now)]);
        self.seen = seen;
        Ok(())
    }

    fn loose(&self) -> Loose<'_> {
        let mut loose = self.trial.as_ref().map_or_else(Loose::default, Trial::loose);
        loose.ribbons.extend(self.ribbons());
        loose
    }

    pub fn try_out(&mut self, art: &mut Art, passed: &Passed, inputs: &mut Inputs, preferences: &Preferences) -> Done {
        let world = &mut self.open.world;
        if let Some(character) = world.outside.takes_control.take() {
            let of_the_game = (art, &self.files, &self.game_files);
            let mut trial = Trial::begin(character, world, self.clock, of_the_game)?;
            trial.update(passed, inputs, preferences);
            self.trial = Some(trial);
            world.set_active(character, false);
            self.has_a_new_canvas = true;
            return Ok(());
        }
        if let Some(trial) = &mut self.trial {
            trial.step(passed, inputs, preferences);
            if trial.has_ended() {
                self.open.end_the_play_test(&NoHands, &mut WithoutSteam);
            }
        }
        if !self.open.editor.is_playtest_mode {
            self.trial = None;
        }
        Ok(())
    }

    pub fn place_under_the_mouse(&self, from_below: Vec2) -> Vec2 {
        trial::place_under_the_mouse(&self.open.world, from_below)
    }

    pub fn obstacles(&self) -> Obstacles {
        self.trial.as_ref().map_or_else(Obstacles::default, Trial::obstacles)
    }

    pub fn trial(&mut self) -> Option<&mut Trial> {
        self.trial.as_mut()
    }

    fn ribbons(&self) -> Vec<Stroke<'_>> {
        let at = |node: usize| in_glam(self.seen.objects[node].place().position);
        let lines = self.lines.iter().filter(|(node, _)| self.seen.is_shown(*node));
        let strokes = lines.map(|(_, look)| {
            let LineRenderer { positions: points, shared_material: material } =
                SetLinePositions::from(look).update(look.material, false, at);
            let LineLook { corner_vertices, cap_vertices, width, .. } = *look;
            Stroke { material, points, corner_vertices, cap_vertices, width, width_along: &look.width_along }
        });
        strokes.collect()
    }

    pub fn picture(&self, noise: Option<PictureNoise>) -> EditorPicture<'_> {
        let rect = self.open.world.pixels_of_the_main_camera();
        let [clip_from_camera, camera_from_world] = self.sight_of(self.open.main_camera);
        EditorPicture {
            main: SeenByACamera {
                camera_from_world,
                clip_from_camera,
                light: self.light_at(self.open.world.position(self.open.main_camera)),
                players: self.trial.iter().flat_map(Trial::players).collect(),
                loose: self.loose(),
                size: rect.size.map(|side| side.round() as u32),
            },
            from: rect.from.map(|side| side.round() as u32),
            clip_from_canvas: self.clip_from_pause(),
            sheets: self.canvas.board.sheets(None),
            noise,
            is_the_camera_for_photographs_on: self
                .open
                .world
                .is_active_in_hierarchy(self.open.editor.screenshot_camera.camera),
        }
    }

    fn light_at(&self, eye: math::Vec3) -> SeenInTheLight {
        let forward = self.open.world.rotation(self.open.lamp).rotate(math::vec3(0.0, 0.0, 1.0));
        SeenInTheLight { eye: in_glam(eye), toward_the_lamp: -in_glam(forward) }
    }

    fn clip_from_pause(&self) -> Mat4 {
        let [clip_from_camera, camera_from_world] = self.sight_of(self.open.pause_camera);
        clip_from_camera * camera_from_world
    }

    fn sight_of(&self, camera: Thing) -> [Mat4; 2] {
        let world = &self.open.world;
        let clip_from_camera = clip_from_camera(world.camera(camera).half_height, world.aspect_of(camera));
        [clip_from_camera, Mat4::from_cols_array(&world.camera_from_world(camera))]
    }
}

fn in_glam(at: math::Vec3) -> Vec3 {
    Vec3::from_array(at.to_array())
}

pub fn on_the_screen(mouse: Vec2, height: u32) -> Vec2 {
    Vec2::new(mouse.x, height as f32 - mouse.y)
}
