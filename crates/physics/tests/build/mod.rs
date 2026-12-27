use std::collections::HashMap;
use std::path::Path;

use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::unity::{
    allowed_swing, capsule_along, joint_frames, measured_scale, place_in_body, pose_rotation, radians, stored_rotation,
};
use sf_physics::{
    Body, BodyId, Capsule, Combine, Drive, Form, Freedom, Joint, Locks, Scene, Settings, Shape, Sleep, Surface,
};

pub type Facts = HashMap<String, Vec<f32>>;

pub struct Line<'a>(Vec<&'a str>);

impl<'a> Line<'a> {
    pub fn new(line: &'a str) -> Self {
        Self(line.split_whitespace().collect())
    }

    pub fn word(&self, index: usize) -> &'a str {
        self.0.get(index).copied().unwrap_or_default()
    }

    pub fn number(&self, index: usize) -> f32 {
        self.0[index].parse().expect("a number")
    }

    pub fn vector(&self, at: usize) -> Vec3 {
        vec3(self.number(at), self.number(at + 1), self.number(at + 2))
    }

    pub fn rotation(&self, at: usize) -> Quat {
        Quat { x: self.number(at), y: self.number(at + 1), z: self.number(at + 2), w: self.number(at + 3) }
    }

    fn combine(&self, at: usize) -> Combine {
        match self.word(at) {
            "average" => Combine::Average,
            "minimum" => Combine::Minimum,
            "multiply" => Combine::Multiply,
            "maximum" => Combine::Maximum,
            other => panic!("unknown rule {other}"),
        }
    }

    fn freedom(&self, at: usize) -> Freedom {
        match self.word(at) {
            "locked" => Freedom::Locked,
            "limited" => Freedom::Limited,
            "free" => Freedom::Free,
            other => panic!("unknown freedom {other}"),
        }
    }
}

struct Builder<'a> {
    facts: &'a Facts,
    scene: Scene,
    names: HashMap<String, BodyId>,
    starts: HashMap<String, Transform>,
    surfaces: HashMap<String, Surface>,
}

pub fn build(scene_file: &Path, facts: &Facts) -> (Scene, HashMap<String, BodyId>) {
    let settings = &facts["settings"];
    let gravity = vec3(settings[1], settings[2], settings[3]);
    let scene = Scene::new(Settings { step_seconds: settings[0], gravity, ..Settings::default() });
    let mut builder = Builder { facts, scene, names: HashMap::new(), starts: HashMap::new(), surfaces: HashMap::new() };
    for text in std::fs::read_to_string(scene_file).expect("a scene").lines() {
        builder.read(&Line::new(text));
    }
    (builder.scene, builder.names)
}

impl Builder<'_> {
    fn read(&mut self, line: &Line) {
        match line.word(0) {
            "material" => self.material(line),
            "body" => self.body(line),
            "box" => {
                let scale = measured_scale(self.starts[line.word(1)].rotation);
                self.shape(line, Form::Box { half: line.vector(6).multiply(scale) * 0.5 });
            }
            "sphere" => self.shape(line, Form::Sphere { radius: line.number(6) }),
            "capsule" => {
                let [x, y, z] = parts(measured_scale(self.starts[line.word(1)].rotation));
                let (along, around) = match line.word(8) {
                    "0" => (x, y.abs().max(z.abs())),
                    "1" => (y, x.abs().max(z.abs())),
                    _ => (z, x.abs().max(y.abs())),
                };
                let radius = line.number(6) * around;
                let half_height = (line.number(7) * along - radius * 2.0) * 0.5;
                self.shape(line, Form::Capsule(Capsule { radius, half_height }));
            }
            "joint" => self.joint(line),
            "drive" => self.drive(line),
            "velocity" => {
                let body = &mut self.scene.bodies[self.names[line.word(1)]];
                (body.velocity, body.spin) = (line.vector(2), line.vector(5));
            }
            "steps" | "gravity" | "" => {}
            other => panic!("unknown line {other}"),
        }
    }

    fn material(&mut self, line: &Line) {
        let surface = Surface {
            dynamic_friction: line.number(2),
            static_friction: line.number(3),
            bounce: line.number(4),
            friction_combine: line.combine(5),
            bounce_combine: line.combine(6),
        };
        self.surfaces.insert(line.word(1).to_owned(), surface);
    }

    fn body(&mut self, line: &Line) {
        let name = line.word(1).to_owned();
        let start = Transform { position: line.vector(3), rotation: stored_rotation(line.rotation(6)) };
        self.starts.insert(name.clone(), start);
        if line.word(2) == "static" {
            return;
        }
        let facts = &self.facts[&name];
        let mut body = Body {
            center_to_world: Transform::IDENTITY,
            center_in_body: Transform {
                position: vec3(facts[1], facts[2], facts[3]),
                rotation: Quat { x: facts[7], y: facts[8], z: facts[9], w: facts[10] },
            },
            velocity: Vec3::ZERO,
            spin: Vec3::ZERO,
            inverse_mass: 1.0 / line.number(10),
            inverse_inertia: vec3(facts[4], facts[5], facts[6]).map(|inertia| 1.0 / inertia),
            drag: line.number(11),
            spin_drag: line.number(12),
            top_spin: facts[11],
            locks: Locks::default(),
            gravity: true,
            sleep: Sleep::default(),
        };
        body.set_pose(&Transform { rotation: pose_rotation(start.rotation), ..start });
        self.names.insert(name, self.scene.add(body));
    }

    fn shape(&mut self, line: &Line, form: Form) {
        let (start, center) = (&self.starts[line.word(1)], line.vector(3));
        let body = self.names.get(line.word(1)).copied();
        let turned = match form {
            Form::Capsule(_) => capsule_along(line.word(8).parse().expect("an axis"), start.rotation),
            _ => start.rotation,
        };
        let place = if body.is_some() {
            place_in_body(start, start, center, turned)
        } else {
            let object = Transform { rotation: start.rotation.normalized(), ..*start };
            object.child(&Transform { position: center, rotation: Quat::IDENTITY })
        };
        self.scene.shapes.push(Shape { body, place, form, surface: self.surfaces[line.word(2)] });
    }

    fn joint(&mut self, line: &Line) {
        let name = line.word(1);
        let (body, other) = (self.names[name], self.names.get(line.word(2)).copied());
        let there = self.starts.get(line.word(2));
        let [own, there] = joint_frames(&self.starts[name], there, line.vector(3), line.vector(6), line.vector(9));
        let in_center = |body: Option<BodyId>, frame: Transform| {
            body.map_or(frame, |body| self.scene.bodies[body].center_in_body.inverse().child(&frame))
        };
        let angle = |at: usize| radians(line.number(at));
        let made = Joint {
            bodies: [Some(body), other],
            frames_in_center: [in_center(Some(body), own), in_center(other, there)],
            linear: [12, 13, 14].map(|at| line.freedom(at)),
            twist: line.freedom(15),
            swing: [allowed_swing(line.freedom(16), line.number(21)), allowed_swing(line.freedom(17), line.number(22))],
            linear_limit: line.number(18),
            twist_limits: [angle(19), angle(20)],
            swing_limits: [angle(21), angle(22)],
            twist_drive: Drive::default(),
            swing_drive: Drive::default(),
            target: Quat::IDENTITY,
        };
        self.scene.joints.push(made);
    }

    fn drive(&mut self, line: &Line) {
        let drive = Drive { spring: line.number(5), damper: line.number(6), most_force: line.number(7) };
        let joint = self.scene.joints.last_mut().expect("a joint first");
        (joint.twist_drive, joint.swing_drive) = (drive, drive);
        joint.target = stored_rotation(line.rotation(1));
    }
}

fn parts(v: Vec3) -> [f32; 3] {
    [v.x, v.y, v.z]
}
