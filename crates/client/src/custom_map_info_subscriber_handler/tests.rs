use std::collections::{HashMap, HashSet};

use sf_game::workshop::{Friends, ItemDetails, ItemState, Items, QueryCompleted, Workshop};
use sf_game::{LocalWorkshopWrapper, MapCategoryUI, MapSelectionHandler, MapWorldsEnum, MapWrapper, SingleMapUI};
use sf_maps::draw::Screen;

use super::{CustomMapInfoSubscriberHandler, MapDataTooShort, Pressed};
use crate::answers::{Answers, compare, list, yes};
use crate::board::Board;
use crate::dice::Dice;
use crate::invented_screen::{element, label, state_animation};

const FIRST_MAP: u64 = 1_000_001;

#[derive(Default)]
struct Steam {
    states: HashMap<u64, u32>,
    strangers: HashSet<u64>,
    result: Option<ItemDetails>,
    said: Vec<String>,
}

fn name_of(user: u64) -> String {
    char::from(user as u8).to_string()
}

impl Items for Steam {
    fn item_state(&self, item: u64) -> ItemState {
        ItemState(self.states.get(&item).copied().unwrap_or(0))
    }

    fn download_item(&mut self, item: u64, _: bool) -> bool {
        panic!("nobody asks for {item}")
    }
}

impl Workshop for Steam {
    fn is_initialized(&self) -> bool {
        true
    }

    fn app_id(&self) -> u32 {
        674_940
    }

    fn subscribed_items(&self) -> Vec<u64> {
        vec![]
    }

    fn subscribe_item(&mut self, item: u64) {
        self.said.push(format!("subscribes to {item}"));
    }

    fn unsubscribe_item(&mut self, item: u64) {
        panic!("nobody leaves {item}")
    }

    fn query_details(&mut self, items: &[u64]) {
        self.said.push(format!("asks about {}", list(items)));
    }

    fn query_result(&mut self, _: u64, _: u32) -> Option<ItemDetails> {
        self.result.clone()
    }

    fn download_file(&mut self, file: u64, _: u32) {
        panic!("nobody loads {file}")
    }

    fn read_file(&mut self, file: u64, _: usize) -> Vec<u8> {
        panic!("nobody reads {file}")
    }
}

impl Friends for Steam {
    fn request_user_information(&mut self, user: u64, _: bool) -> bool {
        self.said.push(format!("asks about {}", name_of(user)));
        self.strangers.contains(&user)
    }

    fn get_friend_persona_name(&self, user: u64) -> String {
        name_of(user)
    }

    fn get_persona_name(&self) -> String {
        "a".into()
    }
}

fn some_maps(dice: &mut Dice) -> MapSelectionHandler {
    let worlds = [MapWorldsEnum::Woods, MapWorldsEnum::Lava, MapWorldsEnum::CustomLocal, MapWorldsEnum::CustomOnline];
    let mut own = MapSelectionHandler::default();
    own.categories.extend(worlds.iter().enumerate().map(|(index, world)| MapCategoryUI::new(world.name(), index)));
    for category in &mut own.categories {
        category.is_active = !dice.one_in(4);
    }
    let of_the_game = |index, dice: &mut Dice| SingleMapUI::of_the_game("level".into(), "", index, !dice.one_in(4));
    own.categories[0].add_map_to_category(of_the_game(999, dice));
    for (least, category) in (0..).zip(&mut own.categories[..2]) {
        for level in dice.some(least, 7, |dice, _| dice.roll(20)) {
            category.add_map_to_category(of_the_game(level, dice));
        }
    }
    for level in dice.some(0, 4, |_, index| index) {
        let (map_name, map_path) = ("own".into(), format!("C:/levels/{level}"));
        let level = LocalWorkshopWrapper { map_name, map_path, ..LocalWorkshopWrapper::default() };
        own.categories[2].add_map_to_category(SingleMapUI::on_this_computer(level, "", !dice.one_in(4)));
    }
    dice.chance();
    own
}

fn canvas() -> Board {
    let moving = |parent, name| {
        let mut own = element(parent, name);
        own.state_animation = Some(state_animation());
        own
    };
    let text = |name| {
        let mut own = element(Some(1), name);
        own.label = Some(label());
        own
    };
    let images = ["Image1", "Image2", "Image3"].map(|name| moving(Some(4), name));
    let above = [
        element(None, "canvas"),
        moving(Some(0), "MapInfo"),
        text("CurrentMapText"),
        text("By"),
        moving(Some(0), "Subscribe"),
    ];
    Board::with(
        Screen { elements: above.into_iter().chain(images).collect(), ..Screen::default() },
        &[],
        HashMap::new(),
    )
}

fn map(dice: &mut Dice) -> u64 {
    FIRST_MAP + u64::from(dice.roll(6))
}

fn some_map(dice: &mut Dice) -> MapWrapper {
    let map_type = dice.roll(3) as u8;
    let mut map_data = match map_type {
        0 => (if dice.chance() { 999 } else { dice.roll(20) }).to_le_bytes().to_vec(),
        1 => {
            let path = format!("C:/levels/{}", dice.roll(5));
            [&[path.len() as u8], path.as_bytes()].concat()
        }
        _ => map(dice).to_le_bytes().to_vec(),
    };
    if dice.one_in(9) {
        map_data.truncate(2);
    }
    MapWrapper { map_type, map_data }
}

fn asked(steam: &mut Steam, dice: &mut Dice) -> Option<QueryCompleted> {
    let owner = u64::from(dice.of(b"abc"));
    if dice.one_in(3) {
        steam.strangers.insert(owner);
    }
    let results = dice.some(0, 1, |dice, _| {
        let (publish_id, title) = (map(dice), format!("map {}", dice.roll(9)));
        ItemDetails { publish_id, title, owner, ..ItemDetails::default() }
    });
    steam.result = results.into_iter().next();
    let query = QueryCompleted { handle: 3, is_ok: !dice.one_in(9), results: 1 };
    (!dice.one_in(9)).then_some(query)
}

fn happen(
    own: &mut CustomMapInfoSubscriberHandler,
    maps: &MapSelectionHandler,
    board: &mut Board,
    steam: &mut Steam,
    dice: &mut Dice,
) -> Result<(), MapDataTooShort> {
    match dice.roll(12) {
        0..=2 => own.assign_new_map(&some_map(dice), maps, board, steam)?,
        3 | 4 => {
            let query = asked(steam, dice);
            own.on_steam_ugc_query_completed(query, board, steam);
        }
        5 => own.hide_map_info(board),
        6 | 7 => own.show_subscribe(board, steam),
        8 if dice.chance() => own.hide_subscribe(board),
        9 => steam.strangers.clear(),
        10 => {
            let map = map(dice);
            steam.states.insert(map, dice.roll(2));
        }
        _ => {}
    }
    Ok(())
}

fn tell(own: &CustomMapInfoSubscriberHandler, board: &Board, answers: &mut Answers) {
    let moving = [own.map_info_anim, own.subscribe_anim].into_iter().chain(own.punches);
    let states = list(moving.map(|element| yes(board.state1(element))));
    let text = |element| board.label(element).map_or("", |label| label.text.as_str());
    answers.say(format_args!("{states} {} | {}", text(own.map_name_text), text(own.author_text)));
}

#[test]
fn a_map_is_named_and_subscribed_to_as_in_the_game() {
    compare("CustomMapInfoSubscriberHandler", |dice, answers| {
        dice.roll(1_000_000);
        let (maps, mut board, mut steam) = (some_maps(dice), canvas(), Steam::default());
        let mut own = CustomMapInfoSubscriberHandler::awake(&board).expect("the canvas has all of it");
        let moving = [own.map_info_anim, own.subscribe_anim].into_iter().chain(own.punches);
        moving.for_each(|element| board.switch(element, true));
        for _ in 0..25 {
            let happened = happen(&mut own, &maps, &mut board, &mut steam, dice);
            steam.said.drain(..).for_each(|words| answers.say(words));
            if happened.is_err() {
                answers.ask("happens", None);
            }
            let [right_trigger, action3, c, left_mouse_button] = [(); 4].map(|()| dice.one_in(9));
            let pressed = Pressed { right_trigger, action3, c, left_mouse_button };
            own.update(pressed, &mut board, &mut steam);
            own.run_the_coroutines(&mut board, &mut steam);
            steam.said.drain(..).for_each(|words| answers.say(words));
            tell(&own, &board, answers);
        }
    });
}
