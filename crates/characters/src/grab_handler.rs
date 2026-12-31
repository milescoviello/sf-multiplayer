use serde::{Deserialize, Serialize};
use sf_maps::managed::Record;
use sf_maps::{Curve, Result, UnityRandom, evaluate};
use sf_physics::math::{Vec3, vec3};
use sf_physics::{BodyId, Push, Scene};
use sf_stage::{Coroutines, Yield};

use super::grabber::Grabber;
use super::{CharacterInformation, FromScript, count};

pub struct Grabbed<'a> {
    pub info: &'a mut CharacterInformation,
    pub main_rig: BodyId,
    pub drag_handlers: &'a [BodyId],
}

pub trait Characters {
    fn own(&mut self) -> &mut CharacterInformation;
    fn grabbed(&mut self, character: usize) -> Option<Grabbed<'_>>;
}

impl Characters for CharacterInformation {
    fn own(&mut self) -> &mut CharacterInformation {
        self
    }

    fn grabbed(&mut self, _: usize) -> Option<Grabbed<'_>> {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holds {
    SomethingWithAController,
    Character(usize),
    Something,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thrown {
    pub shake: Vec3,
    pub is_being_thrown: Option<BodyId>,
}

#[derive(Clone, Debug)]
struct ThrowObject {
    target: BodyId,
    t: f32,
    m: f32,
    dir: Vec3,
    settings: Option<usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GrabHandler {
    pub is_grabbing: bool,
    pub is_holding_something: bool,
    pub is_holding_something_anchored: bool,
    pub is_carrying_something: bool,
    pub grab_strength: f32,
    pub animation_length: f32,
    pub animation_curve: Curve,
    pub grab_clips: i32,
    #[serde(skip)]
    pub grabbers: Vec<Grabber>,
    #[serde(skip)]
    pub held_rig: Option<BodyId>,
    #[serde(skip)]
    pub are_colliders_disabled: bool,
    #[serde(skip)]
    info: Option<usize>,
    #[serde(skip)]
    counter: f32,
    #[serde(skip)]
    coroutines: Coroutines<ThrowObject>,
}

impl Default for GrabHandler {
    fn default() -> Self {
        Self {
            is_grabbing: false,
            is_holding_something: false,
            is_holding_something_anchored: false,
            is_carrying_something: false,
            grab_strength: 1.0,
            animation_length: 0.4,
            animation_curve: Curve { keys: vec![] },
            grab_clips: 0,
            grabbers: vec![],
            held_rig: None,
            are_colliders_disabled: false,
            info: None,
            counter: 0.0,
            coroutines: Coroutines::default(),
        }
    }
}

impl FromScript for GrabHandler {
    const SCRIPT: &'static str = "GrabHandler";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            is_grabbing: values.flag("isGrabbing")?,
            is_holding_something: values.flag("isHoldingSomething")?,
            is_holding_something_anchored: values.flag("isHoldingSomethingAnchored")?,
            is_carrying_something: values.flag("isCarryingSomething")?,
            grab_strength: values.number("grabStrength")?,
            animation_length: values.number("animationLength")?,
            animation_curve: values.curve("animationCurve")?.clone(),
            grab_clips: count(values, "grabClips")?,
            ..Self::default()
        })
    }
}

impl GrabHandler {
    pub fn counter(&self) -> f32 {
        self.counter
    }

    pub fn info(&self) -> Option<usize> {
        self.info
    }

    pub fn how_many_are_thrown(&self) -> usize {
        self.coroutines.how_many_wait()
    }

    pub fn start_grab(&mut self, holds: Holds, random: &mut UnityRandom) -> Option<i32> {
        self.are_colliders_disabled = true;
        if holds != Holds::SomethingWithAController {
            self.info = if let Holds::Character(character) = holds { Some(character) } else { None };
        }
        self.is_holding_something_anchored |= !matches!(holds, Holds::Character(_));
        self.is_holding_something = true;
        (self.grab_clips > 0).then(|| random.range(0, self.grab_clips))
    }

    pub fn end_grab(&mut self, characters: &mut impl Characters) {
        let is_holding = self.is_holding_something || self.is_holding_something_anchored;
        if !self.is_grabbing && !is_holding && !self.is_carrying_something {
            return;
        }
        self.are_colliders_disabled = false;
        if self.is_holding_something_anchored {
            characters.own().since_wall = 0.0;
        }
        (self.is_grabbing, self.is_holding_something) = (false, false);
        (self.is_holding_something_anchored, self.is_carrying_something) = (false, false);
        self.held_rig = None;
        if let Some(Grabbed { info, .. }) = self.info.take().and_then(|character| characters.grabbed(character)) {
            info.is_being_grabbed = false;
        }
    }

    pub fn fixed_update(
        &mut self,
        characters: &mut impl Characters,
        (scene, torso): (&mut Scene, BodyId),
        seconds: f32,
    ) {
        const GROWS_PER_SECOND: f64 = 0.3_f32 as f64;
        self.counter += seconds;
        let grown = f64::from(self.grab_strength) + f64::from(seconds) * GROWS_PER_SECOND;
        self.grab_strength = (grown as f32).clamp(-0.5, 1.0);
        if self.grab_strength < 0.0 {
            self.end_grab(characters);
        }
        if let Some(held) = self.held_rig.filter(|_| self.is_carrying_something && self.info.is_none()) {
            carry(scene, held, torso);
        }
        self.counter = if self.is_holding_something { 0.0 } else { self.counter + seconds };
    }

    pub(crate) fn weaken(&mut self, damage: f32) {
        const DAMAGE_PER_STRENGTH: f64 = 25.0;
        self.grab_strength = (f64::from(self.grab_strength) - f64::from(damage) / DAMAGE_PER_STRENGTH) as f32;
    }

    pub fn start_new_grab(&mut self) {
        const BETWEEN_GRABS: f32 = 0.5;
        self.is_grabbing |= self.counter > BETWEEN_GRABS;
    }

    pub fn stop_grabbing(&mut self, characters: &mut impl Characters) {
        self.end_grab(characters);
    }

    pub fn begin_a_frame(&mut self, seconds: f32) {
        self.coroutines.begin_a_frame(seconds);
    }

    pub fn throw(
        &mut self,
        characters: &mut impl Characters,
        scene: &mut Scene,
        dir: Vec3,
        seconds: f32,
    ) -> Option<Thrown> {
        const LIES_FOR: f32 = 0.5;
        const DRAG: f32 = 3.0;
        let target = self.held_rig?;
        if let Some(Grabbed { info, drag_handlers, .. }) = self.grabbed(characters) {
            info.since_fallen = -LIES_FOR;
            set_drag_now(scene, drag_handlers, DRAG);
        }
        let own = ThrowObject { target, t: 0.0, m: 2.0, dir, settings: self.info };
        self.throw_object(own, characters, scene, (dir, seconds))
    }

    pub fn throw_on(
        &mut self,
        characters: &mut impl Characters,
        scene: &mut Scene,
        aim: Vec3,
        seconds: f32,
    ) -> Vec<Thrown> {
        let due = self.coroutines.due_after_the_updates();
        due.into_iter().filter_map(|own| self.throw_object(own, characters, scene, (aim, seconds))).collect()
    }

    fn grabbed<'a>(&self, characters: &'a mut impl Characters) -> Option<Grabbed<'a>> {
        characters.grabbed(self.info?)
    }

    fn throw_object(
        &mut self,
        mut own: ThrowObject,
        characters: &mut impl Characters,
        scene: &mut Scene,
        (aim, seconds): (Vec3, f32),
    ) -> Option<Thrown> {
        const SHAKE: f32 = 0.5;
        if own.t < 1.0 {
            let share = f64::from(seconds) * f64::from(own.m) / f64::from(self.animation_length);
            own.t = (f64::from(own.t) + share) as f32;
            self.push(&own, characters, scene, seconds);
            self.coroutines.wait(Yield::Null, own);
            return None;
        }
        if !self.let_fly(&own, characters, scene) {
            return None;
        }
        let is_being_thrown = self.info.is_none().then_some(own.target);
        self.grabbers.iter_mut().for_each(Grabber::let_it_go);
        self.end_grab(characters);
        Some(Thrown { shake: aim * SHAKE, is_being_thrown })
    }

    fn push(&self, own: &ThrowObject, characters: &mut impl Characters, scene: &mut Scene, seconds: f32) {
        const PUSHES_ITS_MIDDLE_BY: f32 = 500.0;
        const PUSHES_A_LIMB_BY: f32 = 700.0;
        const PUSHES_A_THING_BY: f32 = 3_000_000.0;
        let power = own.dir * evaluate(&self.animation_curve, own.t);
        if let Some(Grabbed { main_rig, .. }) = self.grabbed(characters) {
            scene.bodies[main_rig].shove(power * PUSHES_ITS_MIDDLE_BY, Push::Acceleration);
            scene.bodies[own.target].shove(power * seconds * PUSHES_A_LIMB_BY, Push::Acceleration);
        } else {
            scene.bodies[own.target].shove(power * seconds * PUSHES_A_THING_BY, Push::Force);
        }
    }

    fn let_fly(&self, own: &ThrowObject, characters: &mut impl Characters, scene: &mut Scene) -> bool {
        const THROWS_ITS_MIDDLE_BY: f32 = 40.0;
        const THROWS_A_LIMB_BY: f32 = 70.0;
        const THROWS_A_THING_BY: f32 = 1000.0;
        const DRAG: f32 = 2.0;
        let Some(Grabbed { info, main_rig, .. }) = self.grabbed(characters) else {
            scene.bodies[own.target].shove(own.dir * THROWS_A_THING_BY, Push::Impulse);
            return true;
        };
        scene.bodies[main_rig].shove(own.dir * THROWS_ITS_MIDDLE_BY, Push::Velocity);
        scene.bodies[own.target].shove(own.dir * THROWS_A_LIMB_BY, Push::Velocity);
        let Some(settings) = own.settings else { return false };
        info.since_thrown = 0.0;
        if let Some(Grabbed { drag_handlers, .. }) = characters.grabbed(settings) {
            set_drag_now(scene, drag_handlers, DRAG);
        }
        true
    }
}

fn set_drag_now(scene: &mut Scene, drag_handlers: &[BodyId], drag: f32) {
    for body in drag_handlers {
        let own = &mut scene.bodies[*body];
        (own.drag, own.spin_drag) = (drag, drag);
    }
}

fn carry(scene: &mut Scene, held: BodyId, torso: BodyId) {
    const HANGS_BELOW: f64 = 0.3_f32 as f64;
    const ABOVE_THE_TORSO: f64 = 1.7_f32 as f64;
    const PULLS_BY: f32 = 30_000.0;
    const KEEPS: f32 = 0.85;
    let torso = f64::from(scene.bodies[torso].pose().position.y);
    let own = &mut scene.bodies[held];
    let at = own.pose().position;
    if f64::from(at.y) > torso - HANGS_BELOW {
        let there = vec3(at.x, (torso + ABOVE_THE_TORSO) as f32, at.z);
        own.shove((there - at) * PULLS_BY, Push::Force);
    }
    own.velocity *= KEEPS;
}
