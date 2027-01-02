use sf_maps::CallAction;
use sf_physics::math::{Quat, Transform};

use super::Script;
use crate::level::Happening;
use crate::moment::Moment;

#[derive(Clone)]
pub struct SpawnObject {
    own: sf_maps::SpawnObject,
    done: bool,
}

impl SpawnObject {
    pub fn new(own: sf_maps::SpawnObject) -> Self {
        Self { own, done: false }
    }

    fn go(&mut self, moment: &mut Moment) {
        if self.done {
            return;
        }
        let mut place = moment.object().place();
        if self.own.identity_rotation {
            place = Transform { rotation: Quat::IDENTITY, ..place };
        }
        let (by, hears_who_is_to_blame) = (moment.node, false);
        let made = self.own.obj.map(|effect| Happening::Make { effect, place, by, hears_who_is_to_blame });
        moment.happened.extend(made);
        if self.own.can_only_be_called_once {
            self.done = true;
        }
    }
}

impl Script for SpawnObject {
    fn called(&mut self, action: CallAction, moment: &mut Moment) {
        if action == CallAction::SpawnObject {
            self.go(moment);
        }
    }
}
