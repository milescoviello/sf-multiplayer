use sf_maps::draw::Button;
use sf_physics::script::lerp;

use super::Board;

pub type Color = [f32; 4];

const WHITE: Color = [1.0; 4];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum SelectionState {
    #[default]
    Normal,
    Highlighted,
    Pressed,
    Disabled,
}

#[derive(Clone, Copy, Debug)]
pub struct Selectable {
    pub is_on: bool,
    pub is_pointer_inside: bool,
    pub is_pointer_down: bool,
    pub has_selection: bool,
    pub is_an_input_field: bool,
    pub has_done_focus_transition: bool,
    state: SelectionState,
}

impl Selectable {
    pub fn of(button: &Button) -> Self {
        Self {
            is_on: button.toggle.is_some_and(|toggle| toggle.is_on),
            is_pointer_inside: false,
            is_pointer_down: false,
            has_selection: false,
            is_an_input_field: false,
            has_done_focus_transition: false,
            state: SelectionState::Normal,
        }
    }

    fn is_highlighted(self, is_the_pressed_one: Option<Pressed>) -> bool {
        let is_pointed_at = match is_the_pressed_one {
            Some(Pressed::ThisOne) => self.is_pointer_down != self.is_pointer_inside,
            Some(Pressed::Nothing) => !self.is_pointer_down && self.is_pointer_inside,
            Some(Pressed::Another) => false,
            None => self.is_pointer_inside,
        };
        self.has_selection || is_pointed_at
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    ThisOne,
    Another,
    Nothing,
}

#[derive(Clone, Copy, Debug)]
struct ColorTween {
    start_color: Color,
    target_color: Color,
    only_alpha: bool,
    duration: f32,
    elapsed_time: f32,
}

impl ColorTween {
    fn value(&self, percentage: f32) -> Color {
        const ALPHA: usize = 3;
        std::array::from_fn(|part| {
            let start = self.start_color[part];
            if self.only_alpha && part != ALPHA { start } else { lerp(start, self.target_color[part], percentage) }
        })
    }
}

#[derive(Clone, Copy, Debug)]
enum Doing {
    Fade(ColorTween),
    FinishSubmit { elapsed_time: f32 },
}

#[derive(Clone, Copy, Debug)]
struct Routine {
    element: usize,
    since_frame: u64,
    doing: Doing,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Reactions {
    frame: u64,
    unscaled_seconds: f32,
    routines: Vec<Routine>,
    enabled: Vec<usize>,
}

impl Reactions {
    pub(super) fn with_numbers(&self, now: impl Fn(usize) -> Option<usize>) -> Self {
        let routines = self.routines.iter().filter_map(|own| Some(Routine { element: now(own.element)?, ..*own }));
        let enabled = self.enabled.iter().filter_map(|own| now(*own));
        Self { routines: routines.collect(), enabled: enabled.collect(), ..*self }
    }
}

impl Board {
    pub fn begin_a_frame(&mut self, unscaled_seconds: f32) {
        self.reactions.frame += 1;
        self.reactions.unscaled_seconds = unscaled_seconds;
    }

    pub(super) fn go_on_with_the_fades(&mut self) {
        let frame = self.reactions.frame;
        while let Some(next) = self.reactions.routines.iter().position(|own| own.since_frame < frame) {
            let Routine { element, doing, .. } = self.reactions.routines.remove(next);
            self.go_on(element, doing);
        }
    }

    fn go_on(&mut self, element: usize, doing: Doing) {
        let unscaled_seconds = self.reactions.unscaled_seconds;
        let doing = match doing {
            Doing::Fade(mut tween) if tween.elapsed_time < tween.duration => {
                tween.elapsed_time += unscaled_seconds;
                self.states[element].tint = tween.value((tween.elapsed_time / tween.duration).clamp(0.0, 1.0));
                Doing::Fade(tween)
            }
            Doing::Fade(tween) => {
                self.states[element].tint = tween.value(1.0);
                return;
            }
            Doing::FinishSubmit { elapsed_time } => {
                let Some(button) = self.button(element) else { return };
                if elapsed_time >= button.fade_duration {
                    let state = self.selectable(element).state;
                    return self.do_state_transition(element, state, false);
                }
                Doing::FinishSubmit { elapsed_time: elapsed_time + unscaled_seconds }
            }
        };
        self.reactions.routines.push(Routine { element, since_frame: self.reactions.frame, doing });
    }

    fn cross_fade(&mut self, element: usize, target_color: Color, duration: f32, only_alpha: bool) {
        self.reactions.routines.retain(|own| own.element != element || !matches!(own.doing, Doing::Fade(_)));
        let start_color = self.states[element].tint;
        if start_color.map(f32::to_bits) == target_color.map(f32::to_bits) {
            return;
        }
        let tween = ColorTween { start_color, target_color, only_alpha, duration, elapsed_time: 0.0 };
        if self.is_seen(element) {
            self.go_on(element, Doing::Fade(tween));
        } else {
            self.states[element].tint = tween.value(1.0);
        }
    }

    pub fn color(&self, element: usize) -> Color {
        self.states[element].tint
    }

    pub fn selectable(&self, element: usize) -> &Selectable {
        self.states[element].selectable.as_ref().expect("only buttons and toggles are asked")
    }

    pub fn selectable_mut(&mut self, element: usize) -> &mut Selectable {
        self.states[element].selectable.as_mut().expect("only buttons and toggles are asked")
    }

    pub fn enabled_selectables(&self) -> &[usize] {
        &self.reactions.enabled
    }

    pub fn is_interactable(&self, element: usize) -> bool {
        self.button(element).is_some_and(|button| button.is_interactable)
    }

    pub fn set_interactable(&mut self, element: usize, is_interactable: bool) {
        if self.is_interactable(element) == is_interactable {
            return;
        }
        if let Some(button) = &mut self.screen.elements[element].button {
            button.is_interactable = is_interactable;
        }
        if is_interactable {
            self.update_selection_state(element, None);
        }
        self.show_the_state(element, false);
    }

    pub fn reacts(&self, element: usize) -> bool {
        self.is_seen(element) && self.is_interactable(element)
    }

    pub(super) fn switch_with_the_buttons(&mut self, element: usize, is_active: bool) {
        let inside = self.buttons_in(element);
        let were_seen: Vec<bool> = inside.iter().map(|own| self.is_seen(*own)).collect();
        self.states[element].rect.is_active = is_active;
        let mut routines = std::mem::take(&mut self.reactions.routines);
        routines.retain(|own| self.is_seen(own.element));
        self.reactions.routines = routines;
        for (own, was_seen) in inside.into_iter().zip(were_seen) {
            match (was_seen, self.is_seen(own)) {
                (true, false) => self.on_disable(own),
                (false, true) => self.on_enable(own),
                _ => {}
            }
        }
    }

    pub(super) fn on_enable(&mut self, element: usize) {
        self.reactions.enabled.push(element);
        let own = self.selectable_mut(element);
        own.state = if own.has_selection { SelectionState::Highlighted } else { SelectionState::Normal };
        self.show_the_state(element, true);
        self.play_effect(element, true);
    }

    fn on_disable(&mut self, element: usize) {
        self.reactions.enabled.retain(|own| *own != element);
        let own = self.selectable_mut(element);
        (own.is_pointer_inside, own.is_pointer_down, own.has_selection) = (false, false, false);
        if let Some(graphic) = self.button(element).and_then(|button| button.graphic) {
            self.cross_fade(graphic, WHITE, 0.0, false);
        }
    }

    fn show_the_state(&mut self, element: usize, instant: bool) {
        let own = self.selectable(element);
        let is_disabled = self.is_seen(element) && !self.is_interactable(element);
        self.do_state_transition(element, if is_disabled { SelectionState::Disabled } else { own.state }, instant);
    }

    fn do_state_transition(&mut self, element: usize, mut state: SelectionState, instant: bool) {
        let own = self.selectable_mut(element);
        if own.is_an_input_field && own.has_done_focus_transition {
            state = SelectionState::Highlighted;
        } else if own.is_an_input_field && state == SelectionState::Pressed {
            own.has_done_focus_transition = true;
        }
        let Some(button) = self.button(element) else { return };
        let color = match state {
            SelectionState::Normal => button.normal,
            SelectionState::Highlighted => button.highlighted,
            SelectionState::Pressed => button.pressed,
            SelectionState::Disabled => button.disabled,
        };
        let (graphic, duration) = (button.graphic, if instant { 0.0 } else { button.fade_duration });
        if let Some(graphic) = graphic.filter(|_| self.is_seen(element)) {
            self.cross_fade(graphic, color, duration, false);
        }
    }

    fn update_selection_state(&mut self, element: usize, pressed: Option<Pressed>) {
        let is_active = self.is_seen(element);
        let own = self.selectable_mut(element);
        own.state = if is_active && own.is_pointer_inside && own.is_pointer_down {
            SelectionState::Pressed
        } else if is_active && own.is_highlighted(pressed) {
            SelectionState::Highlighted
        } else {
            SelectionState::Normal
        };
    }

    pub fn show_what_changed(&mut self, element: usize, pressed: Option<Pressed>) {
        if self.reacts(element) {
            self.update_selection_state(element, pressed);
            self.show_the_state(element, false);
        }
    }

    pub fn deselect(&mut self, element: usize) {
        self.selectable_mut(element).has_selection = false;
        self.show_what_changed(element, None);
    }

    pub fn show_the_submit(&mut self, element: usize) {
        self.do_state_transition(element, SelectionState::Pressed, false);
        self.go_on(element, Doing::FinishSubmit { elapsed_time: 0.0 });
    }

    pub fn set_is_on(&mut self, element: usize, is_on: bool) -> bool {
        let has_changed = std::mem::replace(&mut self.selectable_mut(element).is_on, is_on) != is_on;
        if has_changed {
            let fades = self.button(element).and_then(|button| button.toggle).is_some_and(|toggle| toggle.fades);
            self.play_effect(element, !fades);
        }
        has_changed
    }

    fn play_effect(&mut self, element: usize, instant: bool) {
        const SECONDS: f32 = 0.1;
        let toggle = self.button(element).and_then(|button| button.toggle);
        if let Some(graphic) = toggle.and_then(|toggle| toggle.graphic) {
            let alpha = f32::from(u8::from(self.selectable(element).is_on));
            self.cross_fade(graphic, [0.0, 0.0, 0.0, alpha], if instant { 0.0 } else { SECONDS }, true);
        }
    }
}
