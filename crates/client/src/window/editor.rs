use std::error::Error;
use std::sync::Arc;
use std::time::Instant;

use glam::Vec2;
use sf_game::Passed;
use sf_game::tmp_input_field::KeyEvent;
use sf_incontrol::{Input as _, KeyCode};
use sf_level_editor::input::Input;
use sf_level_editor::opening::Folders;
use sf_maps::draw::EditorSounds;
use sf_physics::math::{Vec3, vec3};
use sf_world::GameFiles;

use super::{LONGEST_FRAME, Viewer};
use crate::event_system::Mouse;
use crate::level_editor::{Heard, LevelEditor, Moved, Trial, on_the_screen};
use crate::mixer::{Origin, Tone};
use crate::noises::{Hum, SoundOfAThing};
use crate::painter::Painter;
use crate::unity_input::UnityInput;

const MUSIC: Origin = Origin::Thing(0, 0);

pub(super) struct EditorOnScreen {
    editor: LevelEditor,
    painter_of_the_game: Painter,
    sounds: EditorSounds,
    is_silent: bool,
    time_scale: f32,
    unscaled_time: f32,
    pub keys: Vec<KeyEvent>,
    pub scrolled: f32,
}

struct Hands<'a> {
    unity: &'a UnityInput,
    mouse: &'a Mouse,
    from_below: Vec2,
}

impl Input for Hands<'_> {
    fn key(&self, key: KeyCode) -> bool {
        self.unity.key(key)
    }

    fn key_down(&self, key: KeyCode) -> bool {
        self.unity.key_down(key)
    }

    fn mouse_button(&self, button: i32) -> bool {
        self.unity.mouse_button(button as usize)
    }

    fn mouse_button_down(&self, button: i32) -> bool {
        self.mouse.went_down[button as usize]
    }

    fn mouse_button_up(&self, button: i32) -> bool {
        self.mouse.went_up[button as usize]
    }

    fn mouse_position(&self) -> Vec3 {
        vec3(self.from_below.x, self.from_below.y, 0.0)
    }

    fn axis(&self, name: &str) -> f32 {
        const SENSITIVITY: f32 = 0.1;
        if name == "Mouse ScrollWheel" { self.mouse.scroll_delta.y * SENSITIVITY } else { 0.0 }
    }
}

impl Viewer {
    pub(super) fn open_the_editor(&mut self) -> Result<(), Box<dyn Error>> {
        let Some(open) = &mut self.open else { return Ok(()) };
        let own = self.options.folder();
        let folders = Folders { of_the_workshop: own.join("workshop"), of_the_player: own };
        std::fs::create_dir_all(folders.of_the_player.join("CustomLevels"))?;
        let mut painter = Painter::new(open.painter.gpu.clone(), open.config.format, &mut self.art, None)?;
        let size = [open.config.width, open.config.height];
        let hands = Hands { unity: &self.inputs.unity, mouse: &self.mouse, from_below: Vec2::ZERO };
        let game_files = match &self.local_match {
            Some(own) => Arc::clone(&own.game.files),
            None => Arc::new(GameFiles::read(&self.game_data)?),
        };
        let editor = LevelEditor::open(&mut self.art, &mut painter, size, &folders, game_files, &hands)?;
        open.painter.wait();
        open.last_frame = Instant::now();
        self.local_match = None;
        self.speaker.iter().for_each(|speaker| speaker.hum(vec![]));
        self.editor = Some(EditorOnScreen {
            editor,
            painter_of_the_game: std::mem::replace(&mut open.painter, painter),
            sounds: self.art.sounds_of_the_editor()?,
            is_silent: false,
            time_scale: 1.0,
            unscaled_time: 0.0,
            keys: vec![],
            scrolled: 0.0,
        });
        Ok(())
    }

    fn leave_the_editor(&mut self) -> Result<(), Box<dyn Error>> {
        if let (Some(open), Some(own)) = (&mut self.open, self.editor.take()) {
            open.painter.wait();
            open.painter = own.painter_of_the_game;
        }
        self.speaker.iter().for_each(|speaker| {
            speaker.hum(vec![]);
            speaker.pause(false);
        });
        self.soundtrack.iter_mut().for_each(|own| own.music.start_music());
        self.restart()
    }

    pub(super) fn draw_the_editor(&mut self) -> Result<(), Box<dyn Error>> {
        let (Some(open), Some(own)) = (&mut self.open, &mut self.editor) else { return Ok(()) };
        let unscaled_seconds = open.last_frame.elapsed().as_secs_f32().min(LONGEST_FRAME);
        open.last_frame = Instant::now();
        let (size, seconds) = ([open.config.width, open.config.height], unscaled_seconds * own.time_scale);
        own.unscaled_time += unscaled_seconds;
        self.inputs.begin_a_frame(unscaled_seconds);
        let mut mouse = std::mem::take(&mut self.mouse);
        mouse.position =
            if self.cursor_is_over_the_window { open.in_the_picture(self.cursor) } else { Vec2::splat(-1.0) };
        mouse.scroll_delta = Vec2::new(0.0, std::mem::take(&mut own.scrolled));
        own.editor.stretch(size);
        own.editor.clock.pass(seconds, unscaled_seconds);
        while own.editor.clock.step_fixed_time(own.time_scale) {
            own.editor.fixed_update();
        }
        let moved = Moved {
            seconds,
            unscaled_seconds,
            unscaled_time: own.unscaled_time,
            input: &Hands {
                unity: &self.inputs.unity,
                mouse: &mouse,
                from_below: on_the_screen(mouse.position, size[1]),
            },
            mouse: &mouse,
            keys: &std::mem::take(&mut own.keys),
        };
        own.editor.update(&mut self.art, &moved)?;
        let from_below = on_the_screen(mouse.position, size[1]);
        self.inputs.under_the_mouse = own.editor.place_under_the_mouse(from_below);
        let preferences = self.pause_manager.as_ref().map(|menu| menu.preferences.clone()).unwrap_or_default();
        let passed = Passed { seconds, unscaled_seconds, realtime_seconds: unscaled_seconds, pause_time: 1.0 };
        own.editor.try_out(&mut self.art, &passed, &mut self.inputs, &preferences)?;
        own.editor.show(&mut self.art, &mut open.painter)?;
        open.painter.step(seconds);
        open.painter.move_the_particles(seconds, &own.editor.obstacles());
        let recording = open.painter.paint_the_editor(size, own.editor.picture(None));
        open.present(recording);
        own.editor.end_of_frame();
        self.inputs.unity.end_of_frame();
        self.hear_the_editor()
    }

    fn hear_the_editor(&mut self) -> Result<(), Box<dyn Error>> {
        let Some(own) = &mut self.editor else { return Ok(()) };
        let mut one_shots = own.editor.trial().map(Trial::take_one_shots).unwrap_or_default();
        let hums = own.editor.trial().map(|trial| trial.hums()).unwrap_or_default();
        let mut goes_back = false;
        for heard in own.editor.heard() {
            match heard {
                Heard::Sound(clip) => {
                    let sound = clip.and_then(|clip| own.sounds.clips.get(&clip).cloned());
                    let EditorSounds { bus, volume, .. } = own.sounds;
                    one_shots.extend(sound.map(|sound| SoundOfAThing { origin: Origin::Game, bus, sound, volume }));
                }
                Heard::PausesTheSounds(does) => own.is_silent = does,
                Heard::Preference(key, value) => {
                    if let Some(menu) = &mut self.pause_manager {
                        menu.preferences.insert(key, value);
                    }
                }
                Heard::TimeScale(scale) => own.time_scale = scale,
                Heard::GoesBack(_) => goes_back = true,
            }
        }
        if let Some(speaker) = &self.speaker {
            speaker.play(one_shots);
            speaker.pause(own.is_silent);
            let tone = Tone { volume: own.sounds.volume_of_the_song, ..Tone::default() };
            let sound = Some(own.sounds.song.clone());
            let music = Hum { origin: MUSIC, sound, loops: true, bus: own.sounds.song_bus, tone };
            speaker.hum(hums.into_iter().chain([music]).collect());
        }
        if goes_back { self.leave_the_editor() } else { Ok(()) }
    }
}
