use crate::action::Action;
use crate::editor::{Done, Editor, Engine};
use crate::editor_ui_base::{EditorUIBase, WindowOpen};
use crate::input::Input;
use crate::publishing::Steam;
use crate::resources_manager::ResourcesManager;
use crate::scene::Scene;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeButton {
    Theme,
    GoLeft,
    GoRight,
}

#[derive(Clone, Debug, Default)]
pub struct ThemeButtonsUI {
    pub theme_text: String,
    base: EditorUIBase,
    themes: Vec<String>,
    theme_index: usize,
    on_theme_changed: Vec<Action>,
}

impl ThemeButtonsUI {
    pub fn start(resources: &ResourcesManager) -> Self {
        let mut own = Self { themes: Self::init_themes(resources), ..Self::default() };
        own.update_theme_text();
        own
    }

    pub fn add_on_theme_changed_action(&mut self, action: Action) {
        self.on_theme_changed.push(action);
    }

    pub fn click(
        button: ThemeButton,
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Done {
        let can_use_mouse = editor.managers.inputs.can_use_mouse();
        if !editor.theme_buttons.base.validate(WindowOpen::None, can_use_mouse) {
            return Ok(());
        }
        match button {
            ThemeButton::Theme => Self::on_theme_button_clicked(editor, engine),
            ThemeButton::GoLeft => Self::on_left_button_clicked(editor, engine),
            ThemeButton::GoRight => Self::on_right_button_clicked(editor, engine),
        }
    }

    fn init_themes(resources: &ResourcesManager) -> Vec<String> {
        (0..resources.get_number_of_themes()).map(|index| resources.get_theme_name(index).to_owned()).collect()
    }

    pub fn set_new_theme(index: usize, editor: &mut Editor, scene: &mut impl Scene) {
        editor.theme_buttons.theme_index = index;
        editor.theme_buttons.update_theme_text();
        let managers = &mut editor.managers;
        editor.themes.set_new_background(index, &mut managers.levels, &managers.resources, scene);
    }

    fn update_theme_text(&mut self) {
        self.theme_text.clone_from(&self.themes[self.theme_index]);
    }

    pub fn on_theme_button_clicked(
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Done {
        let managers = &mut editor.managers;
        crate::theme_handler::ThemeHandler::generate_new_theme_props(
            &mut managers.levels,
            &managers.resources,
            engine.scene,
        )
    }

    pub fn on_right_button_clicked(
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Done {
        editor.theme_buttons.increment_index();
        editor.theme_buttons.update_theme_text();
        Self::change_the_theme(editor, engine)
    }

    pub fn on_left_button_clicked(
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Done {
        editor.theme_buttons.decrement_index();
        editor.theme_buttons.update_theme_text();
        Self::change_the_theme(editor, engine)
    }

    fn increment_index(&mut self) {
        self.theme_index = (self.theme_index + 1) % self.themes.len();
    }

    fn decrement_index(&mut self) {
        self.theme_index = self.theme_index.checked_sub(1).unwrap_or(self.themes.len() - 1);
    }

    fn change_the_theme(editor: &mut Editor, engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>) -> Done {
        let (index, managers) = (editor.theme_buttons.theme_index, &mut editor.managers);
        editor.themes.change_background(index, &mut managers.levels, &managers.resources, engine.scene)?;
        editor.hear(editor.theme_buttons.on_theme_changed.clone(), engine)
    }
}
