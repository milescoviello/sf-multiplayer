use sf_maps::draw::{Click, EventTriggerType, Navigation, Neighbours};
use sf_physics::math::{Vec3, vec3};
use sf_physics::script::{direction, dot};

use super::{InputButton, MoveDirection, Scene, set_selected_by};
use crate::board::{Board, Pressed};

const SCROLLING: [EventTriggerType; 5] = [
    EventTriggerType::Scroll,
    EventTriggerType::InitializePotentialDrag,
    EventTriggerType::BeginDrag,
    EventTriggerType::Drag,
    EventTriggerType::EndDrag,
];

pub(super) fn reacts_to(scene: &mut impl Scene, element: usize, event: EventTriggerType) -> bool {
    use EventTriggerType::{
        BeginDrag, Deselect, Drag, EndDrag, Move, PointerClick, PointerDown, PointerEnter, PointerExit, PointerUp,
        Scroll, Select, Submit,
    };
    const KNOWN: [EventTriggerType; 9] =
        [PointerEnter, PointerExit, PointerDown, PointerUp, PointerClick, Select, Deselect, Move, Submit];
    const OF_A_FIELD: [EventTriggerType; 4] = [BeginDrag, Drag, EndDrag, Scroll];
    if OF_A_FIELD.contains(&event) && scene.is_an_input_field(element) {
        return true;
    }
    let board = scene.board();
    board.button(element).is_some() && KNOWN.contains(&event)
        || SCROLLING.contains(&event) && (board.is_a_scroll_view(element) || board.is_a_scrollbar(element))
}

fn scroll(scene: &mut impl Scene, element: usize, event: EventTriggerType, by: Option<InputButton>) {
    let pointer = scene.event_system().pointer(by.unwrap_or(InputButton::Left)).clone();
    let Some(mouse) = scene.ray_through(pointer.position()).filter(|_| by == Some(InputButton::Left)) else { return };
    let board = scene.board();
    match event {
        EventTriggerType::Scroll => board.scroll(element, pointer.scroll_delta()),
        EventTriggerType::InitializePotentialDrag => board.stop_scrolling(element),
        EventTriggerType::BeginDrag => board.begin_to_drag(element, mouse),
        EventTriggerType::Drag => board.drag(element, mouse),
        EventTriggerType::EndDrag => board.end_the_drag(element),
        EventTriggerType::PointerDown => {
            board.press_the_bar(element, true);
            board.repeat_the_clicks_on_bars(mouse);
        }
        EventTriggerType::PointerUp => board.press_the_bar(element, false),
        _ => {}
    }
}

pub(super) fn react(scene: &mut impl Scene, element: usize, event: EventTriggerType, by: Option<InputButton>) {
    let is_left = by.is_none_or(|button| button == InputButton::Left);
    if scene.board().is_a_scroll_view(element) || scene.board().is_a_scrollbar(element) {
        scroll(scene, element, event, by);
    }
    let is_a_field = is_left && scene.is_an_input_field(element) && scene.board().is_interactable(element);
    match event {
        EventTriggerType::PointerEnter => scene.board().selectable_mut(element).is_pointer_inside = true,
        EventTriggerType::PointerExit => scene.board().selectable_mut(element).is_pointer_inside = false,
        EventTriggerType::Select => scene.board().selectable_mut(element).has_selection = true,
        EventTriggerType::Deselect => {
            let own = scene.board().selectable_mut(element);
            (own.has_selection, own.has_done_focus_transition) = (false, false);
        }
        EventTriggerType::PointerDown if is_left => {
            let can_be_selected = scene.board().is_interactable(element)
                && scene.board().button(element).is_some_and(|own| !matches!(own.navigation, Navigation::None));
            if can_be_selected {
                set_selected_by(scene, Some(element), by);
            }
            scene.board().selectable_mut(element).is_pointer_down = true;
            if is_a_field {
                select_letters(scene, event, by);
            }
        }
        EventTriggerType::BeginDrag | EventTriggerType::Drag | EventTriggerType::EndDrag if is_a_field => {
            return select_letters(scene, event, by);
        }
        EventTriggerType::PointerUp if is_left => scene.board().selectable_mut(element).is_pointer_down = false,
        EventTriggerType::PointerClick if is_left => return press(scene, element),
        EventTriggerType::Submit => {
            press(scene, element);
            let board = scene.board();
            if board.reacts(element) && board.button(element).is_some_and(|own| own.toggle.is_none()) {
                board.show_the_submit(element);
            }
            return;
        }
        _ => return,
    }
    let pressed = by.map(|button| match scene.event_system().pointer(button).pointer_press() {
        Some(own) if own == element => Pressed::ThisOne,
        Some(_) => Pressed::Another,
        None => Pressed::Nothing,
    });
    scene.board().show_what_changed(element, pressed);
}

fn select_letters(scene: &mut impl Scene, event: EventTriggerType, by: Option<InputButton>) {
    let position = scene.event_system().pointer(by.unwrap_or(InputButton::Left)).position();
    if let Some(mouse) = scene.ray_through(position) {
        scene.select_letters(event, mouse);
    }
}

fn press(scene: &mut impl Scene, element: usize) {
    let board = scene.board();
    if !board.reacts(element) {
        return;
    }
    let Some(button) = board.button(element) else { return };
    let calls = button.on_click.clone();
    if button.toggle.is_none() {
        for call in &calls {
            scene.call(call);
        }
        return;
    }
    let is_on = !board.selectable(element).is_on;
    board.set_is_on(element, is_on);
    for call in calls {
        scene.call(&Click { flag: is_on, ..call });
    }
}

pub(super) fn on_move(scene: &mut impl Scene, element: usize, direction: MoveDirection) {
    let board = scene.board();
    if let Some(next) = find_selectable_on(board, element, direction).filter(|next| board.is_seen(*next)) {
        set_selected_by(scene, Some(next), None);
    }
}

fn find_selectable_on(board: &Board, element: usize, to: MoveDirection) -> Option<usize> {
    let way = match to {
        MoveDirection::Up => vec3(0.0, 1.0, 0.0),
        MoveDirection::Down => vec3(0.0, -1.0, 0.0),
        MoveDirection::Left => vec3(-1.0, 0.0, 0.0),
        MoveDirection::Right => vec3(1.0, 0.0, 0.0),
    };
    match board.button(element)?.navigation {
        Navigation::Explicit(Neighbours { up, down, left, right }) => match to {
            MoveDirection::Up => up,
            MoveDirection::Down => down,
            MoveDirection::Left => left,
            MoveDirection::Right => right,
        },
        Navigation::Automatic { along, .. } if matches!(to, MoveDirection::Left | MoveDirection::Right) => {
            along.then(|| find_selectable(board, element, way)).flatten()
        }
        Navigation::Automatic { upward, .. } => upward.then(|| find_selectable(board, element, way)).flatten(),
        Navigation::None => None,
    }
}

fn find_selectable(board: &Board, element: usize, way: Vec3) -> Option<usize> {
    let from = board.point_on_the_edge(element, way);
    let toward = direction(board.turned_with(element, way));
    let mut best = (f32::NEG_INFINITY, None);
    for other in board.enabled_selectables().iter().copied().filter(|other| *other != element) {
        let can_be_reached = board.is_interactable(other)
            && board.button(other).is_some_and(|own| !matches!(own.navigation, Navigation::None));
        if !can_be_reached {
            continue;
        }
        let away = board.middle_of_the_frame(other) - from;
        let along = dot(toward, away);
        let score = along / dot(away, away);
        if along > 0.0 && score > best.0 {
            best = (score, Some(other));
        }
    }
    best.1
}
