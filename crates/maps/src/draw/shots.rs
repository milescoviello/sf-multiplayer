use serde::{Deserialize, Serialize};

use super::screen::record;
use super::{Art, AudioSource, Scene};
use crate::extract::hierarchy::{Hierarchy, RawNode};
use crate::managed::{Record, Value};
use crate::model::CodeAnimation;
use crate::unity::{Pointer, Result, fail};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RayCastForward {
    pub speed: f32,
    pub friction: f32,
    pub hard_friction: bool,
    pub mask: u32,
    pub dont_change_mask: bool,
    pub spread: f32,
    pub ignore_players: bool,
    pub ignore_rotation: bool,
    pub only_bosses: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectileCollision {
    pub force: f32,
    pub torso_force: f32,
    pub damage: f32,
    pub seconds_to_reach_full_damage: f32,
    pub hard_damage_scale: bool,
    pub freezes: bool,
    pub seconds_to_destroy_after_collision: f32,
    pub never_stop: bool,
    pub stop_moving_when_hit_something: bool,
    pub give_local_damage_only: bool,
    pub clips: i32,
    pub clips2: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectileBounce {
    pub bounces: i32,
    pub lose_team_on_bounce: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gravity {
    pub amount: f32,
    pub force: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Flight {
    pub node: usize,
    pub starts_ahead: Option<f32>,
    pub forward: RayCastForward,
    pub collision: ProjectileCollision,
    pub bounce: Option<ProjectileBounce>,
    pub gravity: Option<Gravity>,
    pub removes_particles: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotComponent {
    Renderer,
    Animation,
    Particles,
    Collider,
    PlayMoves,
    TimeEvent,
    SetParticlesFree,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotEventAction {
    SetActive(bool),
    SetEnabled(bool),
    Play,
    Stop,
    Go,
    Shake,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShotEvent {
    pub node: usize,
    pub component: ShotComponent,
    pub action: ShotEventAction,
}

#[derive(Clone, Debug, Default)]
pub struct ShotEvents {
    pub hit: Vec<ShotEvent>,
    pub bounce: Vec<ShotEvent>,
}

#[derive(Clone, Debug)]
pub struct ShotAnimation {
    pub own: CodeAnimation,
    pub on_end: Vec<ShotEvent>,
    pub random_value: Option<[f32; 2]>,
    pub enabled: bool,
}

pub struct Shot {
    pub scene: Scene,
    pub flights: Vec<Flight>,
    pub events: Vec<ShotEvents>,
    pub animations: Vec<Option<ShotAnimation>>,
    pub spins: Vec<(usize, [f32; 3])>,
    pub seconds: f32,
    pub flight_with_the_speaker: Option<usize>,
}

impl Art {
    pub fn shots(&mut self) -> Result<Vec<Option<Shot>>> {
        let character = self.character_prefab()?;
        let Some(rack) = character.child(0, "Weapons") else { return fail("the character has no weapons") };
        character.nodes[rack].children.iter().map(|held| self.shot(&character, *held)).collect()
    }

    fn shot(&mut self, character: &Hierarchy, held: usize) -> Result<Option<Shot>> {
        let Some(weapon) = character.script(held, "Weapon") else { return Ok(None) };
        let settings = self.settings.read(&self.files, &weapon.at)?.values;
        let Value::Reference(shot) = settings.get("projectile")? else { return fail("a weapon that shoots no object") };
        let Some(shot) = self.files.follow(&weapon.at, *shot)? else { return Ok(None) };
        self.shot_of(&shot).map(Some)
    }

    pub(super) fn shot_of(&mut self, prefab: &Pointer) -> Result<Shot> {
        let hierarchy = Hierarchy::prefab(&self.files, prefab)?;
        let mut flights = Vec::new();
        let mut events = Vec::new();
        for (node, raw) in hierarchy.nodes.iter().enumerate() {
            if let Some((flight, own)) = self.flight(&hierarchy, node, raw)? {
                flights.push(flight);
                events.push(own);
            }
        }
        let (mut animations, mut spins) = (Vec::new(), Vec::new());
        for (node, raw) in hierarchy.nodes.iter().enumerate() {
            animations.push(self.animation(&hierarchy, raw)?);
            if let Some(spin) = self.enabled_script(raw, "Spin")? {
                spins.push((node, spin.vector("spinVector")?));
            }
        }
        let seconds = self.enabled_script(&hierarchy.nodes[0], "RemoveAfterSeconds")?;
        let seconds = seconds.map_or(Ok(f32::MAX), |script| script.number("time"))?;
        let speaker = self.speaker(&hierarchy, 0)?;
        let above = std::iter::successors(speaker, |node| hierarchy.nodes[*node].parent);
        let flight_with_the_speaker =
            above.filter_map(|node| flights.iter().position(|flight: &Flight| flight.node == node)).last();
        let scene = self.read(&hierarchy)?.copy_of(0);
        Ok(Shot { scene, flights, events, animations, spins, seconds, flight_with_the_speaker })
    }

    fn speaker(&self, hierarchy: &Hierarchy, node: usize) -> Result<Option<usize>> {
        let raw = &hierarchy.nodes[node];
        if !raw.object.active {
            return Ok(None);
        }
        if AudioSource::of(&self.files, raw)?.is_some() {
            return Ok(Some(node));
        }
        let mut below = raw.children.iter().map(|child| self.speaker(hierarchy, *child));
        below.find_map(Result::transpose).transpose()
    }

    fn enabled_script(&self, raw: &RawNode, name: &str) -> Result<Option<Record>> {
        let Some(script) = raw.components.iter().find(|part| part.script.as_deref() == Some(name)) else {
            return Ok(None);
        };
        let settings = self.settings.read(&self.files, &script.at)?;
        Ok(settings.enabled.then_some(settings.values))
    }

    fn animation(&self, hierarchy: &Hierarchy, raw: &RawNode) -> Result<Option<ShotAnimation>> {
        let Some(script) = raw.components.iter().find(|part| part.script.as_deref() == Some("CodeAnimation")) else {
            return Ok(None);
        };
        let settings = self.settings.read(&self.files, &script.at)?;
        let values = settings.values;
        let (own, end) = super::screen::code_animation_with_end(&values)?;
        let on_end = self.events_from_values(hierarchy, &script.at, &end)?;
        let random_value = match self.enabled_script(raw, "RandomValue")? {
            Some(random) => Some([random.number("min")?, random.number("max")?]),
            None => None,
        };
        Ok(Some(ShotAnimation { own, on_end, random_value, enabled: settings.enabled }))
    }

    fn events(&self, hierarchy: &Hierarchy, at: &Pointer, record: &Record, field: &str) -> Result<Vec<ShotEvent>> {
        let Value::Record(event) = record.get(field)? else { return fail(format!("{field} is not an event")) };
        let Value::Record(persistent) = event.get("m_PersistentCalls")? else {
            return fail("the event has no persistent calls");
        };
        let Value::List(calls) = persistent.get("m_Calls")? else { return fail("the event calls are not a list") };
        self.events_from_values(hierarchy, at, calls)
    }

    fn events_from_values(&self, hierarchy: &Hierarchy, at: &Pointer, calls: &[Value]) -> Result<Vec<ShotEvent>> {
        let mut found = Vec::new();
        for call in calls {
            let Value::Record(call) = call else { continue };
            if call.integer("m_CallState")? == 0 {
                continue;
            }
            let Value::Reference(target) = call.get("m_Target")? else { continue };
            let Some(node) = hierarchy.owner(&self.files, at, *target)? else { continue };
            let Some(target_at) = self.files.follow(at, *target)? else { continue };
            let Value::Text(method) = call.get("m_MethodName")? else { continue };
            let on = record(call, "m_Arguments")?.flag("m_BoolArgument")?;
            let action = match method.as_str() {
                "SetActive" => ShotEventAction::SetActive(on),
                "set_enabled" => ShotEventAction::SetEnabled(on),
                "Play" => ShotEventAction::Play,
                "Stop" => ShotEventAction::Stop,
                "GO" => ShotEventAction::Go,
                "Shake" => ShotEventAction::Shake,
                _ => continue,
            };
            found.push(ShotEvent { node, component: self.component_of(&target_at), action });
        }
        Ok(found)
    }

    fn component_of(&self, at: &Pointer) -> ShotComponent {
        let class = at.class().unwrap_or_default();
        match self.files.script_name(at).as_deref() {
            Some("CodeAnimation") => ShotComponent::Animation,
            Some("PlayMoveAnimations") => ShotComponent::PlayMoves,
            Some("TimeEvent") => ShotComponent::TimeEvent,
            Some("SetPArticlesFree") => ShotComponent::SetParticlesFree,
            _ if class == 198 => ShotComponent::Particles,
            _ if matches!(class, 64 | 65 | 135 | 136) => ShotComponent::Collider,
            _ if matches!(class, 33 | 137 | 199) => ShotComponent::Renderer,
            _ => ShotComponent::Other,
        }
    }

    fn flight(&self, hierarchy: &Hierarchy, node: usize, raw: &RawNode) -> Result<Option<(Flight, ShotEvents)>> {
        let Some(forward) = self.enabled_script(raw, "RayCastForward")? else { return Ok(None) };
        let Some(collision) = self.enabled_script(raw, "ProjectileCollision")? else {
            return fail("a bullet that does nothing where it hits");
        };
        let collision_script = raw.components.iter().find(|part| part.script.as_deref() == Some("ProjectileCollision"));
        let hit = collision_script
            .map(|script| self.events(hierarchy, &script.at, &collision, "hitEvent"))
            .transpose()?
            .unwrap_or_default();
        let gravity = self.enabled_script(raw, "Gravity")?;
        let bounce = self.enabled_script(raw, "ProjectileBounce")?;
        let bounce_script = raw.components.iter().find(|part| part.script.as_deref() == Some("ProjectileBounce"));
        let bounce_events = match (bounce.as_ref(), bounce_script) {
            (Some(bounce), Some(script)) => self.events(hierarchy, &script.at, bounce, "bounceEvent")?,
            _ => vec![],
        };
        let ahead = self.enabled_script(raw, "MoveTransform")?;
        let is_icy = self.enabled_script(raw, "IceEffect")?.is_some();
        let names_the_ice = matches!(collision.get("SpecialEffect")?, Value::Text(effect) if effect == "IceSpecial");
        let has_a_speaker = self.speaker(hierarchy, 0)?.is_some();
        let clips = |name: &str| match collision.get(name)? {
            Value::List(clips) if has_a_speaker => Ok(clips.len() as i32),
            Value::List(_) => Ok(0),
            _ => fail(format!("{name} is not a list")),
        };
        let flight = Flight {
            node,
            starts_ahead: ahead.map(|ahead| ahead.number("amount")).transpose()?,
            forward: RayCastForward {
                speed: forward.number("speed")?,
                friction: forward.number("friction")?,
                hard_friction: forward.flag("hardFriction")?,
                mask: forward.integer("mask")? as u32,
                dont_change_mask: forward.flag("dontChangeMask")?,
                spread: forward.number("spread")?,
                ignore_players: forward.flag("ignorePlayers")?,
                ignore_rotation: forward.flag("ignoreRotation")?,
                only_bosses: forward.flag("onlyBosses")?,
            },
            collision: ProjectileCollision {
                force: collision.number("force")?,
                torso_force: collision.number("torsoForce")?,
                damage: collision.number("damage")?,
                seconds_to_reach_full_damage: collision.number("secondsToReachFullDamage")?,
                hard_damage_scale: collision.flag("hardDamageScale")?,
                freezes: is_icy && names_the_ice,
                seconds_to_destroy_after_collision: collision.number("secondsToDestroyAfterCollision")?,
                never_stop: collision.flag("neverStop")?,
                stop_moving_when_hit_something: collision.flag("stopMovingWhenHitSomething")?,
                give_local_damage_only: collision.flag("m_GiveLocalDamageOnly")?,
                clips: clips("clips")?,
                clips2: clips("clips2")?,
            },
            bounce: bounce.map(|bounce| bounce_of(&bounce)).transpose()?,
            gravity: gravity.map(|gravity| gravity_of(&gravity)).transpose()?,
            removes_particles: self.enabled_script(raw, "RemoveParticles")?.is_some(),
        };
        Ok(Some((flight, ShotEvents { hit, bounce: bounce_events })))
    }
}

fn bounce_of(bounce: &Record) -> Result<ProjectileBounce> {
    let (bounces, lose_team_on_bounce) = (bounce.integer("bounces")? as i32, bounce.flag("loseTeamOnBounce")?);
    Ok(ProjectileBounce { bounces, lose_team_on_bounce })
}

fn gravity_of(gravity: &Record) -> Result<Gravity> {
    Ok(Gravity { amount: gravity.number("amount")?, force: gravity.number("force")? })
}
