use std::collections::HashMap;

use glam::Vec2;
use sf_incontrol::{Tick, TwoAxisInputControl};
use sf_maps::draw::{Click, EventTriggerType, Frame, Navigation, Neighbours, Screen, Toggle, Trigger};

use super::{EventSystem, Moment, Mouse, Scene, set_selected, update};
use crate::answers::{Answers, compare, list, yes};
use crate::board::Board;
use crate::dice::Dice;
use crate::invented_screen::{button, element, picture};

const NAMES: [&str; 17] = [
    "PointerEnter",
    "PointerExit",
    "PointerDown",
    "PointerUp",
    "PointerClick",
    "Drag",
    "Drop",
    "Scroll",
    "UpdateSelected",
    "Select",
    "Deselect",
    "Move",
    "InitializePotentialDrag",
    "BeginDrag",
    "EndDrag",
    "Submit",
    "Cancel",
];
const FIRST_PART: usize = 2;

fn say(name: &str, element: usize) -> Click {
    Click { element: Some(element), method: name.into(), flag: false, number: -1 }
}

fn paint(dice: &mut Dice) -> [f32; 4] {
    let [red, green, blue] = [0; 3].map(|_| dice.roll(5) as f32 / 4.0);
    [red, green, blue, dice.of(&[0.5, 1.0, 1.0])]
}

#[derive(Default)]
struct Parts {
    screen: Screen,
    places: Vec<Vec2>,
    selectables: Vec<usize>,
}

impl Parts {
    fn add(&mut self, parent: Option<usize>, name: &str, place: Vec2, size: [f32; 2]) -> usize {
        let above = parent.map_or(Vec2::ZERO, |parent| self.places[parent]);
        let frame = Frame { anchors: [[0.5; 2]; 2], position: (place - above).into(), size, pivot: [0.5; 2] };
        self.screen.elements.push(sf_maps::draw::Element { frame: Some(frame), ..element(parent, name) });
        self.places.push(place);
        self.places.len() - 1
    }

    fn build(&mut self, parent: usize, dice: &mut Dice) {
        let place = Vec2::new(dice.roll(40) as f32, dice.roll(40) as f32) * 8.0;
        let size = [dice.of(&[8.0, 16.0, 32.0]), dice.of(&[8.0, 16.0])];
        let own = self.add(Some(parent), "part", place, size);
        self.screen.elements[own].picture = Some(picture());
        let kind = dice.roll(4);
        let toggle =
            (kind == 2).then(|| Toggle { is_on: dice.chance(), graphic: None, fades: dice.of(&[true, false]) });
        if kind == 1 || kind == 2 {
            let (normal, highlighted, pressed, disabled) = (paint(dice), paint(dice), paint(dice), paint(dice));
            let fade_duration = dice.of(&[0.0, 0.1, 0.3]);
            let is_interactable = !dice.one_in(8);
            let looks = sf_maps::draw::Button { normal, highlighted, pressed, disabled, ..button(own) };
            self.screen.elements[own].button =
                Some(sf_maps::draw::Button { fade_duration, is_interactable, toggle, ..looks });
            self.selectables.push(own);
        }
        if kind == 2 {
            let mark = self.add(Some(own), "mark", Vec2::ZERO, [0.0; 2]);
            self.screen.elements[mark].picture = Some(picture());
            let toggle = self.screen.elements[own].button.as_mut().and_then(|button| button.toggle.as_mut());
            toggle.expect("a toggle was made").graphic = Some(mark);
        }
        if dice.one_in(3) {
            let heard = EventTriggerType::ALL.into_iter().zip(NAMES).filter(|_| dice.chance());
            let triggers = heard.map(|(event, name)| Trigger { event, calls: vec![say(name, own)] });
            self.screen.elements[own].triggers = Some(triggers.collect());
        }
    }

    fn connect(&mut self, own: usize, dice: &mut Dice) {
        const WAYS: [i32; 8] = [0, 1, 2, 3, 3, 4, 4, 4];
        let mode = dice.of(&WAYS);
        let mut another = || if dice.one_in(4) { None } else { Some(dice.of(&self.selectables)) };
        let neighbours = Neighbours { up: another(), down: another(), left: another(), right: another() };
        let other = 3 + dice.roll(self.places.len() as u32 - 3) as usize;
        let number = if dice.one_in(4) { other as i32 } else { -1 };
        let button = self.screen.elements[own].button.as_mut().expect("only buttons are connected");
        button.navigation = match mode {
            0 => Navigation::None,
            4 => Navigation::Explicit(neighbours),
            mode => Navigation::Automatic { along: mode & 1 != 0, upward: mode & 2 != 0 },
        };
        button.on_click = vec![Click { number, ..say(if button.toggle.is_some() { "turns" } else { "clicks" }, own) }];
    }
}

struct Menu {
    board: Board,
    events: EventSystem,
    under_the_mouse: Option<usize>,
    told: Vec<String>,
    parts: Parts,
}

impl Scene for Menu {
    fn event_system(&mut self) -> &mut EventSystem {
        &mut self.events
    }

    fn board(&mut self) -> &mut Board {
        &mut self.board
    }

    fn raycast(&mut self, _: Vec2) -> Option<usize> {
        self.under_the_mouse
    }

    fn call(&mut self, click: &Click) {
        let element = click.element.expect("every call names its part");
        let is_a_toggle = click.method == "turns";
        let on = if is_a_toggle { format!(" {}", yes(click.flag)) } else { String::new() };
        self.told.push(format!("{} {element}{on}", click.method));
        if let Ok(other) = usize::try_from(click.number) {
            let is_on = self.board.is_on(other);
            self.board.show(other, if is_a_toggle { click.flag } else { !is_on });
        }
    }
}

struct Controller {
    submit_and_cancel: [bool; 2],
    left_stick: TwoAxisInputControl,
    d_pad: TwoAxisInputControl,
}

impl Controller {
    fn direction(&self) -> &TwoAxisInputControl {
        if self.d_pad.update_tick() <= self.left_stick.update_tick() { &self.left_stick } else { &self.d_pad }
    }
}

impl Menu {
    fn new(dice: &mut Dice) -> Self {
        dice.roll(1_000_000);
        let mut events = EventSystem::default();
        events.module.focus_on_mouse_hover = dice.one_in(4);
        let mut parts = Parts::default();
        parts.add(None, "GameManagement", Vec2::ZERO, [0.0; 2]);
        parts.add(Some(0), "EventSystem", Vec2::ZERO, [0.0; 2]);
        for _ in 0..5 + dice.roll(10) {
            let parent = if dice.chance() { 0 } else { 1 + dice.roll(parts.places.len() as u32 - 1) as usize };
            parts.build(parent, dice);
        }
        for own in parts.selectables.clone() {
            parts.connect(own, dice);
        }
        let board = Board::with(parts.screen.clone(), &[], HashMap::new());
        Self { board, events, under_the_mouse: None, told: vec![], parts }
    }

    fn act(&mut self, dice: &mut Dice) {
        let own = self.any_part(dice);
        match dice.roll(12) {
            0 => {
                let is_on = self.board.is_on(own);
                self.board.show(own, !is_on);
            }
            1 => {
                let selected = (!dice.one_in(3)).then_some(own);
                set_selected(self, selected);
            }
            _ => {}
        }
    }

    fn any_part(&self, dice: &mut Dice) -> usize {
        FIRST_PART + dice.roll((self.parts.places.len() - FIRST_PART) as u32) as usize
    }

    fn tell(&mut self, answers: &mut Answers) {
        self.told.drain(..).for_each(|line| answers.say(line));
        let number = |element: Option<usize>| element.map_or("-1".into(), |element| element.to_string());
        let (selected, over) = (number(self.events.current_selected()), number(self.events.is_over()));
        answers.say(format_args!("selected {selected} over {over}"));
        answers.say(list(self.events.hovered()));
        let parts = || FIRST_PART..self.parts.places.len();
        answers.say(list(parts().map(|part| yes(self.board.is_on(part)))));
        let is_a_toggle = |own: &&usize| self.board.button(**own).is_some_and(|button| button.toggle.is_some());
        let toggles = self.parts.selectables.iter().filter(is_a_toggle);
        answers.say(list(toggles.map(|own| yes(self.board.selectable(*own).is_on))));
        for part in parts() {
            let color = self.board.color(part).map(|part| format!("{:08x}", part.to_bits()));
            answers.say(color.join(" "));
        }
    }
}

fn play(dice: &mut Dice, answers: &mut Answers) {
    let mut menu = Menu::new(dice);
    let mut mouse = Mouse::default();
    let mut pad = Controller {
        submit_and_cancel: [false; 2],
        left_stick: TwoAxisInputControl::default(),
        d_pad: TwoAxisInputControl::default(),
    };
    let mut realtime = 0.0;
    menu.tell(answers);
    for number in 1..=60 {
        dice.of(&[1, 2]);
        let unscaled = dice.of(&[1.0, 2.0, 10.0, 60.0]) / 64.0;
        realtime += unscaled;
        menu.board.begin_a_frame(unscaled);
        if dice.one_in(3) {
            mouse.position += Vec2::new(dice.of(&[0.0, 1.0, 3.0, -8.0]), dice.of(&[0.0, 0.0, 2.0, 9.0]));
        }
        if dice.one_in(3) {
            menu.under_the_mouse = if dice.one_in(4) { None } else { Some(menu.any_part(dice)) };
        }
        menu.under_the_mouse = menu.under_the_mouse.filter(|own| menu.board.is_seen(*own));
        mouse.scroll_delta = if dice.one_in(8) { Vec2::new(0.0, dice.of(&[1.0, -1.0])) } else { Vec2::ZERO };
        for button in 0..3 {
            let sides = if button == 0 { 4 } else { 10 };
            (mouse.went_down[button], mouse.went_up[button]) = (dice.one_in(sides), dice.one_in(sides));
        }
        let tick = Tick { number, realtime_since_startup: realtime, invert_y_axis: false };
        pad.submit_and_cancel = [dice.one_in(3), dice.one_in(3)];
        for stick in [&mut pad.left_stick, &mut pad.d_pad] {
            if dice.one_in(3) {
                let x = dice.of(&[0.0, 0.0, 1.0, -1.0, 0.3, 0.6]);
                stick.update_with_axes(x, dice.of(&[0.0, 0.0, 1.0, -1.0, -0.4, -0.7]), tick);
            }
        }
        menu.act(dice);
        let Controller { submit_and_cancel, .. } = pad;
        update(&mut menu, Moment { mouse: &mouse, submit_and_cancel, realtime_since_startup: realtime });
        menu.events.module.update(pad.direction(), tick);
        menu.board.step(sf_stage::Frame { seconds: 0.0, unscaled_seconds: unscaled }, false);
        menu.tell(answers);
    }
}

#[test]
fn mouse_and_pad_work_a_menu_as_in_the_game() {
    compare("InControlInputModule", play);
}
