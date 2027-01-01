use sf_level_editor::action::Action;
use sf_level_editor::error::EditorError;
use sf_level_editor::level_manager::{LevelManager, generate_new_seed};
use sf_level_editor::level_object::WeaponObjectId;
use sf_level_editor::level_object_properties::LevelObjectProperties;
use sf_level_editor::resources_manager::{ResourcesManager, ThemeProps, theme_in_use};
use sf_level_editor::scene::{Scene, Thing};
use sf_level_editor::theme_handler::ThemeHandler;
use sf_level_editor::workshop_data::WorkshopData;
use sf_maps::editor::{CustomLevel, SaveableLevelObject, SaveableWeaponObject};
use sf_physics::math::vec3;

use crate::answers::{Answers, compare, list, yes};
use crate::dice::Dice;
use crate::stage::{Stage, bits, less, share, somewhere, turned};

pub const KNOWN: [(&str, &[&str]); 7] = [
    ("Block", &["BoxCollider", "MeshRenderer"]),
    ("Spike", &["MeshRenderer", "SpikeRotateFromNormal", "BoxCollider"]),
    ("Barrel", &["MeshRenderer", "BoxCollider", "Rigidbody", "NetworkComponentTAG"]),
    ("Chain", &["EnableAfterFrame", "ConstantForce", "HingeJoint", "Rigidbody"]),
    ("Weapon", &["EditorCollider", "RemoveOnLevelChange"]),
    ("Ground", &["MeshRenderer", "BoxCollider", "HingeJoint"]),
    ("Flipper", &["BoxCollider", "MeshRenderer", "ProprFlipAroundYIndeadOfX"]),
];

const UNKNOWN: &str = "nothing known";

struct Editor {
    stage: Stage,
    levels: LevelManager,
    resources: ResourcesManager,
    themes: ThemeHandler,
    heard: Vec<Action>,
}

type Tried = Result<(), Box<dyn std::error::Error>>;

fn quarter(dice: &mut Dice) -> f32 {
    dice.roll(4) as f32 * 90.0
}

fn half(dice: &mut Dice) -> f32 {
    dice.roll(2) as f32 * 180.0
}

pub fn prefab(stage: &mut Stage, dice: &mut Dice, name: &str, kinds: &[&'static str]) -> Thing {
    let own = stage.with(name, kinds);
    let rotation = turned(quarter(dice), half(dice));
    stage.set_rotation(own, rotation);
    if kinds.contains(&"EnableAfterFrame") {
        stage.inside(own, "link", &["Rigidbody", "HingeJoint", "NetworkComponentTAG"]);
        let hidden = stage.inside(own, "hidden", &["ConstantForce"]);
        stage.set_active(hidden, false);
        stage.wait_for(own, hidden);
    }
    stage.shelve(own);
    own
}

fn theme(stage: &mut Stage, dice: &mut Dice, index: u32) -> ThemeProps {
    let back_ground_object = prefab(stage, dice, &format!("sky {index}"), &["MeshRenderer"]);
    let mut material = |name: &str| (!dice.one_in(4)).then(|| format!("{name} {index}"));
    let (ground_material, theme_material) = (material("ground"), material("theme"));
    let plant = |dice: &mut Dice, plant| prefab(stage, dice, &format!("plant {index}{plant}"), &["MeshRenderer"]);
    let vegetation_props = dice.some(0, 3, plant);
    let theme_name = format!("theme {index}");
    ThemeProps { theme_name, shall_tile: false, back_ground_object, ground_material, theme_material, vegetation_props }
}

pub fn managers(stage: &mut Stage, dice: &mut Dice, placeable_objects: Vec<Thing>) -> (ResourcesManager, LevelManager) {
    let character_object = stage.with("resources", &["ResourcesManager"]);
    let theme_props = dice.some(1, 3, |dice, index| theme(stage, dice, index));
    let resources =
        ResourcesManager { character_object, placeable_objects, theme_props, network_spawnable_objects: vec![] };
    stage.with("levels", &["LevelManager"]);
    (resources, LevelManager::default())
}

pub fn copy(stage: &mut Stage, of: Thing, dice: &mut Dice) -> Thing {
    let across = if dice.one_in(3) { share(dice, 360.0) } else { quarter(dice) };
    let rotation = turned(across, half(dice));
    let own = stage.copy_at(of, somewhere(dice), rotation);
    let height = less(share(dice, 5.0), -0.5);
    stage.set_local_scale(own, vec3(1.0, height, less(share(dice, 9.0), 3.0)));
    own
}

impl Editor {
    fn start(dice: &mut Dice) -> Self {
        let mut stage = Stage::start(dice);
        let placeable_objects = KNOWN[..6].iter().map(|(name, kinds)| prefab(&mut stage, dice, name, kinds)).collect();
        let gun = ["WeaponPickUp", "Rigidbody", "BoxCollider"];
        stage.weapons = dice.some(1, 3, |dice, index| prefab(&mut stage, dice, &format!("gun {index}"), &gun));
        let (resources, mut levels) = managers(&mut stage, dice, placeable_objects);
        levels.add_spawn_point_refs((1..5).map(|index| stage.create(&format!("spawn {index}"))).collect());
        (0..dice.roll(3)).for_each(|_| levels.add_on_cleared_action(Action::GenerateSnapCornersFaces));
        (0..dice.roll(3)).for_each(|_| levels.add_on_object_added_action(Action::SetHasBeenTouched));
        let map = stage.create("Map");
        stage.create("Barriers");
        stage.with("info", &["MapInfo"]);
        stage.with("themes", &["ThemeHandler"]);
        let themes = ThemeHandler::start(map, &levels, &resources, &mut stage);
        Self { stage, levels, resources, themes, heard: vec![] }
    }

    fn any(&self, dice: &mut Dice) -> Thing {
        dice.of(&self.stage.roots())
    }

    fn act(&mut self, dice: &mut Dice, answers: &mut Answers) -> Tried {
        match dice.roll(17) {
            0..=2 => self.place(dice)?,
            3 => self.place_a_weapon(dice),
            4 | 5 => self.moved(dice, answers),
            6 => {
                let is_known = self.levels.remove_placed_level_object(self.any(dice), &mut self.stage);
                self.say(yes(is_known), answers);
            }
            7 => answers.say(yes(self.levels.contains_object(self.any(dice)))),
            8 => self.save(answers),
            9 if dice.chance() => self.clear(dice, answers),
            9 => {}
            10 => {
                let index = dice.roll(self.resources.get_number_of_themes() as u32) as usize;
                self.themes.set_new_background(index, &mut self.levels, &self.resources, &mut self.stage);
            }
            11 => {
                let index = dice.roll(self.resources.get_number_of_themes() as u32) as usize;
                self.themes.change_background(index, &mut self.levels, &self.resources, &mut self.stage)?;
            }
            12 => ThemeHandler::generate_new_theme_props(&mut self.levels, &self.resources, &mut self.stage)?,
            13 | 14 => self.load(dice)?,
            15 => self.ask(dice, answers),
            _ => {
                for [x, y] in self.levels.spawn_points(&self.stage) {
                    answers.say(format_args!("{} {}", bits([x]), bits([y])));
                }
                let made = LevelManager::get_placed_game_objet(&mut self.stage);
                let count = self.levels.number_of_placed_objects();
                answers.say(format_args!("{} {count} {count}", self.stage.name(made)));
            }
        }
        Ok(())
    }

    fn say(&mut self, words: impl std::fmt::Display, answers: &mut Answers) {
        self.stage.tell(answers);
        answers.say(words);
    }

    fn place(&mut self, dice: &mut Dice) -> Tried {
        let prefab = dice.of(&self.resources.placeable_objects);
        let own = copy(&mut self.stage, prefab, dice);
        if let Some(mut collider) = self.stage.collider(own) {
            collider.center = somewhere(dice);
            collider.size = somewhere(dice);
            self.stage.set_collider(own, Some(collider));
        }
        let placed = self.levels.placed_level_objects();
        let twin = (!placed.is_empty() && dice.chance()).then(|| dice.of(placed));
        let name = self.stage.name(prefab);
        let id = self.levels.new_level_object(own, &name, twin, None, &mut self.stage);
        let theme = self.levels.current_map_settings.theme;
        let is_dragged = dice.chance();
        if is_dragged {
            self.levels.level_object_mut(id).init_ground(&self.resources, theme, &mut self.stage)?;
        }
        self.heard = self.levels.add_new_placed_level_object(id, dice.chance(), &mut self.stage);
        if is_dragged {
            let seed = generate_new_seed(self.stage.random());
            let own = self.levels.level_object_mut(id);
            own.add_vegetation_props(seed, &self.resources, theme, &mut self.stage)?;
        }
        Ok(())
    }

    fn place_a_weapon(&mut self, dice: &mut Dice) {
        let index = dice.roll(self.stage.weapons.len() as u32);
        let placed = self.levels.placed_weapon_objects();
        let twin = (!placed.is_empty() && dice.chance()).then(|| dice.of(placed));
        let weapon = self.stage.weapons[index as usize];
        let gun = copy(&mut self.stage, weapon, dice);
        let id = self.levels.new_weapon_object(gun, index as i32, twin, &self.stage);
        self.heard = self.levels.add_new_placed_level_weapon_object(id);
    }

    fn moved(&mut self, dice: &mut Dice, answers: &mut Answers) {
        let own = self.any(dice);
        self.stage.set_position(own, somewhere(dice));
        let rotation = turned(quarter(dice), half(dice));
        self.stage.set_rotation(own, rotation);
        answers.say(yes(self.levels.update_placed_object(own, &self.stage)));
        let placed = self.levels.placed_level_objects();
        if !placed.is_empty() && dice.one_in(3) {
            let id = dice.of(placed);
            self.levels.level_object_mut(id).force_update_according_to_object(&self.stage);
        }
    }

    fn save(&mut self, answers: &mut Answers) {
        let objects = self.levels.get_saveable_level_objects(&mut self.stage);
        self.stage.tell(answers);
        for own in objects {
            let numbers =
                [own.position, own.rotation, own.scale].concat().iter().map(|own| bits([*own])).collect::<Vec<_>>();
            let has_mirror = yes(own.has_mirror_object);
            let numbers = numbers.join(" ");
            answers.say(format_args!("{numbers} {} {has_mirror} {} {}", own.object_id, own.props_seed, own.network_id));
        }
        for own in self.levels.get_saveable_level_weapon_objects() {
            let [x, y] = own.position.map(|own| bits([own]));
            answers.say(format_args!("{x} {y} {} {} {}", own.weapon_index, yes(own.has_mirror_object), own.network_id));
        }
    }

    fn clear(&mut self, dice: &mut Dice, answers: &mut Answers) {
        let old = || "old".to_owned();
        let mut data = WorkshopData {
            is_new: false,
            published_file_id: 77,
            directory_path: old(),
            path: old(),
            preview_image_path: Some(old()),
            level_name: old(),
            description: old(),
        };
        let new = dice.chance().then_some(&mut data);
        self.heard = self.levels.clear_level(new, &mut self.stage);
        let WorkshopData { level_name, description, path, directory_path, preview_image_path, .. } = &data;
        let picture = preview_image_path.as_deref().unwrap_or_default();
        let texts = [level_name, description, path, directory_path, picture].join(" ");
        self.say(format_args!("{} {texts} {}", yes(data.is_new), data.published_file_id), answers);
    }

    fn load(&mut self, dice: &mut Dice) -> Tried {
        let guns = self.stage.weapons.len() as u32;
        let level = (!dice.one_in(12)).then(|| {
            let mut objects = dice.some(0, 4, |dice, _| saved(dice));
            for index in 1..objects.len() {
                if objects[index - 1].has_mirror_object && objects[index].object_id == UNKNOWN {
                    KNOWN[0].0.clone_into(&mut objects[index].object_id);
                }
            }
            let weapons = dice.some(0, 3, |dice, _| saved_weapon(dice, guns));
            let most = if dice.one_in(6) { 5 } else { 4 };
            let spawn_points = dice.some(3, most, |dice, _| [spot(dice), spot(dice)]);
            CustomLevel { spawn_points, objects, weapons, map_size: 0.0, theme: 0, version: None }
        });
        let (resources, stage) = (&self.resources, &mut self.stage);
        let heard = &mut |action, _: &mut Stage| self.heard.push(action);
        match self.levels.populate_level(level.as_ref(), resources, heard, stage) {
            Err(EditorError::NoLevel) => Ok(()),
            loaded => Ok(loaded?),
        }
    }

    fn ask(&mut self, dice: &mut Dice, answers: &mut Answers) {
        let (own, stage) = (&self.resources, &mut self.stage);
        let count = own.get_number_of_themes();
        let theme = dice.roll(count as u32) as usize;
        let current = theme_in_use(Some(self.levels.current_map_settings.theme), None).expect("the editor is open");
        let [of_this, of_current] = [theme, current].map(|theme| own.get_theme_material(theme).unwrap_or("nothing"));
        answers.say(format_args!("{count} {} {of_this} {of_current}", own.get_theme_name(theme)));
        let props = [theme, current].map(|theme| {
            let props = own.get_random_vegetation_props(theme, stage.random());
            list(props.iter().map(|prop| stage.name(*prop)))
        });
        let [background, first] = [own.get_background(theme), own.get_first_object()].map(|thing| stage.name(thing));
        answers.say(format_args!("{} {background} {first}", props.join(" ")));
        let name = dice.of(&["block", "Block", "bloc"]);
        let found = own.get_object_by_name(name, dice.chance(), stage).map(|found| stage.name(found));
        stage.tell(answers);
        let all = list(own.placeable_objects.iter().map(|thing| stage.name(*thing)));
        answers.say(format_args!("{all} {}", found.as_deref().unwrap_or("nothing")));
        let ground = own.get_ground_object(current, stage);
        own.update_theme_material(ground, current, stage);
        let props = own.generate_random_theme_props(ground, i32::MIN, theme, stage).expect("a cube is a block");
        stage.tell(answers);
        answers.say(yes(props.is_empty()));
        for (name, _) in &KNOWN[..6] {
            let properties = LevelObjectProperties::get_object_properties_for(&name.to_uppercase(), stage);
            stage.tell(answers);
            tell_properties(properties, answers);
        }
    }
}

pub fn tell_the_level(levels: &LevelManager, stage: &Stage, answers: &mut Answers) {
    answers.say(format_args!("theme {}", levels.current_map_settings.theme));
    let placed = levels.placed_level_objects();
    for id in placed {
        let own = levels.level_object(*id);
        let [position, offset, scale] = [own.position, own.offset_from_position, own.scale].map(bits);
        let (thing, rotation) = (stage.name(own.visible_object), bits(own.rotation.to_array()));
        let mirror = place_of(own.mirror_object, placed);
        let (seed, has_plants) = (own.vegetation_seed, yes(own.has_vegetation()));
        let words = format!("{position} {offset} {rotation} {scale} {seed} {has_plants} {}", own.network_id);
        answers.say(format_args!("{thing} {} {words} {mirror}", own.id));
        tell_properties(own.object_properties, answers);
    }
    let placed: &[WeaponObjectId] = levels.placed_weapon_objects();
    for id in placed {
        let own = levels.weapon_object(*id);
        let (thing, mirror) = (stage.name(own.visible_object), place_of(own.mirror_object, placed));
        let weapon = own.weapon_name.as_deref().unwrap_or("nothing");
        answers.say(format_args!("{thing} {} {weapon} {} {mirror}", own.index, bits(own.position)));
        tell_properties(own.object_properties, answers);
    }
}

fn place_of<Id: PartialEq>(mirror: Option<Id>, placed: &[Id]) -> i32 {
    let place = |mirror| placed.iter().position(|id| *id == mirror).map_or(-1, |at| at as i32);
    mirror.map_or(-2, place)
}

fn tell_properties(own: LevelObjectProperties, answers: &mut Answers) {
    let all = [own.generate_snap_faces, own.can_overlap, own.has_editor_collider].map(yes);
    answers.say(all.join(" "));
}

pub fn spot(dice: &mut Dice) -> f32 {
    less(share(dice, 20.0), 9.0)
}

pub fn saved(dice: &mut Dice) -> SaveableLevelObject {
    let position = [spot(dice), spot(dice)];
    let across = if dice.one_in(3) { share(dice, 360.0) } else { quarter(dice) };
    let rotation = [across, half(dice)];
    let scale = [less(share(dice, 9.0), 3.0), less(share(dice, 5.0), -0.5)];
    let object_id = if dice.one_in(9) {
        UNKNOWN.to_owned()
    } else if dice.chance() {
        KNOWN[dice.roll(4) as usize].0.to_uppercase()
    } else {
        KNOWN[dice.roll(4) as usize].0.to_owned()
    };
    let has_mirror_object = dice.one_in(4);
    let props_seed = if dice.chance() { i32::MIN } else { dice.roll(100_000) as i32 };
    SaveableLevelObject { position, rotation, scale, object_id, has_mirror_object, props_seed, network_id: -1 }
}

fn saved_weapon(dice: &mut Dice, guns: u32) -> SaveableWeaponObject {
    let position = [spot(dice), spot(dice)];
    let known = guns + u32::from(dice.one_in(6));
    let weapon_index = dice.roll(known) as i32;
    SaveableWeaponObject { position, weapon_index, has_mirror_object: dice.one_in(4), network_id: 0 }
}

#[test]
fn levels_are_built_as_in_the_game() {
    compare("LevelEditor.LevelManager", |dice, answers| {
        let mut own = Editor::start(dice);
        for _ in 0..12 {
            let tried = own.act(dice, answers);
            own.stage.tell(answers);
            if tried.is_err() {
                answers.ask("step", None);
            }
            answers.say(format_args!("heard {}", own.heard.len()));
            own.heard.clear();
            own.stage.end_the_frame();
            tell_the_level(&own.levels, &own.stage, answers);
            own.stage.tell_the_scene(answers);
        }
    });
}
