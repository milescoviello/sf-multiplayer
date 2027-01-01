use super::hierarchy::{Component, Hierarchy, RawNode};
use super::scripts::{self, EventCall};
use super::tree::TreeReader;
use crate::draw::{AUDIO_SOURCE, PARTICLE_SYSTEM};
use crate::model::{Call, CallAction, NodeId};
use crate::unity::{Pointer, Result, fail};

impl TreeReader<'_> {
    fn place_among_its_kind(node: &RawNode, script: &str, target: Option<&Pointer>) -> Result<Option<usize>> {
        let mut place = 0;
        for own in node.components.iter().filter(|own| own.script.as_deref() == Some(script)) {
            if target.is_some_and(|target| target.key() == own.at.key()) {
                return Ok(Some(place));
            }
            place += usize::from(scripts::open(own.at.read()?)?.0);
        }
        Ok(None)
    }

    pub(super) fn calls(&self, hierarchy: &Hierarchy, at: &Pointer, calls: Vec<EventCall>) -> Result<Vec<Call>> {
        let mut found = Vec::new();
        for call in calls {
            let target = self.files.follow(at, call.target)?;
            let script = target.as_ref().and_then(|target| self.files.script_name(target));
            if let Some(node) = hierarchy.node_of(at).filter(|_| script.as_deref() == Some("MusicHandler")) {
                found.push(Call { node: node as NodeId, action: CallAction::StartMusic });
                continue;
            }
            let Some(node) = hierarchy.owner(self.files, at, call.target)? else { continue };
            let on = call.flag;
            let is_target = |own: &&Component| target.as_ref().is_some_and(|target| target.key() == own.at.key());
            let class = hierarchy.nodes[node].components.iter().find(is_target).map(|own| own.class);
            let action = match (script.as_deref(), call.method.as_str()) {
                (None, "Play") if class == Some(PARTICLE_SYSTEM) => CallAction::PlayParticles,
                (None, "Stop") if class == Some(PARTICLE_SYSTEM) => CallAction::StopParticles,
                (None, "Play") if class == Some(AUDIO_SOURCE) => CallAction::PlaySound,
                (None, "SetActive") => CallAction::SetActive { on },
                (None, "PlayOneShot") => CallAction::PlayOneShot { clip: call.object.path },
                (None, "set_isKinematic") => CallAction::SetKinematic { on },
                (None, "set_enabled") => CallAction::EnableCollider { on },
                (Some("CodeAnimation"), "Play") => CallAction::PlayAnimation,
                (Some("CodeAnimation"), "StopAllCoroutines") => CallAction::StopAnimations,
                (Some("PlayRandomClip"), "set_enabled") if on => CallAction::EnableRandomClip,
                (Some("Translate"), "set_enabled") => CallAction::EnableTranslate { on },
                (Some("OutOfBoundsEvent"), "Go") => CallAction::GoOutOfBounds,
                (Some("SetPArticlesFree"), "GO") => CallAction::FreeParticles,
                (Some("PlayParticles"), "GO") => {
                    let plays = |node: &NodeId| {
                        hierarchy.nodes[*node as usize].components.iter().any(|own| own.class == PARTICLE_SYSTEM)
                    };
                    let below = hierarchy.active_descendants(node).into_iter().map(|node| node as NodeId).filter(plays);
                    found.extend(below.map(|node| Call { node, action: CallAction::PlayParticles }));
                    continue;
                }
                (Some("FallingRock"), "Go") => CallAction::RockGo,
                (Some("FallingRock"), "Fall") => CallAction::RockFall,
                (Some("CodeStateAnimation"), "Switch") => CallAction::SwitchState,
                (Some("SpawnObjectAfterDelay"), "StartCounting") => CallAction::StartCounting,
                (Some("CountDown"), "Countdown") => CallAction::CountDown,
                (Some("SpawnObjectAfterDelay"), "Spawn") => CallAction::Spawn,
                (Some("SpawnObject"), "GO") => CallAction::SpawnObject,
                (Some("Explosion"), "Explode") => CallAction::Explode {
                    which: Self::place_among_its_kind(&hierarchy.nodes[node], "Explosion", target.as_ref())?,
                },
                (Some("DestroyObject"), "GO") => CallAction::Destroy,
                (Some("PlayMoveAnimations"), "GO") => CallAction::PlayMoves,
                (Some("DamageEvent"), "GO") => CallAction::DamageEvent,
                (Some("ForceEvent"), "GO") => CallAction::ForceEvent,
                (Some("AddShake"), "Shake") => CallAction::Shake {
                    which: Self::place_among_its_kind(&hierarchy.nodes[node], "AddShake", target.as_ref())?,
                },
                (Some("KIllAllOutOfRange"), "GO") => CallAction::KillAllOutOfRange,
                (Some("TimeEvent"), "Go") => CallAction::FireTimeEvent,
                (Some("TimeEvent"), "Stop") => CallAction::StopTimeEvent,
                (Some("TimeEvent"), "StopAndHide") => CallAction::StopAndHideTimeEvent,
                (script, method) => return fail(format!("an event calls {}.{method}", script.unwrap_or("engine"))),
            };
            found.push(Call { node: node as NodeId, action });
        }
        Ok(found)
    }
}
