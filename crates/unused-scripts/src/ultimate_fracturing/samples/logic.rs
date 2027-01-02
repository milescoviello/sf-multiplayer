use super::{KeyCode, Rect};
use crate::ultimate_fracturing::chunks::chunk::CollisionInfo;
use crate::ultimate_fracturing::chunks::fractured_object::{Blast, FracturedObject, Surroundings};

const ALPHA_1: KeyCode = 49;
const F1: KeyCode = 282;
const HELP_ABOUT_THE_WEAPON: [&str; 3] =
    ["", "Hold down the left mouse button and move to aim.", "Press spacebar to fire."];

pub trait Outside {
    fn get_key_down(&self, key: KeyCode) -> bool;
    fn scene_count_in_build_settings(&self) -> i32;
    fn load_scene(&mut self, number: i32);
    fn load_scene_named(&mut self, name: &str);
    fn draw_box(&mut self, at: Rect, text: &str);
    fn label(&mut self, text: &str);
    fn button(&mut self, text: &str) -> bool;
    fn space(&mut self, pixels: f32);
}

fn labels(texts: &[&str], outside: &mut impl Outside) {
    for text in texts {
        outside.label(text);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LogicGlobalFracturing {
    pub help_visible: bool,
}

impl Default for LogicGlobalFracturing {
    fn default() -> Self {
        Self { help_visible: true }
    }
}

impl LogicGlobalFracturing {
    pub fn start(&mut self) {
        self.help_visible = true;
    }

    pub fn global_gui(outside: &mut impl Outside) {
        const WINDOW: Rect = [0.0, 0.0, 400.0, 420.0];
        outside.draw_box(WINDOW, "");
        outside.draw_box(WINDOW, "-----Ultimate Fracturing & Destruction Tool-----");
        outside.space(40.0);
        outside.label("Press F1 to show/hide this help window");
        let scenes = outside.scene_count_in_build_settings();
        outside.label(&format!("Press 1-{scenes} to select different sample scenes"));
        outside.space(20.0);
    }

    pub fn update(&mut self, outside: &mut impl Outside) {
        for scene in 0..outside.scene_count_in_build_settings() {
            if outside.get_key_down(ALPHA_1 + scene) {
                outside.load_scene(scene);
            }
        }
        if outside.get_key_down(F1) {
            self.help_visible = !self.help_visible;
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LogicCollidingSphere {
    pub is_kinematic: bool,
    is_dropped: bool,
    chunks_detached: u32,
    chunk_collisions: u32,
}

impl LogicCollidingSphere {
    pub fn new(is_kinematic: bool) -> Self {
        Self { is_kinematic, is_dropped: false, chunks_detached: 0, chunk_collisions: 0 }
    }

    pub fn start(&mut self) {
        (self.chunks_detached, self.chunk_collisions) = (0, 0);
    }

    pub fn update(&mut self, wake_up: impl FnOnce()) {
        if self.is_dropped && self.is_kinematic {
            self.is_kinematic = false;
            wake_up();
        }
    }

    pub fn on_gui(&mut self, help: &LogicGlobalFracturing, outside: &mut impl Outside) {
        const SHOWN: [&str; 8] = [
            "This scene shows:",
            "-Voronoi fracturing",
            "-Fracturing on physical contact",
            "-Collision custom notifications",
            "-Collision particles",
            "-Collision sounds",
            "",
            "Press the button below to drop the object.",
        ];
        if !help.help_visible {
            return;
        }
        LogicGlobalFracturing::global_gui(outside);
        labels(&SHOWN, outside);
        self.is_dropped |= outside.button("Drop");
        outside.label("Collision notifications:");
        outside.label(&format!("{} chunks detached", self.chunks_detached));
        outside.label(&format!("{} chunk collisions", self.chunk_collisions));
    }

    pub fn on_chunk_detach(&mut self, info: &mut CollisionInfo) {
        info.cancel_collision_event = false;
        self.chunks_detached += 1;
    }

    pub fn on_free_chunk_collision(&mut self, info: &mut CollisionInfo) {
        info.cancel_collision_event = false;
        self.chunk_collisions += 1;
    }
}

pub struct LogicCompoundObject;

impl LogicCompoundObject {
    pub fn on_gui(help: &LogicGlobalFracturing, outside: &mut impl Outside) {
        const SHOWN: [&str; 8] = [
            "This scene shows a simulated use case scenario with:",
            "-Use of compound objects (through the included MeshCombiner tool)",
            "-Voronoi fracturing",
            "-Chunk structural interconnection",
            "-Use of support plane to link pillars to the ground",
            "-Chunk lifetime and offscreen lifetime for optimization",
            "-Collision particles",
            "-Collision sounds",
        ];
        if help.help_visible {
            LogicGlobalFracturing::global_gui(outside);
            labels(&SHOWN, outside);
            outside.label("-Raycasting to trigger explosions with the weapon");
            labels(&HELP_ABOUT_THE_WEAPON, outside);
        }
    }
}

pub struct LogicArcsAndColumns;

impl LogicArcsAndColumns {
    pub fn on_gui(help: &LogicGlobalFracturing, outside: &mut impl Outside) {
        const SHOWN: [&str; 7] = [
            "This scene shows a simulated use case scenario with:",
            "-BSP fracturing",
            "-Chunk structural interconnection",
            "-Use of support planes to link pillars to the ground",
            "-Collision particles",
            "-Collision sounds",
            "-Raycasting to trigger explosions with the weapon",
        ];
        if help.help_visible {
            LogicGlobalFracturing::global_gui(outside);
            labels(&SHOWN, outside);
            labels(&HELP_ABOUT_THE_WEAPON, outside);
            outside.space(20.0);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LogicExplodingGoblin {
    pub explosion_force: f32,
}

impl Default for LogicExplodingGoblin {
    fn default() -> Self {
        Self { explosion_force: 4.0 }
    }
}

impl LogicExplodingGoblin {
    pub fn on_gui(
        &self,
        help: &LogicGlobalFracturing,
        target: &mut FracturedObject,
        outside: &mut (impl Outside + Surroundings),
    ) {
        const SHOWN: [&str; 7] = [
            "This scene shows:",
            "-Voronoi fracturing",
            "-Triggered explosion",
            "-Collision particles",
            "-Collision sounds",
            "",
            "Press the button below to explode the object.",
        ];
        if !help.help_visible {
            return;
        }
        LogicGlobalFracturing::global_gui(outside);
        labels(&SHOWN, outside);
        if outside.button("Explode") {
            let position = target.object.place().position;
            target.explode(Blast { position, force: self.explosion_force }, outside);
        }
    }
}

pub struct LogicExplodingFloor;

impl LogicExplodingFloor {
    pub fn on_gui(help: &LogicGlobalFracturing, outside: &mut impl Outside) {
        const SHOWN: [&str; 4] =
            ["This scene shows a floor with:", "-BSP fracturing", "-Moving explosion source with radius", ""];
        if help.help_visible {
            LogicGlobalFracturing::global_gui(outside);
            labels(&SHOWN, outside);
            if outside.button("Restart") {
                outside.load_scene_named("02 Sample Scene - Exploding Floor");
            }
        }
    }
}
