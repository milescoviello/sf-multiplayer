use crate::action::Action;
use crate::editor_tools_ui::EditorToolsUI;
use crate::input::Input;
use crate::level_editor_input_manager::LevelEditorInputManager;
use crate::level_manager::LevelManager;
use crate::level_tools_handler::LevelToolsHandler;
use crate::resources_manager::ResourcesManager;
use crate::scene::Scene;

#[derive(Clone, Debug)]
pub struct Managers {
    pub levels: LevelManager,
    pub resources: ResourcesManager,
    pub tools: LevelToolsHandler,
    pub inputs: LevelEditorInputManager,
    pub tools_ui: EditorToolsUI,
    pub current_selected_weapon: i32,
    pub is_dialouge_panel_open: bool,
}

pub struct Frame<'a, S: Scene, I: Input> {
    pub managers: &'a mut Managers,
    pub input: &'a I,
    pub scene: &'a mut S,
    pub outside: &'a mut dyn FnMut(Action, &mut S),
}
