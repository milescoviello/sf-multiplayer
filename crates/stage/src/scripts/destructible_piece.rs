use sf_maps::{Call, CallAction, Destructible, Part};
use sf_physics::math::Vec3;
use sf_physics::script::{distance, length};
use sf_physics::{BodyId, Push};

use super::{Script, Touch};
use crate::level::{Happening, middle_in};
use crate::moment::Moment;
use crate::vector;

#[derive(Clone)]
pub struct DestructiblePiece {
    own: Destructible,
    sent_destruction_for_this_piece: bool,
}

impl DestructiblePiece {
    pub fn awake(own: &Destructible) -> Self {
        Self { own: own.clone(), sent_destruction_for_this_piece: false }
    }

    fn breaks(&self, force: Vec3, multiplier: f32, share: f64) -> bool {
        f64::from(length(force)) * f64::from(multiplier) * share > f64::from(self.own.threshold)
    }

    fn collide_online(&mut self, moment: &mut Moment, force: Vec3, multiplier: f32) {
        if self.sent_destruction_for_this_piece {
            return;
        }
        let mut breaks = (self.own.simple || self.own.event) && self.breaks(force, multiplier, 1.0);
        let mut told = multiplier;
        if !breaks {
            told *= if is_kinematic(moment) { 1.0 } else { 2.0 };
            breaks = self.breaks(force, told, 1.0);
        }
        if breaks {
            self.send_destruct_message(moment, force, told);
            self.sent_destruction_for_this_piece = true;
        }
    }

    fn send_destruct_message(&mut self, moment: &mut Moment, force: Vec3, multiplier: f32) {
        moment.happened.push(Happening::Break { node: moment.node, force, multiplier });
        if moment.stage.side.makes_shared_things() {
            self.network_force_destruction(moment, force, multiplier);
        }
    }

    fn network_force_simple_destruction(moment: &mut Moment) {
        moment.take_apart();
    }

    fn network_force_event(&self, moment: &mut Moment) {
        moment.asked.extend(self.own.calls.iter().cloned());
    }

    fn shatter(&self, moment: &mut Moment, rig: BodyId, force: Vec3, multiplier: f32) {
        const LOOSE: f64 = 0.8_f32 as f64;
        let share = if is_kinematic(moment) { 1.0 } else { LOOSE };
        if !self.breaks(force, multiplier, share) {
            return;
        }
        if is_kinematic(moment)
            && let Some(node) = self.own.ice_destruction_audio
        {
            moment.asked.push(Call { node, action: CallAction::PlayDestruction });
        }
        let center = moment.object().middle_of_looks(vector(self.own.middle));
        let strength = (f64::from(length(force)) / f64::from(self.own.threshold)) as f32;
        let reach = f64::from(strength) * f64::from(multiplier) * share;
        let parent = moment.own().parent.map_or(moment.node, |parent| parent as usize);
        let children = moment.below(parent);
        for node in children.iter().copied() {
            let Some(body) = moment.stage_body(node).filter(|body| *body != rig) else { continue };
            let other = moment.object_of(node).middle_of_looks(middle_in(&moment.tree.nodes[node]));
            let away = f64::from(distance(center, other));
            if away < reach {
                moment.set_kinematic(node, false);
                let share = (1.0 - away / reach) as f32;
                moment.stage.scene.bodies[body].shove(force * share * 300.0, Push::Impulse);
                moment.happened.push(Happening::Shake(force * multiplier * 0.001));
            }
        }
        moment.set_kinematic(moment.node, false);
        for node in children {
            let is_prop = moment.tree.nodes[node].parts.iter().any(|part| matches!(part, Part::Prop));
            if is_prop && f64::from(distance(center, moment.position(node))) < reach + 2.0 {
                moment.destroy(node);
            }
        }
    }
}

fn is_kinematic(moment: &Moment) -> bool {
    moment.body().is_some_and(|rig| moment.stage.scene.bodies[rig].is_kinematic)
}

impl Script for DestructiblePiece {
    fn on_collision_enter(&mut self, moment: &mut Moment, touch: &Touch) {
        let mass = touch.by.map(|rigidbody| moment.stage.scene.bodies[rigidbody].told_mass());
        let multiplier = match mass {
            Some(mass) if mass > 1000.0 => 50.0,
            Some(mass) if mass > 300.0 => 10.0,
            _ => 1.0,
        };
        let is_without_control =
            touch.by_a_person(moment).is_some_and(|controller| !moment.plays_here.contains(&controller));
        if moment.is_online() && mass.is_some_and(|mass| mass < 300.0) && is_without_control {
            return;
        }
        self.collide(moment, touch.rush * 0.1, multiplier);
    }

    fn collide(&mut self, moment: &mut Moment, force: Vec3, multiplier: f32) {
        if moment.is_online() {
            self.collide_online(moment, force, multiplier);
        } else {
            self.network_force_destruction(moment, force, multiplier);
        }
    }

    fn network_force_destruction(&mut self, moment: &mut Moment, force: Vec3, multiplier: f32) {
        if self.own.simple {
            if self.breaks(force, multiplier, 1.0) {
                Self::network_force_simple_destruction(moment);
            }
        } else if self.own.event {
            if self.breaks(force, multiplier, 1.0) {
                self.network_force_event(moment);
            }
        } else if let Some(rig) = moment.body() {
            self.shatter(moment, rig, force, multiplier);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::Arc;

    use sf_maps::{Body, Call, CallAction, Collider, Destructible, Node, Part, PhysicsSettings, Shape, Surface, Tree};
    use sf_physics::math::{Vec3, vec3};

    use super::DestructiblePiece;
    use crate::answers::{Answers, compare, list, yes};
    use crate::dice::Dice;
    use crate::scripts::{Script, Touch};
    use crate::{Happening, Level, Luck, Moment, People, Side, Stage};

    const ICE: u32 = 0;
    const OWN: usize = 1;
    const AUDIO: u32 = 90;
    const CALLED: u32 = 91;
    const MASSES: [f32; 4] = [50.0, 250.0, 400.0, 1200.0];

    fn words(value: Vec3) -> String {
        value.to_array().map(|part| format!("{:08x}", (part + 0.0).to_bits())).join(",")
    }

    fn share(dice: &mut Dice, parts: f32) -> f32 {
        dice.roll(17) as f32 / parts
    }

    fn force(dice: &mut Dice) -> Vec3 {
        let mut part = |parts: f32| (dice.roll(33) as f32 - 16.0) / parts;
        let y = part(7.0);
        vec3(0.0, y, part(3.0))
    }

    fn node(name: String, parent: Option<u32>, at: Vec3, parts: Vec<Part>) -> Node {
        let (rotation, scale) = ([0.0, 0.0, 0.0, 1.0], [1.0; 3]);
        let (position, file_orders) = (at.to_array(), vec![]);
        Node { name, parent, active: true, layer: 0, position, rotation, scale, parts, file_orders }
    }

    fn body(kinematic: bool, mass: f32) -> Part {
        let (drag, angular_drag, constraints) = (0.0, 0.0, 0);
        let (file_order, gravity, is_smoothed, collides_continuously) = (0, false, false, false);
        Part::Body(Body {
            file_order,
            mass,
            drag,
            angular_drag,
            gravity,
            kinematic,
            is_smoothed,
            collides_continuously,
            constraints,
        })
    }

    fn block() -> Part {
        let shape = Shape::Box { center: [0.0; 3], size: [1.0; 3] };
        let surface = Surface::default();
        Part::Collider(Collider { file_order: 0, shape, trigger: false, enabled: true, surface, hazard: None })
    }

    struct Ice {
        stage: Stage,
        level: Level,
        own: DestructiblePiece,
        pieces: usize,
        gone: BTreeSet<u32>,
        met: usize,
    }

    impl Ice {
        fn begin(dice: &mut Dice) -> Self {
            dice.roll(1_000_000);
            let (is_online, is_host) = (dice.chance(), dice.chance());
            let mut nodes = vec![node("ice".into(), None, force(dice), vec![])];
            nodes.extend(dice.some(2, 5, |dice, piece| {
                let at = force(dice);
                node(format!("piece{piece}"), Some(ICE), at, vec![body(!dice.one_in(4), 1.0), block()])
            }));
            let pieces = nodes.len() - OWN;
            nodes.extend((0..dice.roll(3)).map(|_| node("prop".into(), Some(ICE), force(dice), vec![Part::Prop])));
            let threshold = 0.5 + share(dice, 4.0);
            let kind = dice.roll(6);
            let own = Destructible {
                threshold,
                simple: kind == 0,
                event: kind == 1,
                calls: vec![Call { node: CALLED, action: CallAction::SpawnObject }],
                ice_destruction_audio: dice.chance().then_some(AUDIO),
                ..Destructible::default()
            };
            let own = DestructiblePiece::awake(&own);
            let met = nodes.len();
            nodes.extend(
                MASSES.map(|mass| node("met".into(), None, vec3(0.0, 50.0 + mass, 0.0), vec![body(false, mass)])),
            );
            let mut stage = Stage::new(&PhysicsSettings::default());
            stage.side = match (is_online, is_host) {
                (false, _) => Side::Alone,
                (true, true) => Side::Server,
                (true, false) => Side::Guest,
            };
            let level = Level::load(&mut stage, &Tree { name: "Map".into(), nodes }, Luck::default());
            Self { stage, level, own, pieces, gone: BTreeSet::new(), met }
        }

        fn run(&mut self, told: &mut Answers, act: impl FnOnce(&mut DestructiblePiece, &mut Moment)) {
            let mut asked = vec![];
            let own = &mut self.own;
            self.level.act_at(&mut self.stage, OWN, 0.0, |moment| {
                act(own, moment);
                asked.append(&mut moment.asked);
            });
            self.tell(asked, told);
        }

        fn tell(&mut self, asked: Vec<Call>, told: &mut Answers) {
            for happening in &self.level.happened {
                if let Happening::Break { force, multiplier, .. } = happening {
                    told.say(format_args!("tells {} {:08x}", words(*force), multiplier.to_bits()));
                }
            }
            for call in asked {
                match call.action {
                    CallAction::Destroy => _ = self.gone.insert(call.node),
                    CallAction::PlayDestruction => told.say("cracks"),
                    _ => told.say("calls"),
                }
            }
            for piece in 0..self.pieces {
                let body = self.level.added.bodies[OWN + piece].expect("a piece has a body");
                let kick = std::mem::take(&mut self.stage.scene.bodies[body].kick);
                if kick != Vec3::ZERO {
                    told.say(format_args!("pushes piece{piece} {}", words(kick)));
                }
            }
            for happening in std::mem::take(&mut self.level.happened) {
                if let Happening::Shake(force) = happening {
                    told.say(format_args!("shakes {}", words(force)));
                }
            }
            told.say(format_args!("{} props gone", self.gone.len()));
        }

        fn still(&self) -> String {
            list((0..self.pieces).map(|piece| {
                let body = self.level.added.bodies[OWN + piece].expect("a piece has a body");
                yes(self.stage.scene.bodies[body].is_kinematic)
            }))
        }
    }

    #[test]
    fn a_piece_breaks_as_in_the_game() {
        compare("Map.DestructiblePiece", |dice, told| {
            let mut ice = Ice::begin(dice);
            for _ in 0..4 {
                let force = force(dice);
                let multiplier = dice.of(&[1.0, 1.0, 0.3, 10.0]);
                let way = dice.roll(6);
                let is_met = dice.chance();
                let mass = dice.roll(4) as usize;
                let (is_a_player, has_control) = (dice.one_in(3), dice.chance());
                told.say(format_args!("way {way}"));
                let met = ice.level.added.bodies[ice.met + mass].filter(|_| is_met);
                let people = met.filter(|_| is_a_player).map(|body| (body, 0));
                ice.level.people = Arc::new(people.into_iter().collect::<People>());
                ice.level.plays_here = if has_control { vec![0] } else { vec![] };
                let touch = Touch { by: met, at: Vec3::ZERO, rush: force * 4.0, is_new: true };
                ice.run(told, |own, moment| match way {
                    0 => own.collide(moment, force, multiplier),
                    1 => own.network_force_destruction(moment, force, multiplier),
                    2 => own.network_force_event(moment),
                    3 => DestructiblePiece::network_force_simple_destruction(moment),
                    _ => own.on_collision_enter(moment, &touch),
                });
                ice.level.remove_what_leaves(&mut ice.stage);
                told.ask("stands", Some(format!("{} {}", ice.still(), ice.level.added.colliders_of(OWN))));
            }
        });
    }
}
