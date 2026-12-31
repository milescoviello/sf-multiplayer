use sf_maps::animation::AnimationEvent;
use sf_maps::{Call, CallAction, NodeId};

use super::Script;
use crate::moment::Moment;

#[derive(Clone)]
pub struct AnimationEvents {
    left: Vec<(f32, CallAction)>,
    seconds: f32,
}

impl AnimationEvents {
    pub fn of(events: &[AnimationEvent]) -> Self {
        let action = |event: &AnimationEvent| match event.function.as_str() {
            "Shake" => Some((event.time, CallAction::Shake { which: None })),
            _ => None,
        };
        Self { left: events.iter().filter_map(action).collect(), seconds: 0.0 }
    }
}

impl Script for AnimationEvents {
    fn play_clips(&mut self, moment: &mut Moment) {
        let node = moment.node as NodeId;
        let due = self.left.extract_if(.., |(time, _)| self.seconds >= *time);
        moment.asked.extend(due.map(|(_, action)| Call { node, action }));
        self.seconds += moment.seconds;
    }
}
