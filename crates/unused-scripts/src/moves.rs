use sf_physics::math::{Vec3, vec3};
use sf_physics::script::length;
use sf_physics::unity::Object;
use sf_stage::Moment;

pub struct SetWorldPosition {
    pub world_position: Vec3,
}

impl SetWorldPosition {
    pub fn awake(&self, moment: &mut Moment) {
        moment.set_position(moment.node, self.world_position);
    }

    pub fn late_update(&self, moment: &mut Moment) {
        moment.set_position(moment.node, self.world_position);
    }
}

pub struct Scaler {
    pub speed: f32,
}

impl Scaler {
    pub fn update(&self, moment: &mut Moment) {
        const SQUARED_DISTANCE_OF_EQUAL_VECTORS: f32 = 9.999_999_4e-11;
        let by = moment.seconds * self.speed;
        let grown = moment.local().scale + vec3(by, by, by);
        if grown.magnitude_squared() >= SQUARED_DISTANCE_OF_EQUAL_VECTORS {
            moment.set_scale(moment.node, grown);
        }
    }
}

pub struct KillIfFast {
    pub threshold: f32,
    pub only_down: bool,
}

impl KillIfFast {
    pub fn kills(&self, velocity: Vec3) -> bool {
        length(velocity) > self.threshold && !self.only_down || velocity.y < -self.threshold
    }
}

pub struct MovePlayers {
    last_position: Vec3,
}

impl MovePlayers {
    pub fn start(moment: &Moment) -> Self {
        Self { last_position: moment.position(moment.node) }
    }

    pub fn fixed_update(&mut self, moment: &Moment, players: &mut [Vec3]) {
        let position = moment.position(moment.node);
        if moment.is_fight_on {
            for player in players {
                *player += position - self.last_position;
            }
        }
        self.last_position = position;
    }
}

pub struct SetChildrenFree {
    pub allow_for_parent: bool,
}

impl SetChildrenFree {
    pub fn start(&self, moment: &mut Moment) {
        if self.allow_for_parent || moment.own().parent.is_none() {
            Self::set_free(moment);
        }
    }

    pub fn set_free(moment: &mut Moment) {
        moment.children_of(moment.node).into_iter().rev().for_each(|child| moment.free(child));
        moment.destroy(moment.node);
    }
}

pub struct Prop {
    pub part: usize,
}

impl Prop {
    pub fn destroy(&self, moment: &mut Moment) {
        const PARTICLES_LAST: f32 = 3.0;
        moment.free(self.part);
        moment.play_particles(self.part);
        moment.remove_after(self.part, PARTICLES_LAST);
        moment.destroy(moment.node);
    }
}

pub struct AddRandomTorqueAndForce {
    pub local: bool,
    pub force: Vec3,
    pub torque: Vec3,
    pub random: f32,
}

impl AddRandomTorqueAndForce {
    pub fn start(&self, own: &Object, inside_unit_spheres: [Vec3; 2]) -> [Vec3; 2] {
        let [other_force, other_torque] = inside_unit_spheres.map(|drawn| drawn * self.random);
        let force = self.force * (1.0 - self.random) + other_force;
        let torque = self.torque * (1.0 - self.random) + other_torque;
        [force, torque].map(|push| if self.local { own.turned_back(push) } else { push })
    }
}
