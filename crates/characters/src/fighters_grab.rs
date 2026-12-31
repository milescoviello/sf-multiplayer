use sf_maps::{PhysicsSettings, UnityRandom};
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::script::turn_vector;
use sf_physics::unity::{Object, from_euler_degrees, stored_rotation};
use sf_physics::{BodyId, Scene};
use sf_stage::Stage;

use crate::answers::{Answers, compare, list, yes};
use crate::curves::curve;
use crate::dice::Dice;
use crate::puppet::heavy_piece;
use crate::{CharacterInformation, Characters, Collision, GrabHandler, Grabbed, Grabber, Holds, Joint, Thrown};

const FORWARD: Vec3 = vec3(0.0, 0.0, 1.0);
const SECONDS: f32 = 0.02;
const RIGS: usize = 6;
const LIMP: usize = 7;

fn bits(value: f32) -> String {
    format!("{:08x}", value.to_bits())
}

fn words(value: Vec3) -> String {
    [value.x, value.y, value.z].map(bits).join(",")
}

fn spot(dice: &mut Dice) -> Vec3 {
    let y = (dice.roll(33) as f32 - 16.0) / 8.0;
    vec3(0.0, y, (dice.roll(33) as f32 - 16.0) / 4.0)
}

fn across(dice: &mut Dice) -> Quat {
    stored_rotation(from_euler_degrees([dice.roll(360) as f32, 0.0, 0.0]))
}

struct Everyone {
    own: CharacterInformation,
    limp: CharacterInformation,
    drag_handlers: Vec<BodyId>,
}

impl Characters for Everyone {
    fn own(&mut self) -> &mut CharacterInformation {
        &mut self.own
    }

    fn grabbed(&mut self, character: usize) -> Option<Grabbed<'_>> {
        let Self { limp, drag_handlers, .. } = self;
        (character == LIMP).then(|| Grabbed { info: limp, main_rig: drag_handlers[0], drag_handlers })
    }
}

struct Grip {
    stage: Stage,
    own: GrabHandler,
    everyone: Everyone,
    rigs: Vec<BodyId>,
    hands: Vec<BodyId>,
    being_thrown: [usize; RIGS],
}

impl Grip {
    fn begin(dice: &mut Dice) -> (Self, UnityRandom) {
        let random = UnityRandom::new(dice.roll(1_000_000) as i32);
        let mut stage = Stage::new(&PhysicsSettings::default());
        let mut body = || stage.load(&heavy_piece([0.0; 3]), None).bodies[0].expect("a body");
        let bodies: Vec<BodyId> = (0..RIGS + 2).map(|_| body()).collect();
        for body in &bodies {
            let own = &mut stage.scene.bodies[*body];
            (own.mass, own.inverse_mass, own.push, own.kick) = (1.0, 1.0, Vec3::ZERO, Vec3::ZERO);
            (own.drag, own.spin_drag) = (0.0, 0.0);
        }
        let (rigs, hands) = (bodies[..RIGS].to_vec(), bodies[RIGS..].to_vec());
        dice.some(1, 2, |_, _| ());
        let mut own = GrabHandler::default();
        own.animation_length = dice.of(&[0.4, 0.1]);
        own.animation_curve = curve(dice);
        own.grab_clips = dice.roll(4) as i32;
        own.grabbers = hands.iter().map(|hand| Grabber::start(*hand)).collect();
        own.is_grabbing = dice.chance();
        let begun = CharacterInformation {
            since_wall: 1.0,
            since_fallen: 2.0,
            since_thrown: 1.0,
            ..CharacterInformation::default()
        };
        let everyone = Everyone { own: begun.clone(), limp: begun, drag_handlers: rigs[3..5].to_vec() };
        (Self { stage, own, everyone, rigs, hands, being_thrown: [0; RIGS] }, random)
    }

    fn stand(&mut self, body: BodyId, position: Vec3, rotation: Quat) {
        let own = Object::alone(&Transform { position, rotation });
        self.stage.scene.place(body, &own.pose());
        self.stage.scene.stored_places.insert(body, own.own());
    }

    fn touch(&mut self, dice: &mut Dice, random: &mut UnityRandom, told: &mut Answers) {
        let hand = dice.roll(2) as usize;
        let at = spot(dice);
        let rotation = across(dice);
        self.stand(self.hands[hand], at, rotation);
        let struck = 1 + dice.roll(7) as usize;
        let layer = dice.of(&[0, 0, 0, 0, 26, 27]);
        let holds = match struck {
            1 => Holds::SomethingWithAController,
            2..=4 => Holds::Character(LIMP),
            _ => Holds::Something,
        };
        let collision =
            Collision { rigidbody: self.rigs.get(struck).map(|rig| (*rig, holds)), layer, point: spot(dice) };
        let before = self.own.grabbers[hand].joint;
        let clips = Grabber::on_collision_enter(&mut self.own, hand, &self.stage.scene, &collision, random);
        for clip in clips {
            told.say(format_args!("plays clip{clip} {}", bits(0.4)));
        }
        if let Some(Joint { anchor, .. }) = self.own.grabbers[hand].joint.filter(|_| before.is_none()) {
            for motion in ["xMotion", "yMotion", "zMotion", "angularXMotion", "angularYMotion", "angularZMotion"] {
                told.say(format_args!("{motion} 0"));
            }
            told.say("projectionMode 1");
            told.say(format_args!("anchor {}", words(anchor)));
        }
    }

    fn hear(&mut self, thrown: impl IntoIterator<Item = Thrown>, told: &mut Answers) {
        for Thrown { shake, is_being_thrown } in thrown {
            told.say(format_args!("shakes {}", words(shake)));
            let index = self.rigs.iter().position(|rig| Some(*rig) == is_being_thrown);
            if let Some(index) = index {
                self.being_thrown[index] += 1;
            }
        }
    }

    fn index(&self, rig: Option<BodyId>) -> i32 {
        self.rigs.iter().position(|own| Some(*own) == rig).map_or(-1, |index| index as i32)
    }

    fn tell(&self, velocity: Vec3, told: &mut Answers) {
        let GrabHandler { is_grabbing, is_holding_something, is_holding_something_anchored, .. } = self.own;
        let flags = [is_grabbing, is_holding_something, is_holding_something_anchored, self.own.is_carrying_something];
        let numbers = [self.own.grab_strength, self.own.counter()].map(bits).join(" ");
        let info = self.own.info().map_or("nobody", |_| "limp");
        let (held, waiting) = (self.index(self.own.held_rig), self.own.how_many_are_thrown());
        let is_on = yes(!self.own.are_colliders_disabled);
        told.say(format_args!("{} {numbers} {info} {held} {is_on} {waiting}", flags.map(yes).join(" ")));
        let joints = self.own.grabbers.iter().map(|own| {
            own.joint.map_or_else(|| "free".into(), |joint| format!("holds {}", self.index(joint.connected_body)))
        });
        let Everyone { own, limp, .. } = &self.everyone;
        let since = [limp.since_fallen, limp.since_thrown].map(bits).join(" ");
        let (joints, is_grabbed) = (list(joints), yes(limp.is_being_grabbed));
        told.say(format_args!("{joints} {} {is_grabbed} {since} {}", bits(own.since_wall), words(velocity)));
        let bodies: Vec<_> = self.rigs.iter().map(|rig| &self.stage.scene.bodies[*rig]).collect();
        let thrust = |own: &&sf_physics::Body| [own.push, own.kick].map(|push| words(push + Vec3::ZERO)).join(" ");
        told.say(bodies.iter().map(thrust).collect::<Vec<_>>().join(" "));
        let drags = list(bodies[2..5].iter().map(|own| bits(own.drag)));
        told.say(format_args!("{drags} {}", list(self.being_thrown)));
    }
}

fn hold(dice: &mut Dice, told: &mut Answers) {
    let (mut grip, mut random) = Grip::begin(dice);
    for _ in 0..50 {
        grip.own.begin_a_frame(SECONDS);
        let aim = turn_vector(across(dice), FORWARD);
        let speed = spot(dice);
        for rig in grip.rigs.clone() {
            let at = spot(dice);
            grip.stand(rig, at, Quat::IDENTITY);
            grip.stage.scene.bodies[rig].velocity = speed;
        }
        let what = dice.roll(12);
        told.say(what);
        let is_carrying = act(&mut grip, what, (dice, &mut random), aim, told);
        let scene: &mut Scene = &mut grip.stage.scene;
        let held = grip.own.held_rig.filter(|_| is_carrying);
        grip.own.fixed_update(&mut grip.everyone, (scene, grip.rigs[0]), SECONDS);
        let velocity = held.map_or(speed, |held| scene.bodies[held].velocity);
        let is_grabbing = grip.own.is_grabbing;
        grip.own.grabbers.iter_mut().for_each(|hand| hand.update(is_grabbing));
        let thrown = grip.own.throw_on(&mut grip.everyone, scene, aim, SECONDS);
        grip.hear(thrown, told);
        grip.tell(velocity, told);
    }
}

fn act(
    grip: &mut Grip,
    what: u32,
    (dice, random): (&mut Dice, &mut UnityRandom),
    aim: Vec3,
    told: &mut Answers,
) -> bool {
    match what {
        0 => grip.own.start_new_grab(),
        1 => grip.own.stop_grabbing(&mut grip.everyone),
        2..=4 => grip.touch(dice, random, told),
        5 => grip.own.grabbers[dice.roll(2) as usize].let_it_go(),
        6 | 7 => grip.own.held_rig = Some(grip.rigs[1 + dice.roll(5) as usize]),
        8 => grip.own.is_carrying_something = grip.own.held_rig.is_some(),
        9 => {
            let thrown = grip.own.throw(&mut grip.everyone, &mut grip.stage.scene, aim, SECONDS);
            grip.hear(thrown, told);
        }
        10 => grip.own.grab_strength = dice.of(&[-0.1, 0.2, 1.0, 1.0]),
        _ => grip.everyone.limp.is_being_grabbed = true,
    }
    grip.own.is_carrying_something
}

#[test]
fn a_fighter_grabs_carries_and_throws_as_in_the_game() {
    compare("GrabHandler", hold);
}
