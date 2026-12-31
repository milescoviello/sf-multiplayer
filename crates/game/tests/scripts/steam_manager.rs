use std::mem::take;

use sf_game::TimeHandler;
use sf_game::steam_manager::{DllNotFound, SteamApi, SteamManagerId, SteamManagers, steam_api_debug_text_hook};

use crate::answers::Answers;
use crate::level_selection::start;
use crate::{compare, list, yes};

#[derive(Default)]
struct Steam {
    told: Vec<String>,
    restarts: bool,
    begins: bool,
    is_missing: bool,
    is_packed: bool,
    has_the_hook: bool,
    doomed: Vec<SteamManagerId>,
    names: Vec<(SteamManagerId, &'static str)>,
    next_name: &'static str,
}

impl SteamApi for Steam {
    fn test_the_pack_size(&mut self) -> bool {
        self.is_packed
    }

    fn restart_app_if_necessary(&mut self, app: u32) -> Result<bool, DllNotFound> {
        self.told.push(format!("asks whether to start again {app}"));
        if self.is_missing { Err(DllNotFound) } else { Ok(self.restarts) }
    }

    fn init(&mut self) -> bool {
        self.told.push("begins".into());
        self.begins
    }

    fn shutdown(&mut self) {
        self.told.push("ends".into());
    }

    fn run_callbacks(&mut self) {
        self.told.push("runs the callbacks".into());
    }

    fn set_warning_message_hook(&mut self) {
        self.told.push("wants the warnings".into());
        self.has_the_hook = true;
    }

    fn quit(&mut self) {
        self.told.push("quits".into());
    }

    fn destroy(&mut self, manager: SteamManagerId) {
        self.told.push(format!("destroys {}", self.next_name));
        self.doomed.push(manager);
    }

    fn log_error(&mut self, text: &str) {
        self.told.push(format!("logs {text}"));
    }

    fn log_warning(&mut self, text: &str) {
        self.told.push(format!("logs {text}"));
    }

    fn log_exception(&mut self, _: &str) {
        self.told.push("Awake fails".into());
    }
}

impl Steam {
    fn tell(&mut self, answers: &mut Answers) {
        for line in take(&mut self.told) {
            answers.say(line);
        }
    }
}

#[test]
fn steam_begins_and_ends_as_in_the_game() {
    compare("SteamManager", |dice, answers| {
        start(dice);
        let (mut steam, mut managers) = (Steam::default(), SteamManagers::default());
        let mut switched_off: Vec<SteamManagerId> = vec![];
        for _ in 0..12 {
            steam.restarts = dice.one_in(6);
            steam.begins = !dice.one_in(3);
            steam.is_missing = dice.one_in(6);
            steam.is_packed = !dice.one_in(4);
            let count = managers.all.len();
            let any = (count > 0).then(|| managers.all[dice.roll(count as u32) as usize]);
            let is_on = any.is_some_and(|own| !switched_off.contains(&own.id));
            match (dice.roll(7), any) {
                (0 | 1, _) => {
                    steam.next_name = "SteamManager";
                    let is_initialized = managers.get_initialized(&mut steam);
                    steam.told.push(format!("Initialized {}", yes(is_initialized)));
                }
                (2, _) => {
                    steam.next_name = "another";
                    managers.add(&mut steam);
                }
                (3, Some(own)) if is_on => switched_off.push(own.id),
                (3, Some(own)) => {
                    switched_off.retain(|other| *other != own.id);
                    managers.on_enable(own.id, &mut steam);
                }
                (4, Some(own)) => {
                    let name = steam.names.iter().find(|(id, _)| *id == own.id).map_or("", |(_, name)| name);
                    steam.next_name = name;
                    steam.destroy(own.id);
                }
                (5, _) if steam.has_the_hook => {
                    dice.roll(3);
                    steam_api_debug_text_hook(&format!("warning {}", dice.roll(9)), &mut steam);
                }
                (6, Some(own)) if is_on => own.update(&mut steam),
                _ => {}
            }
            let new = managers.all.iter().filter(|own| steam.names.iter().all(|(id, _)| *id != own.id));
            let new: Vec<_> = new.map(|own| (own.id, steam.next_name)).collect();
            steam.names.extend(new);
            for gone in take(&mut steam.doomed) {
                managers.on_destroy(gone, &mut steam);
            }
            steam.tell(answers);
            let states = list(managers.all.iter().map(|own| yes(own.is_initialized)));
            answers.say(format_args!("{states} {}", yes(managers.has_an_instance())));
        }
    });
}

#[test]
fn time_begins_at_its_own_speed() {
    compare("TimeHandler", |dice, answers| {
        let [_, _] = std::array::from_fn(|_| dice.roll(9));
        let TimeHandler { manager_time, pause_time, .. } = TimeHandler::default();
        answers.say(format_args!("{:08x} {:08x}", manager_time.to_bits(), pause_time.to_bits()));
    });
}
