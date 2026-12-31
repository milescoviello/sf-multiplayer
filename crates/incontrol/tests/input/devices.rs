use std::collections::HashMap;
use std::fmt::Write;

use sf_incontrol::{DeviceChange, InputControl, InputControlType, InputManager, Platform, TwoAxisInputControl};

use crate::desk::{Desk, ask_the_pads, bits, record, windows, yes};

fn adjust(manager: &mut InputManager, value: f32) {
    for device in manager.devices_mut().filter(|device| device.is_known) {
        for stick in [&mut device.left_stick, &mut device.right_stick] {
            stick.set_state_threshold(value / 2.0);
            stick.set_lower_dead_zone(value / 2.0);
            stick.set_upper_dead_zone(1.0 - value / 4.0);
            stick.set_sensitivity(value);
        }
        device.controls_mut()[0].set_state_threshold(value);
    }
}

fn of_a_stick(stick: &TwoAxisInputControl) -> String {
    let settings = [stick.lower_dead_zone(), stick.upper_dead_zone(), stick.sensitivity(), stick.state_threshold()];
    format!(
        "{} {} {} {} {} {} {}\n",
        bits([stick.value().x, stick.value().y]),
        [stick.is_pressed(), stick.last_state(), stick.has_changed()].map(yes).join(" "),
        stick.update_tick(),
        bits([stick.angle()]),
        [stick.was_pressed(), stick.was_released()].map(yes).join(" "),
        bits([stick.last_value().x, stick.last_value().y]),
        bits(settings),
    )
}

fn of_a_control(own: &InputControl) -> String {
    let states = [own.was_pressed(), own.was_released(), own.was_repeated(), own.has_changed()];
    let settings = [own.lower_dead_zone(), own.upper_dead_zone(), own.sensitivity(), own.state_threshold()];
    format!(
        "{} {} {} {} {} {} {}\n",
        own.handle,
        own.target as u16,
        bits([own.value(), own.last_value(), own.raw_value()]),
        states.map(yes).join(" "),
        own.update_tick(),
        [own.is_analog(), own.is_standard()].map(yes).join(" "),
        bits(settings),
    )
}

fn note(manager: &InputManager, frame: usize, text: &mut String) -> std::fmt::Result {
    let active = manager.active_device().map_or("", |device| &device.meta);
    writeln!(text, "{frame} {active} {}", yes(manager.command_was_pressed()))?;
    for device in manager.devices() {
        let button = device.any_button().map_or("None", |button| &button.handle);
        let (name, meta, order, tick) = (&device.name, &device.meta, device.sort_order, device.last_change_tick());
        let buttons =
            [device.any_button_was_pressed(), device.any_button_was_released(), device.any_button_is_pressed()];
        let commands = [
            device.is_attached(),
            device.command_is_pressed(),
            device.command_was_released(),
            device.has_control(InputControlType::Action1),
        ];
        let (class, style) = (device.device_class as i32, device.device_style as i32);
        let (buttons, commands) = (buttons.map(yes).join("|"), commands.map(yes).join("|"));
        writeln!(text, "{name}|{meta}|{order}|{tick}|{button}|{buttons}|{class}|{style}|{commands}")?;
        for stick in [&device.left_stick, &device.right_stick, &device.d_pad, device.direction()] {
            text.push_str(&of_a_stick(stick));
        }
        text.extend(device.controls().iter().map(of_a_control));
    }
    Ok(())
}

#[test]
fn controllers_give_the_input_that_they_give_in_the_game() {
    let mut desk = Desk::new(2_463_534_242);
    let mut manager = InputManager::new(windows(), &desk);
    let mut metas = HashMap::new();
    let found = record("devices", |frame, text| {
        desk.change(frame);
        ask_the_pads(&mut manager);
        manager.options.invert_y_axis = frame >= 5000;
        manager.options.suspend_in_background = frame >= 4000;
        if frame == 3000 {
            desk.unplug_pads();
            manager.reload(&desk).expect("no device fails");
            ask_the_pads(&mut manager);
            manager.take_device_changes();
        }
        if frame % 173 == 70 {
            manager.on_level_was_loaded(&desk).expect("no device fails");
        }
        if let 100 | 101 = frame % 211 {
            manager.on_application_focus(frame % 211 == 101);
        }
        if let 50 | 53 = frame % 307 {
            manager.set_enabled(frame % 307 == 53).expect("it is set up");
        }
        if frame % 97 == 30 {
            adjust(&mut manager, (frame % 10) as f32 / 10.0);
        }
        manager.update_internal(&desk).expect("no device fails");
        let changes = manager.take_device_changes();
        metas.extend(manager.devices().map(|device| (device.id, device.meta.clone())));
        for change in changes {
            let (what, id) = match change {
                DeviceChange::Attached(id) => ("attached", id),
                DeviceChange::Detached(id) => ("detached", id),
                DeviceChange::ActiveDeviceChanged(_) => continue,
            };
            writeln!(text, "{what} {}", metas[&id])?;
        }
        note(&manager, frame, text)
    });
    let Platform { name, system_build_number } = windows();
    let mut wanted = include_str!("../devices.tsv").lines();
    assert_eq!(wanted.next(), Some(format!("platform\t{name}\t{system_build_number}").as_str()));
    assert_eq!(found, wanted.collect::<Vec<_>>());
}
