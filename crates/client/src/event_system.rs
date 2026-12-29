use glam::{Mat4, Vec2};
use sf_maps::draw::Click;

use crate::board::Board;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveDirection {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Debug, Default)]
pub struct EventSystem {
    current_selected: Option<usize>,
    has_selection: Option<usize>,
    pointer_enter: Option<usize>,
    pointer_press: Option<usize>,
    pending: Vec<Click>,
}

impl EventSystem {
    pub fn current_selected(&self) -> Option<usize> {
        self.current_selected
    }

    pub fn set_selected(&mut self, board: &mut Board, element: Option<usize>) {
        if self.current_selected != element {
            self.queue(self.current_selected, board, false);
            self.queue(element, board, true);
            (self.current_selected, self.has_selection) = (element, element);
        }
        self.show(board);
    }

    pub fn deselect(&mut self, board: &mut Board, buttons: &[usize]) {
        self.queue(self.current_selected.filter(|own| buttons.contains(own)), board, false);
        self.has_selection = self.has_selection.filter(|own| !buttons.contains(own));
        self.show(board);
    }

    pub fn take_events(&mut self) -> Vec<Click> {
        std::mem::take(&mut self.pending)
    }

    fn queue(&mut self, element: Option<usize>, board: &Board, select: bool) {
        let Some(element) = element else { return };
        let Some(button) = board.button(element) else { return };
        let calls = if select { &button.on_select } else { &button.on_deselect };
        self.pending.extend(calls.iter().map(|call| Click {
            element: Some(element),
            method: call.method.clone(),
            flag: call.flag,
        }));
    }

    pub fn point_at(&mut self, board: &mut Board, cursor: Vec2, clip_from_world: Mat4, size: [u32; 2]) {
        self.pointer_enter =
            board.hit_test(cursor, clip_from_world, size).and_then(|element| board.button_above(element));
        self.show(board);
    }

    pub fn press(&mut self, board: &mut Board) {
        self.pointer_press = self.pointer_enter;
        self.set_selected(board, self.pointer_enter);
    }

    pub fn release(&mut self, board: &mut Board) -> Option<usize> {
        let clicked = self.pointer_press.take().filter(|pressed| self.pointer_enter == Some(*pressed));
        self.show(board);
        clicked
    }

    pub fn move_selection(&mut self, board: &mut Board, direction: MoveDirection) {
        let Some(button) = self.current_selected.and_then(|element| board.button(element)) else { return };
        let next = match direction {
            MoveDirection::Up => button.neighbours.up,
            MoveDirection::Down => button.neighbours.down,
            MoveDirection::Left => button.neighbours.left,
            MoveDirection::Right => button.neighbours.right,
        };
        if next.is_some() {
            self.set_selected(board, next);
        }
    }

    fn show(&self, board: &mut Board) {
        for element in board.buttons_in(0) {
            let own = Some(element);
            let is_inside = self.pointer_enter == own;
            let is_down = self.pointer_press == own;
            let is_pointed_at = if is_down { !is_inside } else { is_inside && self.pointer_press.is_none() };
            let Some(button) = board.button(element) else { continue };
            let color = if is_down && is_inside {
                button.pressed
            } else if self.has_selection == own || is_pointed_at {
                button.highlighted
            } else {
                button.normal
            };
            board.tint(button.graphic, color);
        }
    }
}
