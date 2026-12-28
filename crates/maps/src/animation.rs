use crate::unity::{GameFiles, Result, fail};

const MAX_EVENTS: i32 = 64;

#[derive(Clone, Debug, PartialEq)]
pub struct AnimationEvent {
    pub time: f32,
    pub function: String,
}

fn i32_at(bytes: &[u8], at: usize) -> Option<i32> {
    let raw: [u8; 4] = bytes.get(at..at + 4)?.try_into().ok()?;
    Some(i32::from_le_bytes(raw))
}

fn f32_at(bytes: &[u8], at: usize) -> Option<f32> {
    let raw: [u8; 4] = bytes.get(at..at + 4)?.try_into().ok()?;
    Some(f32::from_le_bytes(raw))
}

fn string_at(bytes: &[u8], at: usize) -> Option<(String, usize)> {
    let length = i32_at(bytes, at)?;
    if length < 0 {
        return None;
    }
    let start = at + 4;
    let end = start.checked_add(length as usize)?;
    let text = std::str::from_utf8(bytes.get(start..end)?).ok()?.to_owned();
    Some((text, (end + 3) & !3))
}

fn event_at(bytes: &[u8], at: usize) -> Option<(AnimationEvent, usize)> {
    let time = f32_at(bytes, at)?;
    if !time.is_finite() || time < 0.0 {
        return None;
    }
    let (function, mut pos) = string_at(bytes, at + 4)?;
    if function.is_empty() || !function.bytes().all(|byte| byte.is_ascii_graphic() || byte == b' ') {
        return None;
    }
    let (_, after_data) = string_at(bytes, pos)?;
    pos = after_data.checked_add(12 + 4 + 4 + 4)?;
    if pos > bytes.len() {
        return None;
    }
    Some((AnimationEvent { time, function }, pos))
}

fn events_at(bytes: &[u8], at: usize) -> Option<Vec<AnimationEvent>> {
    let count = i32_at(bytes, at)?;
    if !(1..=MAX_EVENTS).contains(&count) {
        return None;
    }
    let mut pos = at + 4;
    let mut events = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let (event, next) = event_at(bytes, pos)?;
        events.push(event);
        pos = next;
    }
    if pos <= bytes.len() && bytes[pos..].iter().all(|byte| *byte == 0) { Some(events) } else { None }
}

pub fn events(bytes: &[u8]) -> Vec<AnimationEvent> {
    for at in (0..bytes.len()).step_by(4).rev() {
        if let Some(events) = events_at(bytes, at) {
            return events;
        }
    }
    Vec::new()
}

pub fn clip_events(files: &GameFiles, name: &str) -> Result<Vec<AnimationEvent>> {
    let file = files.file("sharedassets0.assets")?;
    for path in &file.order {
        if file.class(*path) != Some(74) {
            continue;
        }
        let Ok(mut reader) = file.object(*path) else { continue };
        let Ok(clip) = reader.string() else { continue };
        if clip == name {
            let bytes = reader.bytes(reader.remaining())?;
            return Ok(events(bytes));
        }
    }
    fail(format!("no animation clip named {name}"))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{clip_events, events};
    use crate::unity::GameFiles;

    const SWORD: &[u8] = include_bytes!("../tests/fixtures/sword-clip.bin");

    #[test]
    fn the_sword_event_reads_back() {
        assert_eq!(events(SWORD), vec![super::AnimationEvent { time: 0.4, function: "Shake".into() }]);
    }

    #[test]
    fn no_events_means_no_events() {
        assert_eq!(events(&[0; 64]), Vec::new());
    }

    #[test]
    fn the_clip_is_found_in_the_installed_game() {
        let Ok(data) = std::env::var("SF_GAME_DATA") else { return };
        let files = GameFiles::open(Path::new(&data)).expect("game files");
        let found = clip_events(&files, "SwordStrike").expect("the clip is there");
        assert_eq!(found, vec![super::AnimationEvent { time: 0.4, function: "Shake".into() }]);
    }

    #[test]
    fn an_unknown_clip_fails_clearly() {
        let Ok(data) = std::env::var("SF_GAME_DATA") else { return };
        let files = GameFiles::open(Path::new(&data)).expect("game files");
        let error = clip_events(&files, "NoSuchClip").expect_err("unknown clip fails");
        assert!(error.to_string().contains("NoSuchClip"), "{error}");
    }
}
