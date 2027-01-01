use sf_maps::CallAction;

use crate::level::Happening;
use crate::moment::Moment;

pub struct DisableIfPlayed;

impl DisableIfPlayed {
    pub(crate) fn start(moment: &mut Moment) {
        if moment.stage.has_played {
            moment.set_active(moment.node, false);
            moment.happened.push(Happening::Called { node: moment.node, action: CallAction::StartMusic });
        }
    }
}
