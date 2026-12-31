use sf_runtime::single_to_string;

use super::{GREEN, Gui, LINE, Look, RED, Spin, WHITE, half_way, line};
use crate::{
    ActionIndex, BindingChange, BindingSource, BindingSourceRejectionType, Bound, Directions, FoundBinding, Input,
    InputControlType, InputDevice, InputManager, Key, Mouse, PlayerAction, PlayerActionSet, PlayerActionSetId, Rect,
    TwoAxisActionIndex,
};

#[derive(Clone, Copy, Debug)]
struct PlayerActions {
    set: PlayerActionSetId,
    fire: ActionIndex,
    jump: ActionIndex,
    moves: TwoAxisActionIndex,
}

impl PlayerActions {
    fn create_with_default_bindings(manager: &mut InputManager) -> Self {
        let mut set = PlayerActionSet::default();
        let names = ["Fire", "Jump", "Move Left", "Move Right", "Move Up", "Move Down"];
        let [fire, jump, left, right, up, down] = names.map(|name| set.create_player_action(name, manager));
        let directions = Directions { negative_x: left, positive_x: right, negative_y: down, positive_y: up };
        let moves = set.create_two_axis_player_action(directions);
        let defaults: [(ActionIndex, BindingSource); 22] = [
            (fire, Key::A.into()),
            (fire, InputControlType::Action1.into()),
            (fire, Mouse::LeftButton.into()),
            (jump, Key::Space.into()),
            (jump, InputControlType::Action3.into()),
            (jump, InputControlType::Back.into()),
            (up, Key::UpArrow.into()),
            (down, Key::DownArrow.into()),
            (left, Key::LeftArrow.into()),
            (right, Key::RightArrow.into()),
            (left, InputControlType::LeftStickLeft.into()),
            (right, InputControlType::LeftStickRight.into()),
            (up, InputControlType::LeftStickUp.into()),
            (down, InputControlType::LeftStickDown.into()),
            (left, InputControlType::DPadLeft.into()),
            (right, InputControlType::DPadRight.into()),
            (up, InputControlType::DPadUp.into()),
            (down, InputControlType::DPadDown.into()),
            (up, Mouse::PositiveY.into()),
            (down, Mouse::NegativeY.into()),
            (left, Mouse::NegativeX.into()),
            (right, Mouse::PositiveX.into()),
        ];
        for (action, source) in defaults {
            set.action_mut(action).add_default_binding(source);
        }
        set.listen_options.include_unknown_controllers = true;
        set.listen_options.max_allowed_bindings = 4;
        set.listen_options.on_binding_found = Some(stops_at_escape);
        Self { set: manager.attach_player_action_set(set), fire, jump, moves }
    }
}

fn stops_at_escape(_: &PlayerAction, binding: &BindingSource) -> FoundBinding {
    let is_escape = *binding == BindingSource::from(Key::Escape);
    if is_escape { FoundBinding::StopListening } else { FoundBinding::Take }
}

fn name_with_the_device(binding: &Bound, device: Option<&InputDevice>) -> String {
    if binding.lacks_an_action() {
        return ": ".to_owned();
    }
    format!("{}: {}", binding.source.device_name(device), binding.source.name(device))
}

fn name_of(reason: BindingSourceRejectionType) -> String {
    format!("{reason:?}")
}

#[derive(Clone, Debug)]
pub struct BindingsExample {
    actions: PlayerActions,
    pub save_data: Option<String>,
}

const TO_LISTEN: &str = "+";

impl BindingsExample {
    pub fn on_enable(manager: &mut InputManager, kept: Option<&str>) -> Self {
        let mut own = Self { actions: PlayerActions::create_with_default_bindings(manager), save_data: None };
        own.load_bindings(manager, kept);
        own
    }

    pub fn on_disable(&self, manager: &mut InputManager) {
        manager.detach_player_action_set(self.actions.set);
    }

    pub fn update(&self, manager: &InputManager, delta_time: f32) -> Option<Look> {
        let set = manager.player_action_set(self.actions.set)?;
        let lean = set.two_axis_action(self.actions.moves).value();
        let a = if set.action(self.actions.fire).is_pressed() { RED } else { WHITE };
        let b = if set.action(self.actions.jump).is_pressed() { GREEN } else { WHITE };
        Some(Look { spin: Some(Spin::new(delta_time, lean.x, lean.y)), color: half_way(a, b) })
    }

    fn save_bindings(&mut self, manager: &mut InputManager, kept: &mut Option<String>) {
        if let Some(set) = manager.player_action_set_mut(self.actions.set) {
            self.save_data = Some(set.save());
            kept.clone_from(&self.save_data);
        }
    }

    fn load_bindings(&mut self, manager: &mut InputManager, kept: Option<&str>) {
        if let (Some(kept), Some(set)) = (kept, manager.player_action_set_mut(self.actions.set)) {
            self.save_data = Some(kept.to_owned());
            if let Err(problem) = set.load(kept) {
                manager.logs.log_to_the_engine(crate::LogMessageType::Error, problem.to_string());
            }
        }
    }

    pub fn take_the_logs(&self, manager: &mut InputManager) -> Vec<String> {
        let changes = manager.player_action_set_mut(self.actions.set).map(PlayerActionSet::take_binding_changes);
        let set = manager.player_action_set(self.actions.set);
        let told = |change| match change {
            BindingChange::Added(action, own) => {
                let device = set.and_then(|set| set.action(action).device()).and_then(|id| manager.device(id));
                format!("Binding added... {}", name_with_the_device(&own, device))
            }
            BindingChange::Rejected(_, _, reason) => format!("Binding rejected... {}", name_of(reason)),
        };
        changes.into_iter().flatten().map(told).collect()
    }

    pub fn on_gui(
        &mut self,
        manager: &mut InputManager,
        kept: &mut Option<String>,
        input: &impl Input,
        gui: &mut impl Gui,
    ) -> Option<()> {
        let set = manager.player_action_set(self.actions.set)?;
        let (last, count) = (set.last_input, set.actions().len());
        let mut top = 10.0;
        let lasts = [
            format!("Last Input Type: {:?}", last.input_type),
            format!("Last Device Class: {:?}", last.device_class),
            format!("Last Device Style: {:?}", last.device_style),
        ];
        for text in lasts {
            gui.label(line(10.0, top, 300.0), &text);
            top += LINE;
        }
        for action in (0..count).map(ActionIndex) {
            top = self.show_the_action(action, top, manager, input, gui)?;
        }
        let place = |left: f32| Rect { x: left, y: top + 3.0, width: 50.0, height: 22.0 };
        if gui.button(place(20.0), "Load") {
            self.load_bindings(manager, kept.as_deref());
        }
        if gui.button(place(80.0), "Save") {
            self.save_bindings(manager, kept);
        }
        if gui.button(place(140.0), "Reset")
            && let Some(set) = manager.player_action_set_mut(self.actions.set)
        {
            set.reset();
        }
        Some(())
    }

    fn show_the_action(
        &self,
        action: ActionIndex,
        mut top: f32,
        manager: &mut InputManager,
        input: &impl Input,
        gui: &mut impl Gui,
    ) -> Option<f32> {
        let id = self.actions.set;
        let set = manager.player_action_set(id)?;
        let own = set.action(action);
        let listens = if set.is_listening_for_binding(action) { " (Listening)" } else { "" };
        let text = format!("{}{listens} = {}", own.name, single_to_string(own.value()));
        gui.label(line(10.0, top, 500.0), &text);
        top += LINE;
        let button = |left: f32, width: f32, top: f32| Rect { x: left, y: top + 3.0, width, height: 17.0 };
        for index in 0..own.bindings().len() {
            let own = manager.player_action_set(id)?.action(action);
            let binding = *own.bindings().get(index)?;
            let source = binding.source;
            let device = own.device().and_then(|id| manager.device(id));
            gui.label(line(75.0, top, 300.0), &name_with_the_device(&binding, device));
            if gui.button(button(20.0, 20.0, top), "-") {
                if !binding.to_this_action {
                    return None;
                }
                manager.player_action_set_mut(id)?.action_mut(action).remove_binding(&source);
            }
            if gui.button(button(45.0, 20.0, top), TO_LISTEN) {
                manager.listen_for_binding(id, action, Some(source), input);
            }
            top += LINE;
        }
        if gui.button(button(20.0, 20.0, top), TO_LISTEN) {
            manager.listen_for_binding(id, action, None, input);
        }
        if gui.button(button(50.0, 50.0, top), "Reset") {
            manager.player_action_set_mut(id)?.action_mut(action).reset_bindings();
        }
        Some(top + 25.0)
    }
}
