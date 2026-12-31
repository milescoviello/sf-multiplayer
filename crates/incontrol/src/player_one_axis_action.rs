use std::ops::Deref;

use crate::utility::value_from_sides;
use crate::{ActionIndex, BindingSourceType, Listeners, OneAxisInputControl, PlayerAction, Tick, UserData};

#[derive(Clone, Debug)]
pub struct PlayerOneAxisAction {
    axis: OneAxisInputControl,
    negative_action: ActionIndex,
    positive_action: ActionIndex,
    pub last_input_type: BindingSourceType,
    pub user_data: UserData,
    pub on_last_input_type_changed: Listeners,
}

impl Deref for PlayerOneAxisAction {
    type Target = OneAxisInputControl;

    fn deref(&self) -> &OneAxisInputControl {
        &self.axis
    }
}

impl PlayerOneAxisAction {
    pub(crate) fn new(negative_action: ActionIndex, positive_action: ActionIndex) -> Self {
        let axis = OneAxisInputControl::raw();
        Self {
            axis,
            negative_action,
            positive_action,
            last_input_type: BindingSourceType::None,
            user_data: None,
            on_last_input_type_changed: Listeners::default(),
        }
    }

    pub(crate) fn clear_input_state(&mut self) {
        self.axis.clear_input_state();
    }

    pub(crate) fn update(&mut self, actions: &[PlayerAction], tick: Tick) {
        let [negative, positive] = [self.negative_action, self.positive_action].map(|index| &actions[index.0]);
        for action in [negative, positive] {
            self.process_action_update(action);
        }
        self.axis.commit_with_value(value_from_sides(negative.value(), positive.value()), tick);
    }

    fn process_action_update(&mut self, action: &PlayerAction) {
        if action.update_tick() > self.axis.update_tick() {
            self.axis.set_update_tick(action.update_tick());
            let input_type = action.last_input.input_type;
            if input_type != self.last_input_type {
                self.last_input_type = input_type;
                self.on_last_input_type_changed.tell(input_type);
            }
        }
    }
}
