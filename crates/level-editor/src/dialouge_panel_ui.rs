use crate::action::Action;
use crate::editor::{Done, Editor, Engine};
use crate::error::EditorError;
use crate::input::Input;
use crate::publishing::Steam;
use crate::scene::{Scene, Thing};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Deed {
    Nothing,
    DontOverwrite,
    Save(String),
    ClearTheLevel,
    LetUseTheInputs,
    Load { level_name: String, publish_id: Option<u64> },
    Delete(String),
    Unsubscribe(u64),
    PublishNew(String),
    PublishUpdate(String),
    OpenWebPage(String),
    Quit,
}

#[derive(Clone, Debug, Default)]
pub struct Choice {
    pub message: String,
    pub yes: Option<(Deed, &'static str)>,
    pub no: Option<(Deed, &'static str)>,
    pub cancel: Option<(Deed, &'static str)>,
}

#[derive(Clone, Debug)]
pub struct PanelButton {
    pub thing: Thing,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct DialougePanelUI {
    pub panel: Thing,
    pub question_text: String,
    pub yes_button: PanelButton,
    pub no_button: PanelButton,
    pub cancel_button: PanelButton,
    yes_action: Option<Deed>,
    no_action: Option<Deed>,
    cancel_action: Option<Deed>,
    on_clicked: Vec<Action>,
    on_clicked_no: Vec<Action>,
}

impl DialougePanelUI {
    pub fn new(panel: Thing, [yes, no, cancel]: [Thing; 3]) -> Self {
        let [yes_button, no_button, cancel_button] =
            [yes, no, cancel].map(|thing| PanelButton { thing, text: String::new() });
        Self {
            panel,
            question_text: String::new(),
            yes_button,
            no_button,
            cancel_button,
            yes_action: None,
            no_action: None,
            cancel_action: None,
            on_clicked: vec![],
            on_clicked_no: vec![],
        }
    }

    pub fn awake(&self, is_open: &mut bool, scene: &mut impl Scene) {
        if self.is_showing(scene) {
            self.hide(is_open, scene);
        }
    }

    pub fn add_on_clicked_no_action(&mut self, action: Action) {
        self.on_clicked_no.push(action);
    }

    pub fn add_on_click_action(&mut self, action: Action) {
        self.on_clicked.push(action);
    }

    pub fn prompt(&mut self, message: String, ok_action: Deed, is_open: &mut bool, scene: &mut impl Scene) {
        let choice = Choice { message, yes: Some((ok_action, "Ok")), ..Choice::default() };
        self.give_choice(choice, is_open, scene);
    }

    pub fn message(&mut self, message: &str, is_open: &mut bool, scene: &mut impl Scene) {
        self.give_choice(Choice { message: message.to_owned(), ..Choice::default() }, is_open, scene);
    }

    pub fn hide_message(&self, is_open: &mut bool, scene: &mut impl Scene) {
        self.hide(is_open, scene);
    }

    pub fn give_choice(&mut self, choice: Choice, is_open: &mut bool, scene: &mut impl Scene) {
        self.reset_all_actions();
        self.hide_all_buttons(scene);
        self.question_text = choice.message;
        let offered = [
            (choice.yes, &mut self.yes_action, &mut self.yes_button),
            (choice.no, &mut self.no_action, &mut self.no_button),
            (choice.cancel, &mut self.cancel_action, &mut self.cancel_button),
        ];
        for (offer, action, button) in offered {
            if let Some((deed, text)) = offer {
                *action = Some(deed);
                text.clone_into(&mut button.text);
                scene.set_active(button.thing, true);
            }
        }
        self.show(is_open, scene);
    }

    fn hide_all_buttons(&self, scene: &mut impl Scene) {
        for button in [&self.yes_button, &self.no_button, &self.cancel_button] {
            scene.set_active(button.thing, false);
        }
    }

    fn reset_all_actions(&mut self) {
        self.yes_action = None;
        self.no_action = None;
        self.cancel_action = None;
    }

    pub fn on_cancel_button_clicked(
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Done {
        engine.scene.info("Calling Cancel Button Callback!");
        let own = &editor.dialouge_panel;
        let (deed, then) = (own.cancel_action.clone(), own.on_clicked.clone());
        Self::do_and_tell(deed, then, editor, engine)
    }

    pub fn on_no_button_clicked(
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Done {
        engine.scene.info("Calling No Button Callback!");
        let own = &editor.dialouge_panel;
        let (deed, then) = (own.no_action.clone(), own.on_clicked_no.clone());
        Self::do_and_tell(deed, then, editor, engine)
    }

    pub fn on_yes_button_clicked(
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Done {
        engine.scene.info("Calling Yes Button Callback!");
        let own = &editor.dialouge_panel;
        let (deed, then) = (own.yes_action.clone(), own.on_clicked.clone());
        Self::do_and_tell(deed, then, editor, engine)
    }

    fn do_and_tell(
        deed: Option<Deed>,
        then: Vec<Action>,
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Done {
        editor.dialouge_panel.hide(&mut editor.managers.is_dialouge_panel_open, engine.scene);
        editor.carry_out(deed.ok_or(EditorError::Gone("answer"))?, engine)?;
        editor.hear(then, engine)
    }

    pub fn is_showing(&self, scene: &impl Scene) -> bool {
        scene.is_active_in_hierarchy(self.panel)
    }

    fn hide(&self, is_open: &mut bool, scene: &mut impl Scene) {
        scene.info("Hiding");
        scene.set_active(self.panel, false);
        *is_open = false;
    }

    fn show(&self, is_open: &mut bool, scene: &mut impl Scene) {
        scene.info("Showing");
        scene.set_active(self.panel, true);
        *is_open = true;
    }
}
