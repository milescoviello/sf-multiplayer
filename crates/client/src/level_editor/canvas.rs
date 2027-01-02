use std::collections::HashMap;
use std::error::Error;

use glam::{Mat4, Vec2, Vec3};
use sf_game::tmp_input_field::KeyEvent;
use sf_level_editor::dialouge_panel_ui::DialougePanelUI;
use sf_level_editor::editor::{Done, Editor, Engine};
use sf_level_editor::editor_load_save_ui::EditorLoadSaveUI;
use sf_level_editor::editor_system_ui::EditorSystemUI;
use sf_level_editor::editor_tools_ui::EditorToolsUI;
use sf_level_editor::editor_ui_base::WindowOpen;
use sf_level_editor::editor_weapon_ui::EditorWeaponUI;
use sf_level_editor::frame::Frame;
use sf_level_editor::input::Input;
use sf_level_editor::level_creator::LevelCreator;
use sf_level_editor::opening::OpenEditor;
use sf_level_editor::populate_tool_buttons::PopulateToolButtons;
use sf_level_editor::scene::{Ray, Scene as _, Thing};
use sf_level_editor::theme_buttons_ui::{ThemeButton, ThemeButtonsUI};
use sf_level_editor::world::{Eye, World};
use sf_maps::assets::{AssetFiles, EditorScene};
use sf_maps::draw::{Art, Click, EventTriggerType, Screen};
use sf_physics::math::vec3;

use super::name_field::{Focus, NameField};
use super::surroundings::Surroundings;
use crate::board::Board;
use crate::event_system::{EventSystem, Scene};
use crate::white_text_on_hover::WhiteTextOnHover;
use crate::without_steam::WithoutSteam;

const ON_CLICK: &str = "onClick";
const SET_ACTIVE: &str = "SetActive";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wired {
    Tool(usize),
    OpensTheGuns,
    Gun(usize),
    LoadSave(WindowOpen),
    Theme(ThemeButton),
    Playtest,
    Quit,
    Yes,
    No,
    Cancel,
    Mirror,
    MirrorRotation,
    Snap,
    Audio,
    Name,
    Level(usize),
    DeletesALevel(usize),
}

struct LevelPrefab {
    button: usize,
    delete_button: usize,
    name: usize,
    workshop_icon: usize,
}

pub struct Canvas {
    pub board: Board,
    pub name_field: NameField,
    has_used_the_keys: bool,
    level_prefab: LevelPrefab,
    load_grid_animation: Thing,
    root: Thing,
    built_of: Vec<(Thing, bool)>,
    elements: HashMap<Thing, usize>,
    wired: Vec<(Thing, Wired)>,
    event_system: EventSystem,
    clicks: Vec<Click>,
    seen_by: (Mat4, [u32; 2]),
    eye: Option<Eye>,
    texts: Texts,
    white_texts: Vec<WhiteTextOnHover>,
}

struct Texts {
    theme: Thing,
    autosave: Thing,
    current_level: Thing,
    question: Thing,
}

type Opened<T> = Result<T, Box<dyn Error>>;

fn wires(scene: &EditorScene, editor: &Editor, tools: &PopulateToolButtons) -> Opened<Vec<(Thing, Wired)>> {
    let wires = [
        ("EditorLoadSaveUI", "m_SaveButton", Wired::LoadSave(WindowOpen::Save)),
        ("EditorLoadSaveUI", "m_LoadButton", Wired::LoadSave(WindowOpen::Load)),
        ("EditorLoadSaveUI", "m_UploadButton", Wired::LoadSave(WindowOpen::Upload)),
        ("EditorLoadSaveUI", "m_ClearButton", Wired::LoadSave(WindowOpen::Clear)),
        ("EditorLoadSaveUI", "m_AutoSaveButton", Wired::LoadSave(WindowOpen::Autosave)),
        ("PlaytestingUI", "m_PlaytestingButton", Wired::Playtest),
        ("EditorSystemUI", "m_QuitButton", Wired::Quit),
        ("DialougePanelUI", "m_YesButton", Wired::Yes),
        ("DialougePanelUI", "m_NoButton", Wired::No),
        ("DialougePanelUI", "m_CancelButton", Wired::Cancel),
        ("EditorToolsUI", "m_MirrorToggle", Wired::Mirror),
        ("EditorToolsUI", "m_MirrorRotationToggle", Wired::MirrorRotation),
        ("EditorToolsUI", "m_SnapToggle", Wired::Snap),
        ("EditorToolsUI", "m_AudioToggle", Wired::Audio),
        ("EditorLoadSaveUI", "m_SaveNameInputField", Wired::Name),
        ("ThemeButtonsUI", "m_ThemeButton", Wired::Theme(ThemeButton::Theme)),
        ("ThemeButtonsUI", "m_GoLeftButton", Wired::Theme(ThemeButton::GoLeft)),
        ("ThemeButtonsUI", "m_GoRightButton", Wired::Theme(ThemeButton::GoRight)),
    ];
    let wires = wires.into_iter().map(|(script, field, wired)| Ok((Thing(scene.thing(script, field)? as u32), wired)));
    let guns = editor.weapon_ui.gun_buttons.iter().enumerate().map(|(gun, button)| (button.thing, Wired::Gun(gun)));
    let tools = tools.tool_buttons.iter().enumerate().map(|(tool, button)| (button.thing, Wired::Tool(tool)));
    let opens_the_guns = (editor.weapon_ui.opens_with, Wired::OpensTheGuns);
    Ok(wires.collect::<Opened<Vec<_>>>()?.into_iter().chain(guns).chain(tools).chain([opens_the_guns]).collect())
}

impl LevelPrefab {
    fn of(scene: &EditorScene, world: &World<Surroundings>) -> Opened<Self> {
        let thing = Thing(scene.thing("EditorLoadSaveUI", "m_LevelPrefab")? as u32);
        let inside = world.things_below(thing);
        let place = |field: &str| -> Opened<usize> {
            let own = Thing(scene.thing("LevelButtonUI", field)? as u32);
            inside.iter().position(|thing| *thing == own).ok_or_else(|| format!("{field} is not in the button").into())
        };
        Ok(Self {
            button: place("m_LevelButton")?,
            delete_button: place("m_deleteButton")?,
            name: place("m_LevelNameText")?,
            workshop_icon: place("m_WorkshopIcon")?,
        })
    }
}

impl Canvas {
    pub fn of(art: &mut Art, files: &AssetFiles, scene: &EditorScene, open: &OpenEditor<Surroundings>) -> Opened<Self> {
        let OpenEditor { world, editor, tools, .. } = open;
        let root = world.roots().into_iter().find(|root| world.name(*root) == "Canvas").ok_or("there is no canvas")?;
        let thing = |script: &str, field: &str| -> Opened<Thing> { Ok(Thing(scene.thing(script, field)? as u32)) };
        let field = |field: &str| thing("TMP_InputField", field);
        let mut own = Self {
            board: Board::new(art, Screen::default()),
            has_used_the_keys: false,
            name_field: NameField::new(
                thing("EditorLoadSaveUI", "m_SaveNameInputField")?,
                [field("m_TextComponent")?, field("m_Placeholder")?],
            ),
            level_prefab: LevelPrefab::of(scene, world)?,
            load_grid_animation: thing("EditorLoadSaveUI", "m_LoadGridAnimation")?,
            root,
            built_of: vec![],
            elements: HashMap::new(),
            wired: wires(scene, editor, tools)?,
            event_system: EventSystem::default(),
            clicks: vec![],
            seen_by: (Mat4::IDENTITY, [0; 2]),
            eye: None,
            texts: Texts {
                theme: thing("ThemeButtonsUI", "m_ThemeButton")?,
                autosave: thing("EditorLoadSaveUI", "m_AutoSaveButton")?,
                current_level: thing("EditorLoadSaveUI", "m_CurrentLoadedLevelText")?,
                question: thing("DialougePanelUI", "m_Questiontext")?,
            },
            white_texts: vec![],
        };
        own.follow(art, files, open)?;
        Ok(own)
    }

    pub fn place_of(&self, thing: Thing) -> Option<(Vec3, bool)> {
        let element = *self.elements.get(&thing)?;
        Some((self.board.world_position(element), self.board.is_on(element)))
    }

    pub fn look_through(&mut self, clip_from_canvas: Mat4, eye: Eye, screen: [i32; 2]) {
        self.seen_by = (clip_from_canvas, screen.map(|side| side as u32));
        self.eye = Some(eye);
    }

    pub fn color_the_texts(&mut self) {
        let selected = self.event_system.current_selected();
        for script in &self.white_texts {
            script.update(&mut self.board, selected, self.event_system.hovered());
        }
    }

    pub fn go_on_selecting_letters(&mut self, mouse: Vec2) {
        let text = self.elements.get(&self.name_field.text()).copied();
        if let Some(mouse) = self.ray_through(mouse) {
            self.name_field.go_on_dragging(mouse, &self.board, text);
        }
    }

    pub fn take_the_keys(&mut self, keys: Vec<KeyEvent>, unscaled_time: f32) {
        self.has_used_the_keys = self.name_field.field.is_focused();
        self.name_field.take_the_keys(keys, unscaled_time);
        if let Some(element) = self.elements.get(&self.name_field.thing)
            && self.has_used_the_keys
            && !self.name_field.field.is_focused()
        {
            self.board.selectable_mut(*element).has_done_focus_transition = false;
        }
    }

    pub fn take_the_clicks(&mut self) -> Vec<Click> {
        std::mem::take(&mut self.clicks)
    }

    fn build(&mut self, art: &mut Art, files: &AssetFiles, world: &World<Surroundings>) -> Opened<()> {
        let (things, placed) = world.placed_below_all([self.root]);
        let screen = art.canvas_of(files, &placed)?;
        let before: Vec<_> = things.iter().map(|thing| self.elements.get(thing).copied()).collect();
        self.board.exchange(art, screen, &before);
        self.event_system.exchange(|old| before.iter().position(|own| *own == Some(old)));
        self.elements = things.iter().enumerate().map(|(element, thing)| (*thing, element)).collect();
        for (thing, wired) in &self.wired {
            let Some(element) = self.elements.get(thing).copied() else { continue };
            match wired {
                Wired::Name => {
                    self.board.selectable_mut(element).is_an_input_field = true;
                    self.board.add_listener(element, ON_CLICK);
                }
                Wired::Theme(_) => self.board.set_triggers(element, &[(EventTriggerType::PointerClick, ON_CLICK)]),
                Wired::Tool(_) => {}
                _ => self.board.add_listener(element, ON_CLICK),
            }
        }
        let white = things.iter().enumerate().filter(|(_, thing)| world.is_a_script_on(**thing, "WhiteTextOnHover"));
        let white = white.map(|(element, _)| {
            let text = self.board.first_label_in(element).ok_or("a button without a text")?;
            Ok(WhiteTextOnHover::start(element, text))
        });
        self.white_texts = white.collect::<Opened<_>>()?;
        Ok(())
    }

    fn write_in(&mut self, thing: Thing, text: &str) {
        let label = self.elements.get(&thing).and_then(|element| self.board.first_label_in(*element));
        if let Some(label) = label {
            self.board.write_text(label, text);
        }
    }

    fn follow_the_texts(&mut self, editor: &Editor, tools: &PopulateToolButtons) {
        for button in &tools.tool_buttons {
            self.write_in(button.thing, &button.text);
        }
        for button in &editor.weapon_ui.gun_buttons {
            self.write_in(button.thing, &button.text);
        }
        let dialog = &editor.dialouge_panel;
        for button in [&dialog.yes_button, &dialog.no_button, &dialog.cancel_button] {
            self.write_in(button.thing, &button.text);
        }
        let files = &editor.load_save_ui;
        let texts = [
            (self.texts.theme, &editor.theme_buttons.theme_text),
            (self.texts.question, &dialog.question_text),
            (self.texts.current_level, &files.current_loaded_level_text),
            (self.texts.autosave, &files.auto_save_text),
        ];
        for (thing, text) in texts.into_iter().filter(|(_, text)| !text.is_empty()) {
            self.write_in(thing, text);
        }
    }

    fn follow_the_levels(&mut self, editor: &Editor, world: &World<Surroundings>) {
        self.board.switch(self.elements[&self.load_grid_animation], editor.load_save_ui.load_grid_is_in_state1);
        for button in &editor.load_save_ui.level_buttons {
            let inside = world.things_below(button.thing);
            self.write_in(inside[self.level_prefab.name], &button.level_name_text);
            if let Some(icon) = self.elements.get(&inside[self.level_prefab.workshop_icon]) {
                self.board.set_alpha(*icon, f32::from(u8::from(button.shows_the_workshop_icon)));
            }
        }
    }

    pub fn hand_over_the_name(
        &mut self,
        OpenEditor { world, editor, .. }: &mut OpenEditor<Surroundings>,
        input: &impl Input,
    ) -> Done {
        let is_selected = self.event_system.current_selected() == self.elements.get(&self.name_field.thing).copied();
        let engine = &mut Engine { input, scene: world, steam: &mut WithoutSteam };
        let text = self.name_field.field.text.clone();
        editor.load_save_ui.save_name.clone_from(&text);
        match self.name_field.follow_the_selection(is_selected) {
            Focus::Comes => EditorLoadSaveUI::on_save_input_field_select(&text, editor, engine)?,
            Focus::Goes => EditorLoadSaveUI::on_save_input_field_de_select(&text, editor, engine)?,
            Focus::Stays => {}
        }
        Ok(())
    }

    fn wire_the_levels(&mut self, editor: &Editor, world: &World<Surroundings>) {
        self.wired.retain(|(_, wired)| !matches!(wired, Wired::Level(_) | Wired::DeletesALevel(_)));
        for (level, button) in editor.load_save_ui.level_buttons.iter().enumerate() {
            let inside = world.things_below(button.thing);
            self.wired.push((inside[self.level_prefab.button], Wired::Level(level)));
            self.wired.push((inside[self.level_prefab.delete_button], Wired::DeletesALevel(level)));
        }
    }

    fn follow_the_toggles(&mut self, tools: &EditorToolsUI) {
        for (thing, wired) in &self.wired {
            let is_on = match wired {
                Wired::Mirror => tools.mirror,
                Wired::MirrorRotation => tools.mirror_rotation,
                Wired::Snap => tools.snap,
                Wired::Audio => tools.audio,
                _ => continue,
            };
            let element = self.elements[thing];
            self.board.set_is_on(element, is_on);
            if *wired == Wired::MirrorRotation {
                self.board.set_interactable(element, tools.mirror_rotation_is_interactable);
            }
        }
    }

    pub fn follow(&mut self, art: &mut Art, files: &AssetFiles, open: &OpenEditor<Surroundings>) -> Opened<bool> {
        let OpenEditor { world, editor, tools, .. } = open;
        let things = world.things_below(self.root);
        let things: Vec<_> = things.into_iter().map(|thing| (thing, world.is_on(thing))).collect();
        let is_new = things != self.built_of;
        if is_new {
            self.wire_the_levels(editor, world);
            self.build(art, files, world)?;
            for (element, (_, is_on)) in things.iter().enumerate() {
                self.board.show(element, *is_on);
            }
            self.built_of = things;
        }
        self.follow_the_texts(editor, tools);
        self.follow_the_levels(editor, world);
        let Self { name_field, board, elements, .. } = self;
        name_field.show(board, |thing| elements.get(&thing).copied());
        self.follow_the_toggles(&editor.managers.tools_ui);
        Ok(is_new)
    }

    fn thing_of(&self, element: usize) -> Thing {
        self.built_of[element].0
    }
}

impl Scene for Canvas {
    fn event_system(&mut self) -> &mut EventSystem {
        &mut self.event_system
    }

    fn board(&mut self) -> &mut Board {
        &mut self.board
    }

    fn raycast(&mut self, position: Vec2) -> Option<usize> {
        let (clip_from_canvas, size) = self.seen_by;
        self.board.raycast(position, clip_from_canvas, size)
    }

    fn call(&mut self, click: &Click) {
        self.clicks.push(click.clone());
    }

    fn ray_through(&self, at: Vec2) -> Option<Ray> {
        let (_, [_, height]) = self.seen_by;
        Some(self.eye.as_ref()?.ray_through(vec3(at.x, height as f32 - at.y, 0.0)))
    }

    fn has_used_the_keys(&self) -> bool {
        self.has_used_the_keys
    }

    fn is_an_input_field(&self, element: usize) -> bool {
        self.elements.get(&self.name_field.thing) == Some(&element)
    }

    fn select_letters(&mut self, event: EventTriggerType, mouse: Ray) {
        let text = self.elements.get(&self.name_field.text()).copied();
        self.name_field.select_letters(event, mouse, (&self.board, text));
    }
}

fn change_a_toggle(
    toggle: Wired,
    is_on: bool,
    editor: &mut Editor,
    engine: &mut Engine<'_, World<Surroundings>, impl Input, WithoutSteam>,
) -> Done {
    let tools = &mut editor.managers.tools_ui;
    match toggle {
        Wired::Mirror => tools.mirror = is_on,
        Wired::MirrorRotation => tools.mirror_rotation = is_on,
        Wired::Snap => tools.snap = is_on,
        _ => tools.audio = is_on,
    }
    editor.with_the_creator(engine, |creator: &mut LevelCreator, frame: &mut Frame<'_, _, _>| match toggle {
        Wired::Mirror => EditorToolsUI::on_mirror_value_changed(is_on, creator, frame),
        Wired::Snap => EditorToolsUI::on_snap_value_changed(is_on, creator, frame),
        Wired::MirrorRotation => {
            EditorToolsUI::on_mirror_rotation_value_changed(is_on, frame);
            Ok(())
        }
        _ => {
            EditorToolsUI::on_audio_value_changed(is_on, frame.scene);
            Ok(())
        }
    })
}

pub fn do_what_was_clicked(
    click: &Click,
    canvas: &mut Canvas,
    open: &mut OpenEditor<Surroundings>,
    input: &impl Input,
) -> Done {
    let Some(clicked) = click.element.map(|element| canvas.thing_of(element)) else { return Ok(()) };
    if click.method == SET_ACTIVE {
        open.set_active(clicked, click.flag);
        return Ok(());
    }
    let OpenEditor { world, editor, tools, playtesting, .. } = open;
    let wired: Vec<_> = canvas.wired.iter().filter(|(thing, _)| *thing == clicked).map(|(_, wired)| *wired).collect();
    let engine = &mut Engine { input, scene: world, steam: &mut WithoutSteam };
    for wired in wired {
        match wired {
            Wired::Tool(_) if click.method == ON_CLICK => {}
            Wired::Tool(tool) => tools.tool_buttons[tool].on_button_was_clicked(editor, engine)?,
            Wired::OpensTheGuns if click.method == ON_CLICK => EditorWeaponUI::click_the_gun_button(editor, engine)?,
            Wired::OpensTheGuns => {}
            Wired::Gun(gun) => EditorWeaponUI::on_gun_selected(gun, editor, engine)?,
            Wired::LoadSave(window) => EditorLoadSaveUI::click(window, editor, engine)?,
            Wired::Theme(button) => ThemeButtonsUI::click(button, editor, engine)?,
            Wired::Playtest => playtesting.click(editor, engine)?,
            Wired::Quit => EditorSystemUI::click_quit(editor, engine)?,
            Wired::Yes => DialougePanelUI::on_yes_button_clicked(editor, engine)?,
            Wired::No => DialougePanelUI::on_no_button_clicked(editor, engine)?,
            Wired::Cancel => DialougePanelUI::on_cancel_button_clicked(editor, engine)?,
            Wired::Level(level) => EditorLoadSaveUI::click_a_level(level, editor, engine)?,
            Wired::DeletesALevel(level) => EditorLoadSaveUI::delete_a_level(level, editor, engine.scene),
            Wired::Name => canvas.name_field.field.activate(),
            toggle => change_a_toggle(toggle, click.flag, editor, engine)?,
        }
    }
    Ok(())
}
