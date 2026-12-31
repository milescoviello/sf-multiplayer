use std::ops::Deref;

use crate::utility::value_from_sides;
use crate::{ActionIndex, BindingSourceType, Listeners, PlayerAction, Tick, TwoAxisInputControl, UserData};

#[derive(Clone, Copy, Debug)]
pub struct Directions {
    pub negative_x: ActionIndex,
    pub positive_x: ActionIndex,
    pub negative_y: ActionIndex,
    pub positive_y: ActionIndex,
}

#[derive(Clone, Debug)]
pub struct PlayerTwoAxisAction {
    axes: TwoAxisInputControl,
    actions: Directions,
    pub last_input_type: BindingSourceType,
    pub user_data: UserData,
    pub on_last_input_type_changed: Listeners,
    pub invert_x_axis: bool,
    pub invert_y_axis: bool,
}

impl Deref for PlayerTwoAxisAction {
    type Target = TwoAxisInputControl;

    fn deref(&self) -> &TwoAxisInputControl {
        &self.axes
    }
}

impl PlayerTwoAxisAction {
    pub(crate) fn new(actions: Directions) -> Self {
        Self {
            axes: TwoAxisInputControl::raw(),
            actions,
            last_input_type: BindingSourceType::None,
            user_data: None,
            on_last_input_type_changed: Listeners::default(),
            invert_x_axis: false,
            invert_y_axis: false,
        }
    }

    pub(crate) fn clear_input_state(&mut self) {
        self.axes.clear_input_state();
    }

    pub(crate) fn update(&mut self, actions: &[PlayerAction], tick: Tick) {
        let Directions { negative_x, positive_x, negative_y, positive_y } = self.actions;
        let sides = [negative_x, positive_x, negative_y, positive_y].map(|index| &actions[index.0]);
        for action in sides {
            self.process_action_update(action);
        }
        let [negative_x, positive_x, negative_y, positive_y] = sides.map(|action| action.value());
        let between = |negative, positive, inverted| {
            if inverted { value_from_sides(positive, negative) } else { value_from_sides(negative, positive) }
        };
        let x = between(negative_x, positive_x, self.invert_x_axis);
        let y = between(negative_y, positive_y, tick.invert_y_axis || self.invert_y_axis);
        self.axes.update_with_axes(x, y, tick);
    }

    fn process_action_update(&mut self, action: &PlayerAction) {
        if action.update_tick() > self.axes.update_tick() {
            self.axes.set_update_tick(action.update_tick());
            let input_type = action.last_input.input_type;
            if input_type != self.last_input_type {
                self.last_input_type = input_type;
                self.on_last_input_type_changed.tell(input_type);
            }
        }
    }
}
