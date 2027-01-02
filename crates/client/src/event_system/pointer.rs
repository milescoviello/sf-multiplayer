use glam::Vec2;
use sf_maps::draw::EventTriggerType;

use super::{Scene, execute, execute_hierarchy, get_event_handler, set_selected_by};

const PIXEL_DRAG_THRESHOLD: f32 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputButton {
    Left,
    Right,
    Middle,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Mouse {
    pub position: Vec2,
    pub scroll_delta: Vec2,
    pub went_down: [bool; 3],
    pub went_up: [bool; 3],
}

impl Mouse {
    pub(super) fn is_down(&self, button: InputButton) -> bool {
        self.went_down[button as usize]
    }
}

#[derive(Clone, Debug, Default)]
pub struct PointerEventData {
    pub pointer_enter: Option<usize>,
    pub hovered: Vec<usize>,
    pointer_press: Option<usize>,
    pointer_drag: Option<usize>,
    raycast: Option<usize>,
    position: Vec2,
    press_position: Vec2,
    delta: Vec2,
    scroll_delta: Vec2,
    is_eligible_for_click: bool,
    is_dragging: bool,
}

impl PointerEventData {
    pub fn pointer_press(&self) -> Option<usize> {
        self.pointer_press
    }

    pub(super) fn position(&self) -> Vec2 {
        self.position
    }

    pub(super) fn scroll_delta(&self) -> Vec2 {
        self.scroll_delta
    }

    pub(super) fn exchange(&mut self, now: impl Fn(usize) -> Option<usize>) {
        for own in [&mut self.pointer_enter, &mut self.pointer_press, &mut self.pointer_drag, &mut self.raycast] {
            *own = own.and_then(&now);
        }
        self.hovered = self.hovered.iter().filter_map(|own| now(*own)).collect();
    }
}

pub(super) fn process_mouse_event(scene: &mut impl Scene, mouse: &Mouse) {
    let raycast = scene.raycast(mouse.position);
    let is_new = scene.event_system().pointers.is_none();
    let left = scene.event_system().pointer(InputButton::Left);
    left.delta = if is_new { Vec2::ZERO } else { mouse.position - left.position };
    (left.position, left.raycast, left.scroll_delta) = (mouse.position, raycast, mouse.scroll_delta);
    let (delta, pointer_enter) = (left.delta, left.pointer_enter);
    for button in [InputButton::Right, InputButton::Middle] {
        let own = scene.event_system().pointer(button);
        (own.position, own.delta) = (mouse.position, delta);
        (own.raycast, own.pointer_enter) = (raycast, pointer_enter);
    }
    process_mouse_press(scene, mouse, InputButton::Left);
    process_move(scene);
    process_drag(scene, InputButton::Left);
    for button in [InputButton::Right, InputButton::Middle] {
        process_mouse_press(scene, mouse, button);
        process_drag(scene, button);
    }
    if mouse.scroll_delta != Vec2::ZERO {
        let handler = get_event_handler(scene, raycast, EventTriggerType::Scroll);
        execute_hierarchy(scene, handler, EventTriggerType::Scroll, InputButton::Left);
    }
}

fn process_mouse_press(scene: &mut impl Scene, mouse: &Mouse, button: InputButton) {
    if mouse.went_down[button as usize] {
        begin_the_press(scene, button);
    }
    if mouse.went_up[button as usize] {
        end_the_press(scene, button);
    }
}

fn begin_the_press(scene: &mut impl Scene, button: InputButton) {
    let own = scene.event_system().pointer(button);
    (own.is_eligible_for_click, own.is_dragging, own.delta) = (true, false, Vec2::ZERO);
    own.press_position = own.position;
    let under = own.raycast;
    if get_event_handler(scene, under, EventTriggerType::Select) != scene.event_system().current_selected {
        set_selected_by(scene, None, Some(button));
    }
    let pressed = execute_hierarchy(scene, under, EventTriggerType::PointerDown, button)
        .or_else(|| get_event_handler(scene, under, EventTriggerType::PointerClick));
    let dragged = get_event_handler(scene, under, EventTriggerType::Drag);
    let own = scene.event_system().pointer(button);
    (own.pointer_press, own.pointer_drag) = (pressed, dragged);
    execute(scene, dragged, EventTriggerType::InitializePotentialDrag, Some(button));
}

fn end_the_press(scene: &mut impl Scene, button: InputButton) {
    let own = scene.event_system().pointer(button);
    let (pressed, under) = (own.pointer_press, own.raycast);
    execute(scene, pressed, EventTriggerType::PointerUp, Some(button));
    let handler = get_event_handler(scene, under, EventTriggerType::PointerClick);
    let own = scene.event_system().pointer(button);
    let (dragged, is_dragging) = (own.pointer_drag, own.is_dragging);
    if own.pointer_press == handler && own.is_eligible_for_click {
        execute(scene, handler, EventTriggerType::PointerClick, Some(button));
    } else if dragged.is_some() && is_dragging {
        execute_hierarchy(scene, under, EventTriggerType::Drop, button);
    }
    let own = scene.event_system().pointer(button);
    (own.is_eligible_for_click, own.pointer_press) = (false, None);
    if is_dragging {
        execute(scene, dragged, EventTriggerType::EndDrag, Some(button));
    }
    let own = scene.event_system().pointer(button);
    (own.is_dragging, own.pointer_drag) = (false, None);
    if under != own.pointer_enter {
        handle_pointer_exit_and_enter(scene, button, None);
        handle_pointer_exit_and_enter(scene, button, under);
    }
}

fn process_move(scene: &mut impl Scene) {
    let own = scene.event_system().pointer(InputButton::Left);
    let (before, under) = (own.pointer_enter, own.raycast);
    handle_pointer_exit_and_enter(scene, InputButton::Left, under);
    let after = scene.event_system().pointer(InputButton::Left).pointer_enter;
    if scene.event_system().module.focus_on_mouse_hover && before != after {
        let handler = get_event_handler(scene, after, EventTriggerType::Select);
        set_selected_by(scene, handler, Some(InputButton::Left));
    }
}

fn process_drag(scene: &mut impl Scene, button: InputButton) {
    let own = scene.event_system().pointer(button);
    let Some(dragged) = own.pointer_drag.filter(|_| own.delta != Vec2::ZERO) else { return };
    let away = own.press_position.distance_squared(own.position);
    let is_far_enough = away >= PIXEL_DRAG_THRESHOLD * PIXEL_DRAG_THRESHOLD;
    if !own.is_dragging && (is_far_enough || scene.board().is_a_scrollbar(dragged)) {
        execute(scene, Some(dragged), EventTriggerType::BeginDrag, Some(button));
        scene.event_system().pointer(button).is_dragging = true;
    }
    let own = scene.event_system().pointer(button);
    if !own.is_dragging {
        return;
    }
    if own.pointer_press != Some(dragged) {
        let pressed = own.pointer_press;
        execute(scene, pressed, EventTriggerType::PointerUp, Some(button));
        let own = scene.event_system().pointer(button);
        (own.is_eligible_for_click, own.pointer_press) = (false, None);
    }
    execute(scene, Some(dragged), EventTriggerType::Drag, Some(button));
}

fn handle_pointer_exit_and_enter(scene: &mut impl Scene, button: InputButton, target: Option<usize>) {
    let before = scene.event_system().pointer(button).pointer_enter;
    if target.is_none() || before.is_none() {
        let mut next = 0;
        while let Some(own) = scene.event_system().pointer(button).hovered.get(next).copied() {
            execute(scene, Some(own), EventTriggerType::PointerExit, Some(button));
            next += 1;
        }
        scene.event_system().pointer(button).hovered.clear();
    }
    let Some(target) = target else {
        scene.event_system().pointer(button).pointer_enter = None;
        return;
    };
    if before == Some(target) {
        return;
    }
    let above_the_target = scene.board().with_all_above(target);
    let above_before = before.map_or(vec![], |own| scene.board().with_all_above(own));
    let common_root = above_before.iter().find(|own| above_the_target.contains(own)).copied();
    for own in above_before.into_iter().take_while(|own| Some(*own) != common_root) {
        execute(scene, Some(own), EventTriggerType::PointerExit, Some(button));
        let hovered = &mut scene.event_system().pointer(button).hovered;
        if let Some(place) = hovered.iter().position(|other| *other == own) {
            hovered.remove(place);
        }
    }
    scene.event_system().pointer(button).pointer_enter = Some(target);
    for own in above_the_target.into_iter().take_while(|own| Some(*own) != common_root) {
        execute(scene, Some(own), EventTriggerType::PointerEnter, Some(button));
        scene.event_system().pointer(button).hovered.push(own);
    }
}
