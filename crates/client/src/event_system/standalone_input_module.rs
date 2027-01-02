use glam::Vec2;
use sf_incontrol::KeyCode;
use sf_level_editor::input::Input;
use sf_maps::draw::EventTriggerType;

use super::{Mouse, MoveDirection, Scene, execute, execute_events, pointer};

const INPUT_ACTIONS_PER_SECOND: f32 = 10.0;
const REPEAT_DELAY: f32 = 0.5;
const DEAD_ZONE: f32 = 0.6;

const HORIZONTAL: [[KeyCode; 2]; 2] = [[KeyCode::LeftArrow, KeyCode::A], [KeyCode::RightArrow, KeyCode::D]];
const VERTICAL: [[KeyCode; 2]; 2] = [[KeyCode::DownArrow, KeyCode::S], [KeyCode::UpArrow, KeyCode::W]];
const SUBMIT: [KeyCode; 3] = [KeyCode::Return, KeyCode::KeypadEnter, KeyCode::Space];

#[derive(Clone, Debug, Default)]
pub struct StandaloneInputModule {
    is_active: bool,
    consecutive_move_count: usize,
    last_move_vector: Vec2,
    previous_action_time: f32,
}

fn get_axis_raw(input: &impl Input, [negative, positive]: [[KeyCode; 2]; 2]) -> f32 {
    let is_held = |keys: [KeyCode; 2]| f32::from(u8::from(keys.into_iter().any(|key| input.key(key))));
    is_held(positive) - is_held(negative)
}

fn get_button_down(input: &impl Input, keys: impl IntoIterator<Item = KeyCode>) -> bool {
    keys.into_iter().any(|key| input.key_down(key))
}

fn determine_move_direction(moved: Vec2) -> Option<MoveDirection> {
    if moved.length_squared() < DEAD_ZONE * DEAD_ZONE {
        return None;
    }
    Some(match moved.x.abs() > moved.y.abs() {
        true if moved.x > 0.0 => MoveDirection::Right,
        true => MoveDirection::Left,
        false if moved.y > 0.0 => MoveDirection::Up,
        false => MoveDirection::Down,
    })
}

impl StandaloneInputModule {
    pub fn process(&mut self, scene: &mut impl Scene, input: &impl Input, mouse: &Mouse, unscaled_time: f32) {
        if !std::mem::replace(&mut self.is_active, true) {
            return;
        }
        let selected = scene.event_system().current_selected;
        execute(scene, selected, EventTriggerType::UpdateSelected, None);
        if !scene.has_used_the_keys() {
            self.send_move_event_to_selected_object(scene, input, unscaled_time);
            Self::send_submit_event_to_selected_object(scene, input);
        }
        pointer::process_mouse_event(scene, mouse);
    }

    fn send_move_event_to_selected_object(&mut self, scene: &mut impl Scene, input: &impl Input, unscaled_time: f32) {
        let moved = Vec2::new(get_axis_raw(input, HORIZONTAL), get_axis_raw(input, VERTICAL));
        if moved == Vec2::ZERO {
            self.consecutive_move_count = 0;
            return;
        }
        let goes_on = moved.dot(self.last_move_vector) > 0.0;
        let waits =
            if goes_on && self.consecutive_move_count == 1 { REPEAT_DELAY } else { 1.0 / INPUT_ACTIONS_PER_SECOND };
        let was_pressed = get_button_down(input, [HORIZONTAL, VERTICAL].into_iter().flatten().flatten());
        if !was_pressed && unscaled_time <= self.previous_action_time + waits {
            return;
        }
        let Some(direction) = determine_move_direction(moved) else {
            self.consecutive_move_count = 0;
            return;
        };
        if let Some(selected) = scene.event_system().current_selected {
            execute_events::execute_move(scene, selected, direction);
        }
        self.consecutive_move_count = if goes_on { self.consecutive_move_count + 1 } else { 1 };
        (self.previous_action_time, self.last_move_vector) = (unscaled_time, moved);
    }

    fn send_submit_event_to_selected_object(scene: &mut impl Scene, input: &impl Input) {
        let events = [
            (get_button_down(input, SUBMIT), EventTriggerType::Submit),
            (get_button_down(input, [KeyCode::Escape]), EventTriggerType::Cancel),
        ];
        for (_, event) in events.into_iter().filter(|(is_pressed, _)| *is_pressed) {
            let selected = scene.event_system().current_selected;
            execute(scene, selected, event, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use glam::Vec2;
    use sf_incontrol::KeyCode;
    use sf_level_editor::input::Input;
    use sf_maps::draw::{Button, Click, Element, Frame, Navigation, Neighbours, Screen};
    use sf_physics::math::Vec3;

    use super::StandaloneInputModule;
    use crate::board::Board;
    use crate::event_system::{EventSystem, Mouse, Scene, set_selected};
    use crate::invented_screen::{button, element};

    const BUTTONS: usize = 9;

    struct Keys(Vec<KeyCode>, bool);

    impl Input for Keys {
        fn key(&self, key: KeyCode) -> bool {
            self.0.contains(&key)
        }

        fn key_down(&self, key: KeyCode) -> bool {
            self.1 && self.0.contains(&key)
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

        fn mouse_position(&self) -> Vec3 {
            Vec3::ZERO
        }

        fn axis(&self, _: &str) -> f32 {
            0.0
        }
    }

    struct Menu {
        event_system: EventSystem,
        board: Board,
        clicked: Vec<Option<usize>>,
        is_typing: bool,
    }

    impl Scene for Menu {
        fn event_system(&mut self) -> &mut EventSystem {
            &mut self.event_system
        }

        fn board(&mut self) -> &mut Board {
            &mut self.board
        }

        fn raycast(&mut self, _: Vec2) -> Option<usize> {
            None
        }

        fn call(&mut self, click: &Click) {
            self.clicked.push(click.element);
        }

        fn has_used_the_keys(&self) -> bool {
            self.is_typing
        }
    }

    fn row_of_buttons() -> Menu {
        let one = |own: usize| {
            let right = (own < BUTTONS).then_some(own + 1);
            let navigation = Navigation::Explicit(Neighbours { right, ..Neighbours::default() });
            let click = Click { element: Some(own), method: "onClick".into(), flag: false, number: 0 };
            let looks = Button { navigation, on_click: vec![click], ..button(own) };
            Element { frame: Some(Frame::default()), button: Some(looks), ..element(Some(0), "button") }
        };
        let elements = std::iter::once(element(None, "canvas")).chain((1..=BUTTONS).map(one)).collect();
        let board = Board::with(Screen { elements, ..Screen::default() }, &[], HashMap::new());
        let mut own = Menu { event_system: EventSystem::default(), board, clicked: vec![], is_typing: false };
        set_selected(&mut own, Some(1));
        own
    }

    #[test]
    fn a_held_arrow_goes_on_after_half_a_second_ten_times_a_second() {
        let (mut menu, mut module) = (row_of_buttons(), StandaloneInputModule::default());
        let mut pass = |menu: &mut Menu, keys: Keys, time: f32| {
            module.process(menu, &keys, &Mouse::default(), time);
            menu.event_system.current_selected()
        };
        let right = |is_new: bool| Keys(vec![KeyCode::RightArrow], is_new);
        assert_eq!(pass(&mut menu, right(true), 0.9), Some(1), "the module only wakes up in its first frame");
        let selected = [(true, 1.0), (false, 1.45), (false, 1.55), (false, 1.6), (false, 1.66)]
            .map(|(is_new, time)| pass(&mut menu, right(is_new), time));
        assert_eq!(selected, [2, 2, 3, 3, 4].map(Some));
        menu.is_typing = true;
        assert_eq!(pass(&mut menu, Keys(vec![KeyCode::D, KeyCode::Return], true), 3.0), Some(4));
        menu.is_typing = false;
        assert_eq!(pass(&mut menu, Keys(vec![KeyCode::A, KeyCode::D], true), 4.0), Some(4));
        pass(&mut menu, Keys(vec![KeyCode::Return], true), 5.0);
        assert_eq!(menu.clicked, [Some(4)]);
    }
}
