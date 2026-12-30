use sf_maps::draw::EventTriggerType;

use super::selectable::{self, reacts_to};
use super::{InputButton, MoveDirection, Scene};

pub(super) fn execute(
    scene: &mut impl Scene,
    target: Option<usize>,
    event: EventTriggerType,
    by: Option<InputButton>,
) -> bool {
    let Some(target) = target.filter(|target| can_handle_event(scene, *target, event)) else { return false };
    if reacts_to(scene.board(), target, event) {
        selectable::react(scene, target, event, by);
    }
    call_the_trigger(scene, target, event);
    true
}

pub(super) fn execute_move(scene: &mut impl Scene, target: usize, direction: MoveDirection) {
    if can_handle_event(scene, target, EventTriggerType::Move) {
        if scene.board().button(target).is_some() {
            selectable::on_move(scene, target, direction);
        }
        call_the_trigger(scene, target, EventTriggerType::Move);
    }
}

fn call_the_trigger(scene: &mut impl Scene, target: usize, event: EventTriggerType) {
    let triggers = scene.board().triggers(target).into_iter().flatten().filter(|own| own.event == event);
    let calls: Vec<_> = triggers.flat_map(|own| own.calls.clone()).collect();
    for call in calls {
        scene.call(&call);
    }
}

fn can_handle_event(scene: &mut impl Scene, element: usize, event: EventTriggerType) -> bool {
    let board = scene.board();
    board.is_seen(element) && (reacts_to(board, element, event) || board.triggers(element).is_some())
}

pub(super) fn execute_hierarchy(
    scene: &mut impl Scene,
    root: Option<usize>,
    event: EventTriggerType,
    by: InputButton,
) -> Option<usize> {
    let chain: Vec<usize> = root.map_or(vec![], |root| scene.board().with_all_above(root));
    chain.into_iter().find(|element| execute(scene, Some(*element), event, Some(by)))
}

pub(super) fn get_event_handler(scene: &mut impl Scene, root: Option<usize>, event: EventTriggerType) -> Option<usize> {
    let chain: Vec<usize> = root.map_or(vec![], |root| scene.board().with_all_above(root));
    chain.into_iter().find(|element| can_handle_event(scene, *element, event))
}
