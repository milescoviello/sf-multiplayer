use std::collections::HashMap;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::Arc;

use glam::Vec2;
use sf_game::{Passed, Preferences};
use sf_incontrol::KeyCode;
use sf_level_editor::input::Input;
use sf_level_editor::opening::Folders;
use sf_level_editor::scene::{Scene as _, Thing};
use sf_maps::UnityRandom;
use sf_maps::draw::Art;
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_stage::PictureNoise;
use sf_world::GameFiles;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;

use super::{LevelEditor, Moved, Trial, on_the_screen};
use crate::event_system::Mouse;
use crate::inputs::Inputs;
use crate::picture;
use crate::pictures::{PictureWindow, SIZE};
use crate::unity_input::key_named;

const SECONDS_OF_A_FRAME: f32 = 1.0 / 60.0;
const TICKS_WHEN_THE_RECORDER_OPENS_THE_EDITOR: i64 = 636_503_616_000_000_000;
const CAMERAS: usize = 3;
const TURNS_OF_THE_WHEEL_IN_ITS_AXIS: f32 = 10.0;

type Read<T> = Result<T, Box<dyn Error>>;

#[derive(Default)]
struct RecordedFrame {
    fixed_steps: usize,
    unscaled_seconds: f32,
    unscaled_time: f32,
    random_at_its_end: [u32; 4],
}

pub struct Visit {
    size: [u32; 2],
    turned: Vec<(usize, bool, String)>,
    mouse: Vec<(usize, Vec2)>,
    wheel: HashMap<usize, f32>,
    typed: Vec<(usize, String)>,
    pictures: Vec<usize>,
    frames: Vec<RecordedFrame>,
    clock: Option<[f64; 2]>,
    now: usize,
}

fn word<T: FromStr>(words: &[&str], place: usize) -> Read<T>
where
    T::Err: Error + 'static,
{
    Ok(words.get(place).ok_or_else(|| format!("too short: {}", words.join(" ")))?.parse()?)
}

impl Visit {
    pub fn read(lines: &str, steps: &str) -> Read<Self> {
        let mut own = Self {
            size: SIZE,
            turned: vec![],
            mouse: vec![],
            wheel: HashMap::new(),
            typed: vec![],
            pictures: vec![],
            frames: vec![],
            clock: None,
            now: 0,
        };
        for line in lines.lines() {
            let words: Vec<&str> = line.split(' ').collect();
            match words[0] {
                "press" | "release" => {
                    own.turned.push((word(&words, 1)?, words[0] == "press", word(&words, 2)?));
                }
                "mouse" => own.mouse.push((word(&words, 1)?, Vec2::new(word(&words, 2)?, word(&words, 3)?))),
                "wheel" => *own.wheel.entry(word(&words, 1)?).or_default() += word::<f32>(&words, 2)?,
                "type" => own.typed.push((word(&words, 1)?, word(&words, 2)?)),
                "pictures" => own.pictures = words[1..].iter().map(|frame| frame.parse()).collect::<Result<_, _>>()?,
                "size" => own.size = [word(&words, 1)?, word(&words, 2)?],
                "editor" | "steps" => {}
                other => return Err(format!("a visit has no {other}").into()),
            }
        }
        let mut frame = RecordedFrame::default();
        for line in steps.lines() {
            let words: Vec<&str> = line.split(' ').collect();
            match words[0] {
                "step" => frame.fixed_steps += 1,
                "clock" => {
                    let bits = |place: usize| -> Read<f64> {
                        Ok(f64::from_bits(u64::from_str_radix(&word::<String>(&words, place)?, 16)?))
                    };
                    own.clock = Some([bits(1)?, bits(2)?]);
                }
                "frame" => {
                    let bits = |place: usize| -> Read<f32> {
                        Ok(f32::from_bits(u32::from_str_radix(
                            words.get(place).ok_or("a frame without its time")?,
                            16,
                        )?))
                    };
                    (frame.unscaled_seconds, frame.unscaled_time) = (bits(3)?, bits(4)?);
                }
                "unscaled" => {
                    let time = u64::from_str_radix(&word::<String>(&words, 1)?, 16)?;
                    frame.unscaled_time = f64::from_bits(time) as f32;
                }
                "random" => {
                    for (place, part) in frame.random_at_its_end.iter_mut().enumerate() {
                        *part = word::<i32>(&words, place + 1)? as u32;
                    }
                    own.frames.push(std::mem::take(&mut frame));
                }
                _ => {}
            }
        }
        Ok(own)
    }

    fn is_turned(&self, name: &str, down: bool) -> bool {
        self.turned.iter().any(|(frame, is_down, key)| *frame == self.now && *is_down == down && key == name)
    }

    fn turned_now(&self) -> impl Iterator<Item = (&str, bool)> {
        self.turned.iter().filter(|(frame, ..)| *frame == self.now).map(|(_, is_down, key)| (key.as_str(), *is_down))
    }

    fn is_held(&self, name: &str) -> bool {
        let before = self.turned.iter().filter(|(frame, _, key)| *frame <= self.now && key == name);
        before.max_by_key(|(frame, ..)| *frame).is_some_and(|(_, is_down, _)| *is_down)
    }

    fn at(&self) -> Vec2 {
        self.mouse.iter().rfind(|(frame, _)| *frame <= self.now).map_or(Vec2::ZERO, |(_, at)| *at)
    }

    fn mouse(&self) -> Mouse {
        let turned = |down: bool| [0, 1, 2].map(|button| self.is_turned(&format!("Mouse{button}"), down));
        let scrolled = self.wheel.get(&self.now).copied().unwrap_or_default() * TURNS_OF_THE_WHEEL_IN_ITS_AXIS;
        Mouse {
            position: on_the_screen(self.at(), self.size[1]),
            scroll_delta: Vec2::new(0.0, scrolled),
            went_down: turned(true),
            went_up: turned(false),
        }
    }
}

impl Input for Visit {
    fn key(&self, key: KeyCode) -> bool {
        self.is_held(&format!("{key:?}"))
    }

    fn key_down(&self, key: KeyCode) -> bool {
        self.is_turned(&format!("{key:?}"), true)
    }

    fn mouse_button(&self, button: i32) -> bool {
        self.is_held(&format!("Mouse{button}"))
    }

    fn mouse_button_down(&self, button: i32) -> bool {
        self.is_turned(&format!("Mouse{button}"), true)
    }

    fn mouse_button_up(&self, button: i32) -> bool {
        self.is_turned(&format!("Mouse{button}"), false)
    }

    fn mouse_position(&self) -> Vec3 {
        let at = self.at();
        vec3(at.x, at.y, 0.0)
    }

    fn axis(&self, name: &str) -> f32 {
        self.wheel.get(&self.now).copied().filter(|_| name == "Mouse ScrollWheel").unwrap_or_default()
    }
}

fn noise_of_the_cameras(random_at_the_end: [u32; 4]) -> PictureNoise {
    let mut random = UnityRandom::from_state(random_at_the_end);
    (0..2 * CAMERAS).for_each(|_| random.step_back());
    let mut offset = || [random.value(), random.value()];
    let screenshot_camera = offset();
    PictureNoise { screenshot_camera, main_camera: offset(), camera_pause: offset() }
}

fn line_of(path: &str, is_active: bool, position: [f32; 3], turn: Quat, scale: [f32; 3]) -> String {
    let bits = |parts: &[f32]| parts.iter().map(|part| format!("{:08x}", part.to_bits())).collect::<Vec<_>>().join(" ");
    let (place, turn, scale) = (bits(&position), bits(&[turn.x, turn.y, turn.z, turn.w]), bits(&scale));
    format!("{path}\t{}\t{place}\t{turn}\t{scale}\n", u8::from(is_active))
}

fn note(editor: &LevelEditor, thing: Thing, path: &str, lines: &mut Vec<String>) {
    let world = &editor.open.world;
    let object = world.object(thing);
    let (Transform { rotation, position }, on_the_canvas) = (object.place(), editor.canvas.place_of(thing));
    let position = on_the_canvas.map_or(position.to_array(), |(place, _)| place.to_array());
    let is_active = on_the_canvas.map_or(world.is_on(thing), |(_, is_on)| is_on);
    lines.push(line_of(path, is_active, position, rotation, object.scale().to_array()));
    for (place, below) in world.children(thing).into_iter().enumerate() {
        note(editor, below, &format!("{path}/{place} {}", world.name(below)), lines);
    }
}

fn notes_of(editor: &LevelEditor) -> String {
    let mut lines = vec![];
    for root in editor.open.world.roots() {
        note(editor, root, &editor.open.world.name(root), &mut lines);
    }
    for (limb, own) in editor.trial.iter().flat_map(Trial::limbs) {
        let Transform { position, rotation } = own.place();
        let path = format!("Character(Clone)/0 Rigidbodies/{limb}");
        lines.push(line_of(&path, true, position.to_array(), rotation, own.scale().to_array()));
    }
    lines.concat()
}

struct Guide {
    art: Art,
    visit: Visit,
    folder: PathBuf,
    game_files: Arc<GameFiles>,
    inputs: Inputs,
    open: Option<(PictureWindow, LevelEditor)>,
    result: Read<()>,
}

pub fn replay(game_data: &Path, play: &Path, folder: PathBuf) -> Read<()> {
    std::fs::create_dir_all(&folder)?;
    let [lines, steps] = ["play", "steps"].map(|kind| std::fs::read_to_string(play.with_extension(kind)));
    let visit = Visit::read(&lines?, &steps?)?;
    let game_files = Arc::new(GameFiles::read(game_data)?);
    let inputs = Inputs::without_pads();
    let mut guide = Guide { art: Art::open(game_data)?, visit, folder, game_files, inputs, open: None, result: Ok(()) };
    EventLoop::new()?.run_app(&mut guide)?;
    guide.result
}

impl Guide {
    fn open(&mut self, events: &ActiveEventLoop) -> Read<()> {
        let mut window = PictureWindow::open(events, &mut self.art, self.visit.size)?;
        window.painter.draws_particles = true;
        let levels = self.folder.join("levels");
        let folders = Folders { of_the_player: levels.clone(), of_the_workshop: levels.join("workshop") };
        if levels.exists() {
            std::fs::remove_dir_all(&levels)?;
        }
        std::fs::create_dir_all(levels.join("CustomLevels"))?;
        self.visit.now = 1;
        let size = self.visit.size;
        let game_files = Arc::clone(&self.game_files);
        let editor = LevelEditor::open(&mut self.art, &mut window.painter, size, &folders, game_files, &self.visit)?;
        self.open = Some((window, editor));
        Ok(())
    }

    fn next(&mut self) -> Read<bool> {
        let (Some((window, editor)), Some(frame)) = (&mut self.open, self.visit.frames.get(self.visit.now - 1)) else {
            return Ok(false);
        };
        if let Some(before) = self.visit.now.checked_sub(2) {
            editor.set_the_dice(self.visit.frames[before].random_at_its_end);
        }
        if let Some(times) = self.visit.clock.take() {
            editor.clock = editor.clock.at(times);
        }
        editor.clock.pass(SECONDS_OF_A_FRAME, frame.unscaled_seconds);
        while editor.clock.step_fixed_time(1.0) {}
        editor.set_the_clock(TICKS_WHEN_THE_RECORDER_OPENS_THE_EDITOR + self.visit.now as i64);
        (0..frame.fixed_steps).for_each(|_| editor.fixed_update());
        let moved = Moved {
            seconds: SECONDS_OF_A_FRAME,
            unscaled_seconds: frame.unscaled_seconds,
            unscaled_time: frame.unscaled_time,
            input: &self.visit,
            mouse: &self.visit.mouse(),
            keys: &[],
        };
        for (_, letters) in self.visit.typed.iter().filter(|(frame, _)| *frame == self.visit.now) {
            editor.write_the_name(letters);
        }
        editor.update(&mut self.art, &moved)?;
        for (name, is_down) in self.visit.turned_now() {
            let key = key_named(name).ok_or_else(|| format!("no key is called {name}"))?;
            self.inputs.unity.change(key, is_down);
        }
        self.inputs.begin_a_frame(SECONDS_OF_A_FRAME);
        self.inputs.under_the_mouse = editor.place_under_the_mouse(self.visit.at());
        let passed = Passed {
            seconds: SECONDS_OF_A_FRAME,
            unscaled_seconds: frame.unscaled_seconds,
            realtime_seconds: SECONDS_OF_A_FRAME,
            pause_time: 1.0,
        };
        editor.try_out(&mut self.art, &passed, &mut self.inputs, &Preferences::default())?;
        editor.show(&mut self.art, &mut window.painter)?;
        window.painter.step(SECONDS_OF_A_FRAME);
        window.painter.move_the_particles(SECONDS_OF_A_FRAME, &editor.obstacles());
        let noise = noise_of_the_cameras(frame.random_at_its_end);
        let recording = window.painter.paint_the_editor(self.visit.size, editor.picture(Some(noise)));
        let pixels = window.keep(recording)?;
        if self.visit.pictures.contains(&self.visit.now) {
            let file = self.folder.join(format!("{}.png", self.visit.now));
            picture::save(&file, self.visit.size, &pixels)?;
            std::fs::write(file.with_extension("tsv"), notes_of(editor))?;
            window.show();
        }
        editor.end_of_frame();
        self.inputs.unity.end_of_frame();
        self.visit.now += 1;
        Ok(true)
    }
}

impl ApplicationHandler for Guide {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.open.is_none() {
            self.result = self.open(events);
            if self.result.is_err() {
                events.exit();
            }
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        match self.next() {
            Ok(true) => events.set_control_flow(ControlFlow::Poll),
            Ok(false) => events.exit(),
            Err(error) => {
                self.result = Err(error);
                events.exit();
            }
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Resized(size) => {
                if let Some((window, _)) = &mut self.open {
                    window.resize(size);
                }
            }
            _ => {}
        }
    }
}
