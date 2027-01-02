use glam::Vec2;
use sf_incontrol::{InControlInputModule, Vector2};
use sf_level_editor::scene::Ray;
use sf_maps::draw::{Click, EventTriggerType};

use crate::board::Board;

mod execute_events;
mod pointer;
mod selectable;
mod standalone_input_module;

pub use pointer::{InputButton, Mouse, PointerEventData};
pub use standalone_input_module::StandaloneInputModule;

use execute_events::{execute, execute_hierarchy, get_event_handler};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveDirection {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug)]
pub struct Moment<'a> {
    pub mouse: &'a Mouse,
    pub submit_and_cancel: [bool; 2],
    pub realtime_since_startup: f32,
}

pub trait Scene {
    fn event_system(&mut self) -> &mut EventSystem;
    fn board(&mut self) -> &mut Board;
    fn raycast(&mut self, position: Vec2) -> Option<usize>;
    fn call(&mut self, click: &Click);

    fn ray_through(&self, _: Vec2) -> Option<Ray> {
        None
    }

    fn is_an_input_field(&self, _: usize) -> bool {
        false
    }

    fn select_letters(&mut self, _: EventTriggerType, _: Ray) {}

    fn has_used_the_keys(&self) -> bool {
        false
    }
}

#[derive(Clone, Debug, Default)]
pub struct EventSystem {
    pub module: InControlInputModule,
    current_selected: Option<usize>,
    selection_guard: bool,
    is_module_active: bool,
    pointers: Option<[PointerEventData; 3]>,
}

impl EventSystem {
    pub fn current_selected(&self) -> Option<usize> {
        self.current_selected
    }

    pub fn forget(&mut self, destroyed: usize) {
        self.exchange(|own| (own != destroyed).then_some(own));
    }

    /// The engine keeps no object that is destroyed, also where an event of it is still to come.
    pub fn exchange(&mut self, now: impl Fn(usize) -> Option<usize>) {
        self.current_selected = self.current_selected.and_then(&now);
        self.pointers.iter_mut().flatten().for_each(|pointer| pointer.exchange(&now));
    }

    pub fn is_over(&self) -> Option<usize> {
        self.pointers.as_ref().and_then(|[left, ..]| left.pointer_enter)
    }

    pub fn hovered(&self) -> &[usize] {
        self.pointers.as_ref().map_or(&[], |[left, ..]| &left.hovered)
    }

    fn pointer(&mut self, button: InputButton) -> &mut PointerEventData {
        &mut self.pointers.get_or_insert_default()[button as usize]
    }
}

pub fn set_selected(scene: &mut impl Scene, selected: Option<usize>) {
    set_selected_by(scene, selected, None);
}

fn set_selected_by(scene: &mut impl Scene, selected: Option<usize>, by: Option<InputButton>) {
    let own = scene.event_system();
    if own.selection_guard || own.current_selected == selected {
        return;
    }
    own.selection_guard = true;
    let before = own.current_selected;
    execute(scene, before, EventTriggerType::Deselect, by);
    scene.event_system().current_selected = selected;
    execute(scene, selected, EventTriggerType::Select, by);
    scene.event_system().selection_guard = false;
}

pub fn update(scene: &mut impl Scene, moment: Moment) {
    let Moment { mouse, submit_and_cancel, realtime_since_startup } = moment;
    let mouse_position = Vector2 { x: mouse.position.x, y: mouse.position.y };
    let own = scene.event_system();
    own.module.update_module(mouse_position);
    let is_down = mouse.is_down(InputButton::Left);
    own.module.should_activate_module(submit_and_cancel, realtime_since_startup, is_down);
    if own.is_module_active {
        process(scene, moment);
    } else {
        own.module.activate_module(mouse_position);
        own.is_module_active = true;
    }
}

fn process(scene: &mut impl Scene, moment: Moment) {
    let selected = scene.event_system().current_selected;
    execute(scene, selected, EventTriggerType::UpdateSelected, None);
    send_vector_event_to_selected_object(scene, moment.realtime_since_startup);
    send_button_event_to_selected_object(scene);
    if scene.event_system().module.allow_mouse_input {
        pointer::process_mouse_event(scene, moment.mouse);
    }
}

fn determine_move_direction(Vector2 { x, y }: Vector2) -> Option<MoveDirection> {
    if x.abs() > y.abs() {
        Some(if x > 0.0 { MoveDirection::Right } else { MoveDirection::Left })
    } else if y == 0.0 {
        None
    } else {
        Some(if y > 0.0 { MoveDirection::Up } else { MoveDirection::Down })
    }
}

fn send_vector_event_to_selected_object(scene: &mut impl Scene, realtime_since_startup: f32) {
    let own = scene.event_system();
    if !own.module.vector_was_pressed(realtime_since_startup) {
        return;
    }
    if let Some(direction) = determine_move_direction(own.module.vector_state()) {
        if let Some(selected) = own.current_selected {
            execute_events::execute_move(scene, selected, direction);
        }
        scene.event_system().module.set_vector_repeat_timer(realtime_since_startup);
    }
}

fn send_button_event_to_selected_object(scene: &mut impl Scene) {
    let own = scene.event_system();
    if own.current_selected.is_none() {
        return;
    }
    let (submits, cancels) = (own.module.submit_was_pressed(), own.module.cancel_was_pressed());
    for (is_pressed, event) in [(submits, EventTriggerType::Submit), (cancels, EventTriggerType::Cancel)] {
        if is_pressed {
            let selected = scene.event_system().current_selected;
            execute(scene, selected, event, None);
        }
    }
}

#[cfg(test)]
mod tests;
