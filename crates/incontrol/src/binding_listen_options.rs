use crate::{BindingSource, PlayerAction};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoundBinding {
    Take,
    Ignore,
    StopListening,
}

#[derive(Clone, Copy, Debug)]
pub struct BindingListenOptions {
    pub include_controllers: bool,
    pub include_unknown_controllers: bool,
    pub include_non_standard_controls: bool,
    pub include_mouse_buttons: bool,
    pub include_keys: bool,
    pub include_modifiers_as_first_class_keys: bool,
    pub max_allowed_bindings: usize,
    pub max_allowed_bindings_per_type: usize,
    pub allow_duplicate_bindings_per_set: bool,
    pub unset_duplicate_bindings_on_set: bool,
    pub reject_redundant_bindings: bool,
    pub replace_binding: Option<BindingSource>,
    pub on_binding_found: Option<fn(&PlayerAction, &BindingSource) -> FoundBinding>,
}

impl Default for BindingListenOptions {
    fn default() -> Self {
        Self {
            include_controllers: true,
            include_unknown_controllers: false,
            include_non_standard_controls: true,
            include_mouse_buttons: false,
            include_keys: true,
            include_modifiers_as_first_class_keys: false,
            max_allowed_bindings: 0,
            max_allowed_bindings_per_type: 0,
            allow_duplicate_bindings_per_set: false,
            unset_duplicate_bindings_on_set: false,
            reject_redundant_bindings: false,
            replace_binding: None,
            on_binding_found: None,
        }
    }
}

impl BindingListenOptions {
    pub(crate) fn call_on_binding_found(&self, action: &PlayerAction, source: &BindingSource) -> FoundBinding {
        self.on_binding_found.map_or(FoundBinding::Take, |decide| decide(action, source))
    }
}
