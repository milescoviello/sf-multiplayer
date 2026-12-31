use crate::action::Action;
use crate::scene::{Scene, yes_or_no};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ToolState {
    Placing,
    #[default]
    Dragging,
    WeaponPlacing,
}

#[derive(Clone, Debug, Default)]
pub struct LevelToolsHandler {
    tool_state: ToolState,
    is_mirroring: bool,
    is_mirroring_rotation: bool,
    is_snapping: bool,
    on_mirror_changed: Vec<Action>,
    on_snap_changed: Vec<Action>,
    on_tool_changed: Vec<Action>,
}

impl LevelToolsHandler {
    pub fn current_tool_state(&self) -> ToolState {
        self.tool_state
    }

    pub fn is_mirroring(&self) -> bool {
        self.is_mirroring
    }

    pub fn is_mirroring_rotation(&self) -> bool {
        self.is_mirroring_rotation
    }

    pub fn is_snapping(&self) -> bool {
        self.is_snapping
    }

    pub fn clear_actions(&mut self) {
        self.on_mirror_changed.clear();
        self.on_snap_changed.clear();
        self.on_tool_changed.clear();
    }

    pub fn add_on_mirror_action(&mut self, action: Action) {
        self.on_mirror_changed.push(action);
    }

    pub fn add_on_snap_action(&mut self, action: Action) {
        self.on_snap_changed.push(action);
    }

    pub fn add_on_tool_action(&mut self, action: Action) {
        self.on_tool_changed.push(action);
    }

    #[must_use]
    pub fn set_new_tool_state(&mut self, new: ToolState, scene: &mut impl Scene) -> Vec<(Action, ToolState)> {
        let before = std::mem::replace(&mut self.tool_state, new);
        if before == new {
            return vec![];
        }
        scene.info(format!("New toolstate: {new:?}"));
        self.on_tool_changed.iter().map(|action| (*action, before)).collect()
    }

    #[must_use]
    pub fn set_new_mirror_state(&mut self, is_mirroring: bool, scene: &mut impl Scene) -> Vec<Action> {
        if is_mirroring == self.is_mirroring {
            return vec![];
        }
        self.is_mirroring = is_mirroring;
        scene.info(format!("Setting New Mirror State: {}", yes_or_no(is_mirroring)));
        self.on_mirror_changed.clone()
    }

    pub fn set_new_mirror_rotation_state(&mut self, is_mirroring: bool) {
        self.is_mirroring_rotation = is_mirroring;
    }

    #[must_use]
    pub fn set_new_snap_state(&mut self, is_snapping: bool, scene: &mut impl Scene) -> Vec<Action> {
        if is_snapping == self.is_snapping {
            return vec![];
        }
        self.is_snapping = is_snapping;
        scene.info(format!("Setting New SNap State: {}", yes_or_no(is_snapping)));
        self.on_snap_changed.clone()
    }

    pub fn destruct(&mut self) {
        self.is_snapping = false;
        self.is_mirroring = false;
    }
}
