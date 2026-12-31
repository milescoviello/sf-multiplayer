use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use sf_xinputdotnetpure::{ButtonState, GamePad, GamePadState, Imports, PlayerIndex, PluggedIn, RawState, StickValue};

use crate::answers::{Answers, compare, yes};
use crate::dice::Dice;
use crate::{InputManagerOptions, XInputDeviceManager};

#[derive(Debug, Default)]
struct Counted {
    pads: PluggedIn,
    asked: AtomicUsize,
}

impl Imports for Counted {
    fn x_input_game_pad_get_state(&self, player_index: u32) -> (u32, RawState) {
        self.asked.fetch_add(1, Ordering::SeqCst);
        self.pads.x_input_game_pad_get_state(player_index)
    }

    fn x_input_game_pad_set_state(&self, player_index: u32, left_motor: f32, right_motor: f32) {
        self.pads.x_input_game_pad_set_state(player_index, left_motor, right_motor);
    }
}

impl Counted {
    fn wait_for_two_rounds(&self) {
        const PADS: usize = 4;
        let until = self.asked.load(Ordering::SeqCst) + 2 * PADS;
        while self.asked.load(Ordering::SeqCst) < until {
            std::thread::sleep(Duration::from_micros(200));
        }
    }
}

fn bits(numbers: impl IntoIterator<Item = f32>) -> String {
    numbers.into_iter().map(|number| format!("{:08x}", number.to_bits())).collect::<Vec<_>>().join(",")
}

fn anything(dice: &mut Dice) -> u32 {
    dice.roll(65536) | dice.roll(65536) << 16
}

fn raw(dice: &mut Dice, packet_number: u32) -> RawState {
    let [buttons, triggers, left, right] = std::array::from_fn(|_| anything(dice));
    let [left_trigger, right_trigger, ..] = triggers.to_le_bytes();
    let gamepad = GamePad {
        buttons: buttons as u16,
        left_trigger,
        right_trigger,
        thumb_lx: left as i16,
        thumb_ly: (left >> 16) as i16,
        thumb_rx: right as i16,
        thumb_ry: (right >> 16) as i16,
    };
    RawState { packet_number, gamepad }
}

fn tell(own: &XInputDeviceManager, player_index: PlayerIndex, size: usize, motors: [f32; 2], answers: &mut Answers) {
    let all: Vec<GamePadState> = (0..=size).map(|_| own.get_state(player_index)).collect();
    let GamePadState { is_connected, packet_number, buttons, d_pad, thumb_sticks, triggers } = all[size];
    let pressed: String = [
        d_pad.up,
        d_pad.down,
        d_pad.left,
        d_pad.right,
        buttons.start,
        buttons.back,
        buttons.left_stick,
        buttons.right_stick,
        buttons.left_shoulder,
        buttons.right_shoulder,
        buttons.a,
        buttons.b,
        buttons.x,
        buttons.y,
    ]
    .map(|button| if button == ButtonState::Pressed { "1" } else { "0" })
    .concat();
    let sticks = [thumb_sticks.left, thumb_sticks.right].into_iter().flat_map(|StickValue { x, y }| [x, y]);
    let triggers = bits([triggers.left, triggers.right]);
    let is_connected = yes(is_connected);
    answers.say(format_args!("{is_connected} {packet_number} {pressed} {} {triggers} {}", bits(sticks), bits(motors)));
}

#[test]
fn the_thread_asks_for_the_controllers_as_in_the_game() {
    let library = Arc::new(Counted::default());
    let mut packets = [0; 4];
    compare("InControl.XInputDeviceManager", |dice, answers| {
        for (pad, packet) in packets.iter_mut().enumerate() {
            library.pads.set(pad, None);
            *packet += 1;
        }
        let options = InputManagerOptions {
            x_input_update_rate: dice.of(&[0, 60, 400, 1000]),
            x_input_buffer_size: dice.roll(4),
            ..InputManagerOptions::default()
        };
        let mut own = XInputDeviceManager::new(&options, 0.02, Arc::clone(&library) as Arc<dyn Imports>);
        let size = options.x_input_buffer_size.max(1) as usize;
        answers.say(format_args!("{} {size}", own.time_step.as_millis()));
        for _ in 0..6 {
            let was_running = own.worker.is_some();
            let what = dice.of(&["StartWorker", "StartWorker", "StopWorker", "Destroy", ""]);
            match what {
                "StartWorker" => own.start_worker(),
                "StopWorker" => own.stop_worker(),
                "Destroy" => own.destroy(),
                _ => {}
            }
            if dice.chance() {
                let pad = dice.roll(4) as usize;
                let [left, right] = std::array::from_fn(|_| dice.roll(9) as f32 / 8.0);
                own.devices[pad].vibrate(left, right);
            }
            let runs = own.worker.is_some();
            let flags = [runs, runs == was_running, was_running && runs].map(yes).join(" ");
            answers.say(format_args!("{what} {flags}"));
            for (pad, packet) in packets.iter_mut().enumerate() {
                if dice.chance() {
                    let is_connected = dice.roll(3) != 0;
                    *packet += 1;
                    let state = raw(dice, *packet);
                    library.pads.set(pad, is_connected.then_some(state));
                }
            }
            if runs {
                library.wait_for_two_rounds();
            }
            for player_index in PlayerIndex::ALL {
                tell(&own, player_index, size, library.pads.motors(player_index as usize), answers);
            }
        }
    });
}
