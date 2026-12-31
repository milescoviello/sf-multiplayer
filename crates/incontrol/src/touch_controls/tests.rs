use std::collections::BTreeMap;

use sf_maps::{Curve, Key};
use sf_physics::math::{Quat, Vec3, vec3};

use crate::answers::{Answers, compare, list, yes};
use crate::dice::Dice;
use crate::example_scripts::tests::{Pad, tell_the_cube};
use crate::*;

const SHOWS: [GizmoShowOption; 4] =
    [GizmoShowOption::Never, GizmoShowOption::WhenSelected, GizmoShowOption::UnlessPlaying, GizmoShowOption::Always];
const ANCHORS: [TouchControlAnchor; 9] = [
    TouchControlAnchor::TopLeft,
    TouchControlAnchor::CenterLeft,
    TouchControlAnchor::BottomLeft,
    TouchControlAnchor::TopCenter,
    TouchControlAnchor::Center,
    TouchControlAnchor::BottomCenter,
    TouchControlAnchor::TopRight,
    TouchControlAnchor::CenterRight,
    TouchControlAnchor::BottomRight,
];
const ACROSS: [f32; 3] = [10.0, 6.7, 14.9];
const REACH: [f32; 3] = [0.0141, 0.02, 0.0077];

#[derive(Default)]
struct Clock(f32);

impl Input for Clock {
    fn realtime_since_startup(&self) -> f32 {
        self.0
    }
    fn joystick_names(&self) -> Vec<String> {
        vec![]
    }
    fn joystick_button(&self, _: usize, _: usize) -> bool {
        false
    }
    fn joystick_analog(&self, _: usize, _: usize) -> f32 {
        0.0
    }
    fn key(&self, _: KeyCode) -> bool {
        false
    }
    fn mouse_button(&self, _: usize) -> bool {
        false
    }
    fn axis_raw(&self, _: &str) -> f32 {
        0.0
    }
    fn game_pad_state(&self, _: usize) -> GamePadState {
        GamePadState::default()
    }
    fn set_vibration(&self, _: usize, _: f32, _: f32) {}
}

fn bits(numbers: impl IntoIterator<Item = f32>) -> String {
    let bits = |number: f32| if number.is_nan() { "NaN".into() } else { format!("{:08x}", number.to_bits()) };
    numbers.into_iter().map(bits).collect::<Vec<_>>().join(",")
}

fn flat(at: Vector2) -> String {
    bits([at.x, at.y])
}

fn deep(at: Vec3) -> String {
    bits([at.x, at.y, at.z])
}

fn area(own: Rect) -> String {
    bits([own.x, own.y, own.width, own.height])
}

fn picture(own: Option<Sprite>) -> String {
    own.map_or("nothing".into(), |own| format!("sprite {}", own.id))
}

fn uneven(dice: &mut Dice, most: u32, less: f64) -> f32 {
    (f64::from(dice.roll(most)) / 7.0 - less) as f32
}

fn point(dice: &mut Dice) -> Vector2 {
    Vector2 { x: uneven(dice, 401, 25.0), y: uneven(dice, 401, 25.0) }
}

fn some_area(dice: &mut Dice) -> Rect {
    let [x, y, width, height] = [200, 200, 700, 700].map(|most| uneven(dice, most, 0.0));
    Rect { x, y, width, height }
}

fn paint(dice: &mut Dice) -> Color {
    let [red, green, alpha] = [(); 3].map(|()| dice.roll(5) as f32 / 4.0);
    [red, green, 1.0, alpha]
}

fn unit(dice: &mut Dice) -> TouchUnitType {
    dice.of(&[TouchUnitType::Percent, TouchUnitType::Pixels])
}

fn anchor(dice: &mut Dice) -> TouchControlAnchor {
    dice.of(&ANCHORS)
}

fn analog(dice: &mut Dice) -> AnalogTarget {
    dice.of(&[AnalogTarget::None, AnalogTarget::LeftStick, AnalogTarget::RightStick, AnalogTarget::Both])
}

fn angles(dice: &mut Dice) -> SnapAngles {
    dice.of(&[SnapAngles::None, SnapAngles::Four, SnapAngles::Eight, SnapAngles::Sixteen])
}

fn button(dice: &mut Dice) -> ButtonTarget {
    use ButtonTarget::{Action1, Action2, Action9, Button3, DPadUp, LeftTrigger, Menu, None};
    dice.of(&[None, Action1, Action2, DPadUp, LeftTrigger, Menu, Button3, Action9])
}

fn sprite(dice: &mut Dice) -> Option<Sprite> {
    let made = |id, width: f32, height: f32, across: f32| {
        let half =
            Vector2 { x: across / 2.0, y: (f64::from(height) / f64::from(width) * f64::from(across) / 2.0) as f32 };
        Some(Sprite { id, width, height, bounds: half.times(2.0) })
    };
    dice.of(&[None, made(0, 64.0, 64.0, 0.64), made(1, 100.0, 37.0, 1.0)])
}

#[test]
fn touch_pool() {
    compare("TouchPool", |dice, answers| {
        let mut pool =
            if dice.chance() { TouchPool::default() } else { TouchPool::with_capacity(dice.roll(3) as usize) };
        for _ in 0..40 {
            let finger = dice.roll(5).cast_signed();
            match dice.roll(4) {
                0 => {
                    let phase = dice.of(&[TouchPhase::Began, TouchPhase::Moved, TouchPhase::Ended]);
                    pool.find_or_create_touch(finger).borrow_mut().phase = phase;
                }
                1 => {
                    let found = pool.find_touch(finger);
                    let phase = found.map_or("nothing".into(), |own| format!("{:?}", own.borrow().phase));
                    answers.ask("FindTouch", Some(phase));
                }
                2 => pool.free_ended_touches(),
                _ => {
                    if let Some(lent) = pool.find_touch(finger) {
                        pool.free_touch(lent);
                    }
                }
            }
            let words = pool.touches().iter().map(|own| own.borrow().clone());
            let words =
                words.map(|own| format!("{} {:?} {}", own.finger_id, own.phase, bits([own.maximum_possible_pressure])));
            answers.say(list(words));
        }
    });
}

fn change_a_sprite(own: &mut TouchSprite, dice: &mut Dice) {
    match dice.roll(9) {
        0 => own.set_busy_sprite(sprite(dice)),
        1 => own.set_idle_sprite(sprite(dice)),
        2 => own.set_sprite(sprite(dice)),
        3 => own.set_busy_color(paint(dice)),
        4 => own.set_idle_color(paint(dice)),
        5 => own.set_shape(dice.of(&[TouchSpriteShape::Oval, TouchSpriteShape::Rectangle])),
        6 => own.set_size_unit_type(unit(dice)),
        7 => own.set_size(Vector2 { x: uneven(dice, 300, 0.0), y: uneven(dice, 300, 0.0) }),
        _ => own.lock_aspect_ratio = dice.chance(),
    }
}

fn change_a_stick(own: &mut TouchStickControl, dice: &mut Dice) {
    match dice.roll(19) {
        0 => own.set_anchor(anchor(dice)),
        1 => own.set_offset(point(dice)),
        2 => own.set_offset_unit_type(unit(dice)),
        3 => own.set_active_area(some_area(dice)),
        4 => own.set_area_unit_type(unit(dice)),
        5 => own.target = analog(dice),
        6 => own.snap_angles = angles(dice),
        7 => own.lock_to_axis = dice.of(&[LockAxis::None, LockAxis::Horizontal, LockAxis::Vertical]),
        8 => own.lower_dead_zone = dice.of(&[0.0, 0.1, 0.3]),
        9 => own.upper_dead_zone = dice.of(&[1.0, 0.9, 0.6]),
        10 => {
            let key = |at: u32, value| Key { time: at as f32 / 4.0, value, slope_in: 0.0, slope_out: 0.0 };
            let keys = dice.some(1, 4, |dice, at| key(at, dice.of(&[0.0, 0.3, 0.7, 1.0, -0.2])));
            own.input_curve = Curve { keys };
        }
        11 => own.allow_dragging = dice.chance(),
        12 => own.allow_dragging_axis = dice.of(&[DragAxis::Both, DragAxis::Horizontal, DragAxis::Vertical]),
        13 => own.snap_to_initial_touch = dice.chance(),
        14 => own.reset_when_done = dice.chance(),
        15 => own.reset_duration = dice.of(&[0.0, 0.1, 0.3]),
        16 => own.knob_range = dice.of(&[7.5, 2.1, 20.0]),
        17 => change_a_sprite(&mut own.ring, dice),
        _ => change_a_sprite(&mut own.knob, dice),
    }
}

fn change_a_button(own: &mut TouchButtonControl, dice: &mut Dice) {
    match dice.roll(9) {
        0 => own.set_anchor(anchor(dice)),
        1 => own.set_offset(point(dice)),
        2 => own.set_offset_unit_type(unit(dice)),
        3 => own.lock_aspect_ratio = dice.chance(),
        4 => own.target = button(dice),
        5 => own.allow_slide_toggle = dice.chance(),
        6 => own.toggle_on_leave = dice.chance(),
        7 => own.pressure_sensitive = dice.chance(),
        _ => change_a_sprite(&mut own.button, dice),
    }
}

fn change_a_track(own: &mut TouchTrackControl, dice: &mut Dice) {
    match dice.roll(7) {
        0 => own.set_active_area(some_area(dice)),
        1 => own.set_area_unit_type(unit(dice)),
        2 => own.target = analog(dice),
        3 => own.scale = dice.of(&[1.0, 0.31, -2.0]),
        4 => own.tap_target = button(dice),
        5 => {
            own.max_tap_duration = dice.of(&[0.5, 0.05, -1.0]);
            own.on_validate();
        }
        _ => own.max_tap_movement = dice.of(&[1.0, 0.1, 30.0]),
    }
}

fn change_a_swipe(own: &mut TouchSwipeControl, dice: &mut Dice) {
    match dice.roll(11) {
        0 => own.set_active_area(some_area(dice)),
        1 => own.set_area_unit_type(unit(dice)),
        2 => own.sensitivity = dice.of(&[0.1, 0.0, 1.0]),
        3 => own.target = analog(dice),
        4 => own.snap_angles = angles(dice),
        5 => own.up_target = button(dice),
        6 => own.down_target = button(dice),
        7 => own.left_target = button(dice),
        8 => own.right_target = button(dice),
        9 => own.tap_target = button(dice),
        _ => own.one_swipe_per_touch = dice.chance(),
    }
}

fn change_it(own: &mut TouchControl, dice: &mut Dice) {
    match &mut own.kind {
        TouchControlKind::Stick(own) => change_a_stick(own, dice),
        TouchControlKind::Button(own) => change_a_button(own, dice),
        TouchControlKind::Track(own) => change_a_track(own, dice),
        TouchControlKind::Swipe(own) => change_a_swipe(own, dice),
    }
}

fn make_a_control(dice: &mut Dice) -> TouchControl {
    let layer = dice.of(&[0, 5]);
    let kind = match dice.roll(4) {
        0 => TouchControlKind::Stick(Box::default()),
        1 => TouchControlKind::Button(TouchButtonControl::default()),
        2 => TouchControlKind::Track(TouchTrackControl::default()),
        _ => TouchControlKind::Swipe(TouchSwipeControl::default()),
    };
    let mut own = TouchControl::new(kind, Place { position: Vec3::ZERO, layer });
    for _ in 0..20 {
        change_it(&mut own, dice);
    }
    own
}

fn in_steps(curve: &Curve, time: f32) -> f32 {
    let passed = curve.keys.iter().take_while(|key| key.time <= time).count();
    curve.keys.get(passed.saturating_sub(1)).map_or(0.0, |key| key.value)
}

fn turn_about(about: Vec3, angle: f32) -> Quat {
    let share = angle / 90.0;
    Quat { x: about.x * share, y: about.y * share, z: about.z * share, w: 1.0 - share }
}

fn from_the_screen<const REACHES: usize>(eye: &TouchCamera, at: Vec3) -> Vec3 {
    vec3(at.x * REACH[REACHES] - 7.3, at.y * REACH[REACHES] - 4.1, at.z + eye.position.z)
}

fn from_the_view<const REACHES: usize>(eye: &TouchCamera, at: Vec3) -> Vec3 {
    vec3(at.x * ACROSS[REACHES], at.y * 9.7, at.z + eye.position.z)
}

fn to_the_view(_: &TouchCamera, at: Vec3) -> Vec3 {
    vec3(at.x / 1280.0, at.y / 720.0, at.z)
}

struct Scene {
    manager: InputManager,
    clock: Clock,
    screen: Vector2,
    camera: Option<TouchCamera>,
    sees_layers: i32,
    fingers: BTreeMap<i32, Vector2>,
    is_manager_on: bool,
    is_mouse_used: bool,
    is_mouse_down: bool,
    pad: Option<Pad>,
}

impl Scene {
    fn new(dice: &mut Dice) -> Self {
        dice.roll(1_000_000);
        let clock = Clock::default();
        let mut own = Self {
            manager: InputManager::new(Platform::new("Nothing", 0), &clock),
            clock,
            screen: Vector2::ZERO,
            camera: None,
            sees_layers: 0,
            fingers: BTreeMap::new(),
            is_manager_on: true,
            is_mouse_used: false,
            is_mouse_down: false,
            pad: None,
        };
        own.look(dice);
        own.change_the_screen(dice);
        let mut touch_manager = TouchManager::default();
        touch_manager.view.evaluate = in_steps;
        touch_manager.view.angle_axis = turn_about;
        touch_manager.view.touch_camera = own.camera;
        touch_manager.screen = own.screen;
        let count = 1 + dice.roll(4);
        let is_one_late = dice.one_in(6);
        let mut controls: Vec<_> = (0..count).map(|_| make_a_control(dice)).collect();
        let late = if is_one_late { controls.pop() } else { None };
        for control in controls {
            touch_manager.add_child(control);
        }
        own.manager.add_touch_manager(touch_manager);
        if let Some(late) = late {
            own.touch().add_child(late);
        }
        own.is_mouse_used = dice.one_in(3);
        own
    }

    fn touch(&mut self) -> &mut TouchManager {
        self.manager.touch_manager_mut().expect("a touch manager")
    }

    fn look(&mut self, dice: &mut Dice) {
        let orthographic_size = if dice.one_in(10) { 0.0 } else { dice.of(&[5.0, 7.3]) };
        let rect = Rect::new(0.0, 0.0, if dice.one_in(10) { 0.0 } else { 1.0 }, 0.0);
        let pixel_rect = Rect::new(0.0, 0.0, 0.0, if dice.one_in(10) { 0.0 } else { 640.0 });
        let depth = dice.of(&[-10.0, 0.0, -3.3]);
        let screens: [Conversion; 3] = [from_the_screen::<0>, from_the_screen::<1>, from_the_screen::<2>];
        let views: [Conversion; 3] = [from_the_view::<0>, from_the_view::<1>, from_the_view::<2>];
        let screen_to_world_point = dice.of(&screens);
        let viewport_to_world_point = dice.of(&views);
        let camera = TouchCamera {
            orthographic_size,
            rect,
            pixel_rect,
            position: vec3(0.0, 0.0, depth),
            screen_to_world_point,
            viewport_to_world_point,
            screen_to_viewport_point: to_the_view,
        };
        self.camera = (!dice.one_in(12)).then_some(camera);
        self.sees_layers = dice.of(&[-1, 32, 1]);
    }

    fn change_the_screen(&mut self, dice: &mut Dice) {
        self.screen = Vector2 { x: dice.of(&[640.0, 1280.0, 1921.0]), y: dice.of(&[360.0, 720.0, 1081.0]) };
    }

    fn act(&mut self, dice: &mut Dice, answers: &mut Answers) {
        let index = dice.roll(self.touch().children().len() as u32) as usize;
        match dice.roll(24) {
            0 => {
                let is_on = !dice.one_in(4);
                self.touch().set_child_enabled(index, is_on);
            }
            1 => {
                let is_on = !dice.one_in(4);
                self.touch().set_child_active(index, is_on);
            }
            2 => {
                if self.is_manager_on {
                    let is_on = !dice.one_in(4);
                    self.touch().set_controls_enabled(is_on);
                }
            }
            3 => {
                self.change_the_screen(dice);
                self.touch().screen = self.screen;
            }
            4 => {
                self.look(dice);
                self.touch().view.touch_camera = self.camera;
            }
            5..=7 => change_it(self.touch().child_mut(index), dice),
            8 => {
                self.is_manager_on = !self.is_manager_on;
                if self.is_manager_on {
                    self.manager.enable_touch_manager();
                } else {
                    self.manager.disable_touch_manager();
                }
            }
            9 => self.touch().enable_controls_on_touch = dice.chance(),
            10 | 11 => self.draw_all(dice, answers),
            12 => self.manager.options.invert_y_axis = dice.chance(),
            13 => take_by_hand(self.touch().child_mut(index), dice),
            _ => {}
        }
    }

    fn draw_all(&mut self, dice: &mut Dice, answers: &mut Answers) {
        let is_playing = dice.chance();
        let sees_layers = self.sees_layers;
        let touch = self.touch();
        touch.controls_show_gizmos = dice.of(&SHOWS);
        let mut gizmos = Gizmos::default();
        touch.on_draw_gizmos(sees_layers, is_playing, &mut gizmos);
        for index in 0..touch.children().len() {
            touch.on_draw_gizmos_selected(index, sees_layers, is_playing, &mut gizmos);
        }
        for (color, shape) in gizmos.shapes {
            let GizmoShape::Line { from, to } = shape else { unreachable!("the touch controls draw lines") };
            answers.say(format_args!("line {} {} {}", bits(color), deep(from), deep(to)));
        }
    }

    fn on_screen(&self, dice: &mut Dice) -> Vector2 {
        let mut at = |size: f32| (f64::from(size) * f64::from(dice.roll(33)) / 32.0) as f32;
        Vector2 { x: at(self.screen.x), y: at(self.screen.y) }
    }

    fn put_fingers(&mut self, dice: &mut Dice) {
        use TouchPhase::{Canceled, Ended, Moved, Stationary};
        let mut touches = vec![];
        for finger in 0..3 {
            let Some(at) = self.fingers.get(&finger).copied() else {
                if !self.is_mouse_used && dice.one_in(5) {
                    let at = if dice.one_in(20) { Vector2 { x: -5.5, y: 100.0 } } else { self.on_screen(dice) };
                    self.fingers.insert(finger, at);
                    touches.push(put_finger(finger, TouchPhase::Began, at, dice));
                }
                continue;
            };
            if dice.one_in(20) {
                self.fingers.remove(&finger);
                continue;
            }
            let at = at.plus(Vector2 { x: way(dice), y: way(dice) });
            self.fingers.insert(finger, at);
            let phase = dice.of(&[Moved, Moved, Moved, Stationary, Moved, Ended, Canceled]);
            if matches!(phase, Ended | Canceled) {
                self.fingers.remove(&finger);
            }
            touches.push(put_finger(finger, phase, at, dice));
        }
        self.touch().pointers.touches = touches;
        self.move_the_mouse(dice);
    }

    fn move_the_mouse(&mut self, dice: &mut Dice) {
        let was_down = self.is_mouse_down;
        if self.is_mouse_used {
            self.is_mouse_down ^= dice.one_in(6);
        }
        let is_down = self.is_mouse_down;
        let position = if is_down && !was_down {
            self.on_screen(dice)
        } else {
            let way = Vector2 { x: way(dice), y: way(dice) };
            self.touch().pointers.mouse.position.plus(way)
        };
        self.touch().pointers.mouse = MousePointer {
            position,
            button_went_down: is_down && !was_down,
            button_went_up: was_down && !is_down,
            button_is_down: is_down,
        };
    }

    fn frame(&mut self, dice: &mut Dice, answers: &mut Answers) {
        let delta_time = dice.of(&[0.01, 0.0166, 0.05]);
        self.clock.0 += dice.of(&[0.01, 0.0166, 0.3]);
        let realtime_since_startup = self.clock.0;
        self.touch().view.delta_time = delta_time;
        self.touch().view.realtime_since_startup = realtime_since_startup;
        self.act(dice, answers);
        self.put_fingers(dice);
        if let Some(pad) = &self.pad {
            pad.press(dice);
        }
        self.manager.update_internal(&self.clock).expect("nothing fails here");
        if self.is_manager_on {
            self.touch().update();
        }
        self.touch().update_children();
        self.touch().end_the_frame();
        self.tell_all(answers);
        if self.pad.is_some() && self.is_manager_on {
            tell_the_cube(&mut self.manager, delta_time, dice, answers);
        }
    }

    fn tell_all(&mut self, answers: &mut Answers) {
        let active = self.manager.active_device();
        let (name, tick) = active.map_or(("None", 0), |device| (&device.name, device.last_change_tick()));
        answers.say(format_args!("devices {} {name} {tick}", self.manager.devices().count()));
        if self.is_manager_on {
            self.tell_the_manager(answers);
        }
        for (index, own) in self.touch().children().iter().enumerate() {
            tell_a_control(index, own, answers);
        }
        for own in self.touch().children() {
            let sprites = match &own.kind {
                TouchControlKind::Stick(own) => vec![&own.knob, &own.ring],
                TouchControlKind::Button(own) => vec![&own.button],
                _ => vec![],
            };
            for object in sprites.into_iter().flat_map(TouchSprite::sprite_objects) {
                answers.say(format_args!(
                    "object {} {} {} {} {} {} {}",
                    object.name,
                    picture(object.sprite),
                    bits(object.color),
                    object.sorting_order,
                    object.layer,
                    deep(object.local_position),
                    deep(object.local_scale),
                ));
            }
        }
    }

    fn tell_the_manager(&self, answers: &mut Answers) {
        let own = self.manager.touch_manager().expect("a touch manager");
        let view = &own.view;
        answers.say(format_args!(
            "screen {} {} {} {}",
            flat(view.screen_size()),
            flat(view.half_screen_size()),
            deep(view.view_size()),
            bits([
                view.percent_to_world(),
                view.half_percent_to_world(),
                view.pixel_to_world(),
                view.half_pixel_to_world()
            ]),
        ));
        answers.say(format_args!(
            "points {} {} {}",
            deep(view.screen_to_world_point(Vector2 { x: 3.0, y: 5.0 })),
            deep(view.view_to_world_point(Vector2 { x: 0.3, y: 0.7 })),
            deep(view.screen_to_view_point(Vector2 { x: 31.0, y: 7.0 })),
        ));
        let finger = own.get_touch_by_finger_id(1);
        answers.say(format_args!(
            "touches {} {:?} {} {}",
            yes(own.controls_enabled()),
            own.controls_show_gizmos,
            own.touch_count(),
            finger.map_or("nothing".into(), |own| format!("{:?}", own.borrow().phase)),
        ));
        for index in 0..own.touch_count() {
            tell_a_touch(&own.get_touch(index).borrow(), answers);
        }
        let device = own.device().and_then(|id| self.manager.device(id)).expect("a device");
        answers.say(format_args!(
            "device {} {} {} {}",
            device.name,
            device.last_change_tick(),
            yes(device.is_attached()),
            device.controls().len()
        ));
        let used = |own: &&InputControl| own.raw_value() != 0.0 || own.last_value() != 0.0 || own.is_pressed();
        for own in device.controls().iter().filter(used) {
            answers.say(format_args!(
                "{} {} {} {} {} {}",
                own.handle,
                bits([own.raw_value(), own.value(), own.last_value()]),
                yes(own.is_pressed()),
                yes(own.was_pressed()),
                yes(own.was_repeated()),
                own.update_tick(),
            ));
        }
    }
}

fn take_by_hand(own: &mut TouchControl, dice: &mut Dice) {
    let at = Vec3::from(point(dice));
    let place = own.place;
    match &mut own.kind {
        TouchControlKind::Stick(own) if dice.chance() => own.set_ring_position(at, &place),
        TouchControlKind::Stick(own) => own.set_knob_position(at, &place),
        TouchControlKind::Button(own) => own.set_button_position(at, &place),
        _ => {}
    }
}

fn way(dice: &mut Dice) -> f32 {
    dice.of(&[0.0, 1.0, 3.5, 40.0, 210.0]) * dice.of(&[1.0, -1.0])
}

fn put_finger(finger_id: i32, phase: TouchPhase, position: Vector2, dice: &mut Dice) -> ScreenTouch {
    ScreenTouch {
        finger_id,
        phase,
        position,
        tap_count: 1 + dice.roll(2).cast_signed(),
        pressure: dice.of(&[0.0, 0.4, 1.0]),
        maximum_possible_pressure: dice.of(&[1.0, 6.7, 0.0]),
        radius: dice.of(&[0.0, 3.0]),
        radius_variance: dice.of(&[0.0, 0.5]),
        altitude_angle: dice.of(&[0.0, 0.7]),
        azimuth_angle: dice.of(&[0.0, 0.9]),
    }
}

fn tell_a_touch(own: &Touch, answers: &mut Answers) {
    answers.say(format_args!(
        "touch {} {:?} {} {} {} {} {} {} {:?} {}",
        own.finger_id,
        own.phase,
        own.tap_count,
        flat(own.position),
        flat(own.delta_position),
        flat(own.last_position),
        bits([own.delta_time]),
        own.update_tick,
        own.touch_type,
        bits([
            own.altitude_angle,
            own.azimuth_angle,
            own.maximum_possible_pressure,
            own.pressure,
            own.radius,
            own.radius_variance,
            own.normalized_pressure()
        ]),
    ));
}

fn tell_a_sprite(own: &TouchSprite, place: &Place, answers: &mut Answers) {
    answers.say(format_args!(
        "sprite {} {} {} {} {} {} {} {:?} {:?} {} {} {}",
        yes(own.dirty),
        yes(own.ready),
        yes(own.state()),
        picture(own.busy_sprite()),
        picture(own.idle_sprite()),
        bits(own.busy_color()),
        bits(own.idle_color()),
        own.shape(),
        own.size_unit_type(),
        flat(own.size()),
        flat(own.world_size()),
        deep(own.position(place)),
    ));
}

fn tell_a_control(index: usize, own: &TouchControl, answers: &mut Answers) {
    let place = &own.place;
    let (enabled, active) = (yes(own.enabled()), yes(own.is_active_in_hierarchy()));
    answers.say(format_args!("control {index} {enabled} {active} {}", deep(place.position)));
    match &own.kind {
        TouchControlKind::Stick(own) => {
            answers.say(format_args!(
                "stick {} {} {} {} {:?} {} {:?} {} {:?}",
                yes(own.is_active()),
                yes(own.is_not_active()),
                deep(own.ring_position(place)),
                deep(own.knob_position(place)),
                own.anchor(),
                flat(own.offset()),
                own.offset_unit_type(),
                area(own.active_area()),
                own.area_unit_type(),
            ));
            tell_a_sprite(&own.ring, place, answers);
            tell_a_sprite(&own.knob, place, answers);
        }
        TouchControlKind::Button(own) => {
            answers.say(format_args!(
                "button {} {:?} {} {:?}",
                deep(own.button_position(place)),
                own.anchor(),
                flat(own.offset()),
                own.offset_unit_type(),
            ));
            tell_a_sprite(&own.button, place, answers);
        }
        TouchControlKind::Track(own) => answers.say(format_args!(
            "track {} {:?} {}",
            area(own.active_area()),
            own.area_unit_type(),
            bits([own.max_tap_duration])
        )),
        TouchControlKind::Swipe(own) => {
            answers.say(format_args!("swipe {} {:?}", area(own.active_area()), own.area_unit_type()));
        }
    }
}

#[test]
fn touch_utility() {
    compare("TouchUtility", |dice, answers| {
        let anchor = ANCHORS.get(dice.roll(10) as usize);
        answers.say(flat(anchor.map_or(Vector2::ZERO, |anchor| anchor_to_view_point(*anchor))));
        let vector = Vector2 { x: dice.roll(40) as f32 / 4.0 - 5.0, y: uneven(dice, 100, 7.0) };
        answers.say(flat(round_vector(vector)));
        let (from, to) = (paint(dice), paint(dice));
        answers.say(bits(utility::move_color_towards(from, to, uneven(dice, 5, 0.0))));
        let own = if dice.chance() { TouchSprite::default() } else { TouchSprite::with_size(uneven(dice, 100, 7.0)) };
        tell_a_sprite(&own, &Place { position: Vec3::ZERO, layer: 0 }, answers);
        let layer = dice.roll(40).cast_signed();
        let culling_mask = dice.of(&[-1, 0, 5, i32::MIN, 0x5555_5555]);
        answers.say(yes(utility::game_object_is_culled_on_current_camera(culling_mask, layer)));
    });
}

#[test]
fn touch_controls() {
    compare("TouchControls", |dice, answers| {
        let mut scene = Scene::new(dice);
        for _ in 0..40 {
            scene.frame(dice, answers);
        }
    });
}

#[test]
fn the_example_for_touches() {
    compare("TouchExample", |dice, answers| {
        let mut scene = Scene::new(dice);
        let pad = Pad::default();
        scene.manager.attach_at_the_setup(Box::new(pad.clone()));
        scene.pad = Some(pad);
        for _ in 0..40 {
            scene.frame(dice, answers);
        }
    });
}
