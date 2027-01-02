use sf_physics::math::{Quat, Vec3};
use sf_physics::unity::{Local, from_euler_degrees, stored_rotation};
use sf_unused_scripts::ultimate_fracturing::chunks::chunk::{CollisionInfo, RayHit};
use sf_unused_scripts::ultimate_fracturing::samples::logic::{
    LogicArcsAndColumns, LogicCollidingSphere, LogicCompoundObject, LogicExplodingFloor, LogicExplodingGoblin,
    LogicGlobalFracturing, Outside,
};
use sf_unused_scripts::ultimate_fracturing::samples::ultimate_fracturing_fps::{
    self as fps, Gui, Mode, Pressed, Shot, UltimateFracturingFPS, Weapon,
};
use sf_unused_scripts::ultimate_fracturing::samples::{Color, KeyCode, Rect};

use super::{Around, ONE, broken, maybe_a_clip, one_of, tell};
use crate::answers::{compare, yes};
use crate::bosses::{share, word, words};
use crate::dice::Dice;
use crate::fractures::split::grid;

const ALPHA_1: KeyCode = 49;
const F1: KeyCode = 282;
const VELOCITY_CHANGE: i32 = 2;
const SHOT: usize = 5;

#[derive(Default)]
pub struct Sample {
    scenes: i32,
    went_down: Vec<KeyCode>,
    is_pressed: bool,
    color: Color,
    screen: [i32; 2],
    hit: Option<(RayHit, Vec3)>,
    shots: Vec<Shot>,
}

fn joined(numbers: &[f32]) -> String {
    numbers.iter().map(|own| word(*own)).collect::<Vec<_>>().join(",")
}

impl Outside for Around<'_> {
    fn get_key_down(&self, key: KeyCode) -> bool {
        self.sample.went_down.contains(&key)
    }

    fn scene_count_in_build_settings(&self) -> i32 {
        self.sample.scenes
    }

    fn load_scene(&mut self, number: i32) {
        self.say(format_args!("loads {number}"));
    }

    fn load_scene_named(&mut self, name: &str) {
        self.say(format_args!("loads {name}"));
    }

    fn draw_box(&mut self, at: Rect, text: &str) {
        self.say(format_args!("box {} {text}", joined(&at)));
    }

    fn label(&mut self, text: &str) {
        self.say(format_args!("label {text}"));
    }

    fn button(&mut self, text: &str) -> bool {
        self.say(format_args!("button {text}"));
        self.sample.is_pressed
    }

    fn space(&mut self, pixels: f32) {
        self.say(format_args!("space {}", word(pixels)));
    }
}

impl Gui for Around<'_> {
    fn screen(&self) -> [i32; 2] {
        self.sample.screen
    }

    fn color(&self) -> Color {
        self.sample.color
    }

    fn set_color(&mut self, color: Color) {
        self.sample.color = color;
        self.say(format_args!("color {}", joined(&color)));
    }

    fn draw_texture(&mut self, at: Rect) {
        self.say(format_args!("draws {} cross 0 yes", joined(&at)));
    }
}

impl fps::Outside for Around<'_> {
    fn play_clip_at_point(&mut self, clip: usize, at: Vec3, volume: f32) {
        assert_eq!(clip, SHOT);
        self.say(format_args!("sound shot {} {}", words(at), word(volume)));
    }

    fn shoot(&mut self, shot: Shot) {
        self.say(format_args!("solves {}", shot.solver_iterations));
        self.say(format_args!("pushes ball(Clone) {} {VELOCITY_CHANGE}", words(shot.velocity_change)));
        self.sample.shots.push(shot);
    }

    fn raycast(&mut self, _: Vec3, _: Vec3) -> Option<(RayHit, Vec3)> {
        self.sample.hit
    }

    fn rotate_around_internal(&mut self, axis: Vec3, radians: f32) {
        self.say(format_args!("turns around {} {:08x}", words(axis), radians.to_bits()));
    }
}

#[test]
fn the_help_of_the_sample_scenes_is_the_one_of_the_library() {
    compare("LogicGlobalFracturing", |dice, told| {
        let around = &mut Around::begin(dice, told);
        let mut help = LogicGlobalFracturing::default();
        around.say(yes(help.help_visible));
        around.sample.scenes = around.dice.roll(8) as i32;
        help.help_visible = around.dice.chance();
        if around.dice.chance() {
            help.start();
        }
        let mut sphere = LogicCollidingSphere::new(around.dice.chance());
        sphere.start();
        let mut goblin = LogicExplodingGoblin::default();
        around.say(word(goblin.explosion_force));
        goblin.explosion_force = share(around.dice, 3.0);
        let mut target = broken(around);
        target.start(around);
        for _ in 0..6 {
            let numbers = (0..9).filter(|_| around.dice.one_in(6)).map(|number| ALPHA_1 + number);
            around.sample.went_down = numbers.collect();
            around.sample.went_down.extend(around.dice.one_in(3).then_some(F1));
            around.sample.is_pressed = around.dice.one_in(3);
            help.update(around);
            match around.dice.roll(5) {
                0 => sphere.on_gui(&help, around),
                1 => LogicCompoundObject::on_gui(&help, around),
                2 => LogicArcsAndColumns::on_gui(&help, around),
                3 => goblin.on_gui(&help, &mut target, around),
                _ => LogicExplodingFloor::on_gui(&help, around),
            }
            sphere.update(|| around.say("wakes falls"));
            let chunk = one_of(&target, around.dice).unwrap_or_default();
            let cancel_collision_event = around.dice.chance();
            let mut info = CollisionInfo { chunk, collision_point: Vec3::ZERO, is_main: true, cancel_collision_event };
            match around.dice.roll(3) {
                0 => sphere.on_chunk_detach(&mut info),
                1 => sphere.on_free_chunk_collision(&mut info),
                _ => {}
            }
            let flags = [help.help_visible, info.cancel_collision_event, sphere.is_kinematic].map(yes);
            around.say(flags.join(" "));
            tell(&target, around);
        }
    });
}

fn tell_the_defaults(own: &UltimateFracturingFPS, around: &mut Around) {
    let numbers = [
        own.mouse_speed,
        own.hud_size,
        own.weapon_shot_volume,
        own.explosion_force,
        own.explosion_radius,
        own.recoil_duration,
        own.recoil_intensity,
        own.initial_object_speed,
        own.object_scale,
        own.object_mass,
        own.object_life,
    ];
    around.say(format_args!("{} {}", own.shoot_mode as i32, numbers.map(word).join(" ")));
}

fn stands(dice: &mut Dice) -> Local {
    let position = grid(dice, 5);
    let degrees = dice.roll(360) as f32;
    Local { position, rotation: stored_rotation(from_euler_degrees([degrees, 0.0, 0.0])), scale: ONE }
}

fn a_hue(dice: &mut Dice) -> Color {
    let [red, green, blue] = [(); 3].map(|()| share(dice, 16.0));
    [red, green, blue, 1.0]
}

fn armed(around: &mut Around) -> UltimateFracturingFPS {
    let mut own = UltimateFracturingFPS::default();
    tell_the_defaults(&own, around);
    let dice = &mut *around.dice;
    own.local = stands(dice);
    own.shoot_mode = if dice.roll(2) == 0 { Mode::ShootObjects } else { Mode::ExplodeRaycast };
    own.mouse_speed = share(dice, 16.0);
    own.hud_size = share(dice, 64.0);
    own.hud_color_normal = a_hue(dice);
    own.hud_color_raycast = a_hue(dice);
    own.weapon = (!dice.one_in(4)).then(|| Weapon { local: stands(dice), is_drawn: true });
    own.audio_weapon_shot = maybe_a_clip(dice, SHOT);
    own.weapon_shot_volume = share(dice, 16.0);
    own.explosion_force = share(dice, 3.0);
    own.explosion_radius = share(dice, 4.0);
    own.recoil_duration = 0.125 + share(dice, 64.0);
    own.recoil_intensity = share(dice, 16.0);
    own.has_an_object_to_shoot = !dice.one_in(4);
    own.initial_object_speed = share(dice, 2.0);
    own.object_scale = 0.5 + share(dice, 8.0);
    own.object_mass = 0.5 + share(dice, 8.0);
    own.object_life = share(dice, 2.0);
    own
}

fn a_place_of_the_mouse(dice: &mut Dice) -> [f32; 2] {
    [640, 360].map(|size| dice.roll(size) as f32)
}

fn turned(rotation: Quat) -> String {
    let Quat { x, y, z, w } = rotation;
    joined(&[x, y, z, w])
}

#[test]
fn who_walks_through_the_sample_scenes_shoots_as_in_the_library() {
    compare("UltimateFracturingFPS", |dice, told| {
        let around = &mut Around::begin(dice, told);
        around.sample.color = [1.0; 4];
        let mut own = armed(around);
        let mut target = broken(around);
        target.start(around);
        around.sample.screen = [around.dice.of(&[640, 1281]), around.dice.of(&[360, 721])];
        let mut mouse_position = a_place_of_the_mouse(around.dice);
        own.start(mouse_position);
        for _ in 0..10 {
            let w = around.dice.one_in(5);
            let space = around.dice.chance();
            let left_button = around.dice.chance();
            let left_button_went_down = around.dice.one_in(3);
            if around.dice.chance() {
                mouse_position = a_place_of_the_mouse(around.dice);
            }
            let chunk = one_of(&target, around.dice);
            let met = chunk.filter(|_| around.dice.chance());
            around.sample.hit = met.map(|chunk| (RayHit { chunk: Some(chunk), chunk_above: None }, Vec3::ZERO));
            let seconds = around.dice.of(&[1.0 / 64.0, 0.25]);
            let pressed = Pressed { w, space, left_button, left_button_went_down, mouse_position };
            own.update(pressed, seconds, &mut target, around);
            for shot in std::mem::take(&mut around.sample.shots) {
                let (at, scale, life) = (words(shot.position), words(shot.scale), shot.die_timer.seconds_to_die);
                around.say(format_args!("shoots {at} {scale} {} {}", word(shot.mass), word(life)));
            }
            own.on_gui(around);
            around.say(format_args!("{} {}", own.shoot_mode as i32, turned(own.local.rotation)));
            if let Some(Weapon { local, is_drawn }) = own.weapon {
                around.say(format_args!("{} {} {}", words(local.position), turned(local.rotation), yes(is_drawn)));
            }
            tell(&target, around);
        }
    });
}
