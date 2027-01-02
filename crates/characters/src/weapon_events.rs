use serde::{Deserialize, Serialize};
use sf_maps::draw::{calls, code_animation};
use sf_maps::managed::{Record, Value};
use sf_maps::{Call, CharacterPart, Result, UnityRandom, fail};
use sf_physics::math::Vec3;
use sf_stage::{AnimationTarget, CodeAnimation, Frame, Property};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum WeaponCall {
    SetActive { part: usize, on: bool },
    Play { part: usize },
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct WeaponEvents {
    pub swing_event: Vec<WeaponCall>,
    pub ready_to_shoot_event: Vec<WeaponCall>,
    parts: Vec<CalledPart>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CalledPart {
    part: usize,
    is_active: bool,
    scale: Vec3,
    animation: Option<sf_maps::CodeAnimation>,
}

#[derive(Clone, Debug)]
pub struct WeaponPart {
    pub part: usize,
    pub is_active: bool,
    pub scale: Vec3,
    has_started: bool,
    is_awake: bool,
    animation: Option<CodeAnimation>,
}

impl WeaponCall {
    fn part(self) -> usize {
        match self {
            Self::SetActive { part, .. } | Self::Play { part } => part,
        }
    }

    fn read(call: &Value) -> Result<Option<Self>> {
        let Value::Record(call) = call else { return fail("a call without settings") };
        let method = call.text("m_MethodName")?;
        let Some(part) = call.part("m_Target")? else { return fail(format!("{method} is called on nothing")) };
        Ok(match method {
            "SetActive" => {
                let Value::Record(arguments) = call.get("m_Arguments")? else { return fail("a call without values") };
                Some(Self::SetActive { part, on: arguments.flag("m_BoolArgument")? })
            }
            "Play" => Some(Self::Play { part }),
            "DoBlink" => None,
            other => return fail(format!("a weapon calls {other}")),
        })
    }
}

impl WeaponEvents {
    pub(crate) fn read(parts: &[CharacterPart], values: &Record) -> Result<Self> {
        let event = |name: &str| -> Result<Vec<WeaponCall>> {
            calls(values, name)?.iter().filter_map(|call| WeaponCall::read(call).transpose()).collect()
        };
        let (swing_event, ready_to_shoot_event) = (event("swingEvent")?, event("readyToShootEvent")?);
        let mut called: Vec<usize> = swing_event.iter().chain(&ready_to_shoot_event).map(|call| call.part()).collect();
        called.sort_unstable();
        called.dedup();
        let called = called.into_iter().map(|part| CalledPart::read(parts, part));
        Ok(Self { swing_event, ready_to_shoot_event, parts: called.collect::<Result<_>>()? })
    }

    pub(crate) fn has_part(&self, part: usize) -> bool {
        self.parts.iter().any(|called| called.part == part)
    }

    pub(crate) fn parts(&self) -> Vec<WeaponPart> {
        self.parts.iter().map(WeaponPart::new).collect()
    }
}

impl CalledPart {
    fn read(parts: &[CharacterPart], part: usize) -> Result<Self> {
        let CharacterPart { active, scale, scripts, .. } = &parts[part];
        let animation = scripts.iter().find(|script| script.script.name.as_ref() == "CodeAnimation");
        let animation = animation.map(|script| code_animation(&script.values)).transpose()?;
        Ok(Self { part, is_active: *active, scale: Vec3::from_array(*scale), animation })
    }

    pub(crate) fn animated(parts: &[CharacterPart], of: impl Iterator<Item = usize>) -> Result<Vec<Self>> {
        let read = of.map(|part| Self::read(parts, part));
        read.filter(|own| own.as_ref().map_or(true, |own| own.animation.is_some())).collect()
    }
}

impl WeaponPart {
    pub(crate) fn new(CalledPart { part, is_active, scale, animation }: &CalledPart) -> Self {
        let (has_started, is_awake) = (false, false);
        let mut own =
            Self { part: *part, is_active: *is_active, scale: *scale, has_started, is_awake, animation: None };
        own.animation = animation.as_ref().map(|animation| CodeAnimation::awake(animation, [1.0, 0.0], &mut own));
        own
    }

    pub(crate) fn on_enable(&mut self, frame: Frame, random: &mut UnityRandom) {
        self.awake(random);
        self.animate(|animation, own| animation.on_enable(frame, own));
    }

    pub(crate) fn invoke(parts: &mut [Self], event: &[WeaponCall], frame: Frame, random: &mut UnityRandom) {
        for call in event {
            let Some(own) = parts.iter_mut().find(|own| own.part == call.part()) else { continue };
            match *call {
                WeaponCall::SetActive { on, .. } => {
                    if own.is_active && !on {
                        own.on_disable();
                    }
                    own.is_active = on;
                }
                WeaponCall::Play { .. } => {
                    if !std::mem::replace(&mut own.has_started, true) {
                        own.wake(random);
                    }
                    let is_active = own.is_active;
                    own.animate(|animation, own| animation.play(frame, own, is_active));
                }
            }
        }
    }

    /// A weapon calls its parts before the engine has woken them. `Play` wakes them itself, and the engine once more.
    pub(crate) fn awake(&mut self, random: &mut UnityRandom) {
        if self.is_active && !std::mem::replace(&mut self.is_awake, true) {
            self.has_started = true;
            self.wake(random);
        }
    }

    fn wake(&mut self, random: &mut UnityRandom) {
        self.animate(|animation, own| {
            animation.awake_again([1.0, random.between(0.0, animation.random_duration())], own);
        });
    }

    pub fn is_animated(&self) -> bool {
        self.animation.is_some()
    }

    pub(crate) fn on_disable(&mut self) {
        self.animate(CodeAnimation::on_disable);
    }

    pub(crate) fn end_of_frame(&mut self, frame: Frame) {
        self.animate(|animation, own| animation.end_of_frame(frame, own));
    }

    fn animate(&mut self, act: impl FnOnce(&mut CodeAnimation, &mut Self)) {
        if let Some(mut animation) = self.animation.take() {
            act(&mut animation, self);
            self.animation = Some(animation);
        }
    }
}

impl AnimationTarget for WeaponPart {
    fn has_rect_transform(&self) -> bool {
        false
    }

    fn get(&self, _: Property) -> Vec3 {
        self.scale
    }

    fn set(&mut self, _: Property, to: Vec3) {
        self.scale = to;
    }

    fn set_active(&mut self, on: bool) {
        self.is_active = on;
    }

    fn invoke(&mut self, _: &[Call]) {}
}

#[cfg(test)]
mod tests {
    use sf_maps::{AnimationType, Curve, Key, UnityRandom};
    use sf_physics::math::vec3;
    use sf_stage::Frame;

    use super::{CalledPart, WeaponCall, WeaponEvents, WeaponPart};

    #[test]
    fn a_spike_grows_and_shrinks_in_a_time_of_its_own() {
        let key = |time: f32, value: f32| Key { time, value, slope_in: 1.0, slope_out: 1.0 };
        let breathes = sf_maps::CodeAnimation {
            animates: AnimationType::Scale,
            looping: true,
            play_on_awake: true,
            disables_object: false,
            in_real_time: false,
            axes: [true; 3],
            curve: Curve { keys: vec![key(0.0, 0.0), key(1.0, 1.0)] },
            duration: 0.5,
            random_duration: 0.5,
            multiplier: 1.0,
            first_delay: 0.0,
            loops: 0,
            on_end: vec![],
            synced: false,
        };
        let spike = CalledPart { part: 3, is_active: true, scale: vec3(2.0, 2.0, 2.0), animation: Some(breathes) };
        let (mut own, mut random) = (WeaponPart::new(&spike), UnityRandom::new(5));
        let frame = Frame::of(0.1);
        own.on_enable(frame, &mut random);
        let duration = 0.5 + UnityRandom::new(5).between(0.0, 0.5);
        assert!((own.scale.x - 2.0 * 0.1 / duration).abs() < 1e-5, "{}", own.scale.x);
        own.end_of_frame(frame);
        let grown = own.scale.x;
        assert!((grown - 2.0 * 0.2 / duration).abs() < 1e-5, "{grown}");
        own.on_disable();
        own.end_of_frame(frame);
        assert_eq!(own.scale, spike.scale, "what is put away takes its own size again");
        let drawn = random.state();
        own.on_enable(frame, &mut random);
        assert_eq!(random.state(), drawn, "the duration is drawn only once");
    }

    #[test]
    fn a_gun_hides_after_a_shot_and_grows_back_once_it_is_ready() {
        let key = |time: f32, value: f32| Key { time, value, slope_in: 1.0, slope_out: 1.0 };
        let grows = sf_maps::CodeAnimation {
            animates: AnimationType::Scale,
            looping: false,
            play_on_awake: false,
            disables_object: false,
            in_real_time: false,
            axes: [true; 3],
            curve: Curve { keys: vec![key(0.0, 0.0), key(1.0, 1.0)] },
            duration: 0.5,
            random_duration: 0.0,
            multiplier: 1.0,
            first_delay: 0.0,
            loops: 0,
            on_end: vec![],
            synced: false,
        };
        let part = 7;
        let events = WeaponEvents {
            swing_event: vec![WeaponCall::SetActive { part, on: false }],
            ready_to_shoot_event: vec![WeaponCall::SetActive { part, on: true }, WeaponCall::Play { part }],
            parts: vec![CalledPart { part, is_active: true, scale: vec3(2.0, 2.0, 2.0), animation: Some(grows) }],
        };
        let mut parts = events.parts();
        let frame = Frame::of(0.25);
        let random = &mut UnityRandom::new(0);
        WeaponPart::invoke(&mut parts, &events.swing_event, frame, random);
        assert!(!parts[0].is_active);
        WeaponPart::invoke(&mut parts, &events.ready_to_shoot_event, frame, random);
        assert!(parts[0].is_active && (parts[0].scale.x - 1.0).abs() < 1e-6);
        parts[0].end_of_frame(frame);
        assert!((parts[0].scale.x - 2.0).abs() < 1e-6);
    }
}
