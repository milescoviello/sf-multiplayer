use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use sf_physics::cook::Convex;
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::unity::{
    Anchors, Local, Object, Outline, allowed_swing, form, joint_frames, place_in_body, place_in_world, radians,
    stored_rotation,
};
use sf_physics::{
    Balance, BlastCenter, Body, BodyId, Combine, Drive, Form, Freedom, Give, Joint, JointId, Locks, Push, Scene,
    Settings, Shape, Sleep, Solid, Surface, UNITY_TOP_SPIN, Zone,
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

pub struct Builder {
    pub scene: Scene,
    pub names: HashMap<String, BodyId>,
    locals: HashMap<String, Local>,
    parents: HashMap<String, String>,
    surfaces: HashMap<String, Surface>,
    masses: HashMap<String, f32>,
    pub forces: Vec<Force>,
    pub zones: HashMap<String, Zone>,
    joints: HashMap<String, JointId>,
    later: Vec<(usize, String)>,
}

const TIMES_WEIGHED_WHEN_MADE: usize = 8;

pub type Force = (BodyId, [Vec3; 2]);

pub fn build(scene_file: &Path, facts: &Facts) -> Builder {
    let settings = &facts["settings"];
    let gravity = vec3(settings[1], settings[2], settings[3]);
    let scene = Scene::new(Settings { step_seconds: settings[0], gravity, ..Settings::default() });
    let mut builder = Builder {
        scene,
        names: HashMap::new(),
        locals: HashMap::new(),
        parents: HashMap::new(),
        surfaces: HashMap::new(),
        masses: HashMap::new(),
        forces: vec![],
        zones: HashMap::new(),
        joints: HashMap::new(),
        later: vec![],
    };
    for text in std::fs::read_to_string(scene_file).expect("a scene").lines() {
        builder.read(&Line::new(text));
    }
    builder
}

impl Builder {
    pub fn after(&mut self, step: usize) {
        let lines: Vec<String> =
            self.later.iter().filter(|(at, _)| *at == step).map(|(_, line)| line.clone()).collect();
        for (name, body) in &self.names {
            let Transform { position, rotation } = self.scene.bodies[*body].pose();
            if let Some(local) = self.locals.get_mut(name).filter(|_| !self.parents.contains_key(name)) {
                (local.position, local.rotation) = (position, stored_rotation(rotation));
            }
        }
        for line in lines {
            self.read(&Line::new(&line));
        }
    }

    fn read(&mut self, line: &Line) {
        match line.word(0) {
            "at" => self.later.push((line.number(1) as usize, line.0[2..].join(" "))),
            "remove" => {
                let body = self.names.remove(line.word(1)).expect("a body first");
                self.scene.remove(body);
            }
            "kinematic" => self.hold(line.word(1), line.word(2) == "on"),
            "continuous" => self.scene.collide_continuously(self.names[line.word(1)]),
            "part" => self.scene.remove_joint(self.joints[line.word(1)]),
            "shove" | "twist" => {
                let body = &mut self.scene.bodies[self.names[line.word(1)]];
                let how = how(line.word(2));
                if line.word(0) == "shove" { body.shove(line.vector(3), how) } else { body.twist(line.vector(3), how) }
            }
            "blast" => {
                let center = BlastCenter { at: line.vector(4), radius: line.number(7), from_below: line.number(8) };
                self.scene.push_away(self.names[line.word(1)], &center, line.number(3), how(line.word(2)));
            }
            "zone" => self.zone(line),
            "material" => self.material(line),
            "body" => self.body(line),
            "parent" => {
                let place = Local { position: line.vector(2), rotation: line.rotation(5), scale: line.vector(9) };
                self.object(line.word(1), place);
            }
            "inside" => {
                self.parents.insert(line.word(1).to_owned(), line.word(2).to_owned());
                self.reset_pose(line.word(1));
                if let Some(body) = self.names.get(line.word(1)) {
                    self.scene.parents.insert(*body, self.found(line.word(2)));
                }
            }
            "box" => {
                let whole = Outline::Box { size: vec3(1.0, 1.0, 1.0) };
                self.collider(line, whole, &[Outline::Box { size: line.vector(6) }]);
            }
            "sphere" => {
                self.collider(line, Outline::Sphere { radius: 0.5 }, &[Outline::Sphere { radius: line.number(6) }]);
            }
            "capsule" => {
                let (radius, height) = (line.number(6), line.number(7));
                let direction = line.word(8).parse().expect("an axis");
                let stages = [(radius, 1.0, 1), (radius, height, 1), (radius, height, direction)]
                    .map(|(radius, height, direction)| Outline::Capsule { radius, height, direction });
                self.collider(line, Outline::Capsule { radius: 0.5, height: 1.0, direction: 1 }, &stages);
            }
            "hull" => self.hull(line),
            "joint" => self.joint(line),
            "drive" => self.drive(line),
            "project" => {
                let joint = self.scene.joints.last_mut().expect("a joint first");
                joint.projection_distance = Some(line.number(1));
            }
            "velocity" => {
                let body = &mut self.scene.bodies[self.names[line.word(1)]];
                body.velocity = body.locks.moving(line.vector(2));
                body.spin = body.locks.turning(line.vector(5));
            }
            "steps" | "gravity" | "quiet" | "ray" | "thick-ray" | "" => {}
            "force" => self.forces.push((self.names[line.word(1)], [line.vector(2), line.vector(5)])),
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
        let place = Local { position: line.vector(3), rotation: line.rotation(6), scale: vec3(1.0, 1.0, 1.0) };
        self.object(&name, place);
        if line.word(2) == "static" {
            return;
        }
        let mut body = Body {
            center_to_world: Transform::IDENTITY,
            center_in_body: Transform::IDENTITY,
            center_before: None,
            velocity: Vec3::ZERO,
            spin: Vec3::ZERO,
            mass: line.number(10),
            inverse_mass: 1.0 / line.number(10),
            inverse_inertia: vec3(1.0, 1.0, 1.0),
            drag: line.number(11),
            spin_drag: line.number(12),
            top_spin: UNITY_TOP_SPIN,
            locks: Locks::from_flags(line.number(13) as u8),
            gravity: true,
            is_kinematic: line.word(2) == "kinematic",
            layer: 0,
            push: Vec3::ZERO,
            spin_push: Vec3::ZERO,
            kick: Vec3::ZERO,
            spin_kick: Vec3::ZERO,
            sleep: Sleep::default(),
        };
        body.set_pose(&self.found(&name).pose());
        self.masses.insert(name.clone(), line.number(10));
        let id = self.scene.add(body);
        self.scene.stored_places.insert(id, self.locals[&name]);
        self.names.insert(name, id);
    }

    fn object(&mut self, name: &str, place: Local) {
        self.locals.insert(name.to_owned(), Local { rotation: stored_rotation(place.rotation), ..place });
    }

    fn found(&self, name: &str) -> Object {
        let above = std::iter::successors(self.parents.get(name), |parent| self.parents.get(*parent));
        Object::new(self.locals[name], above.map(|parent| self.locals[parent]))
    }

    fn reset_pose(&mut self, name: &str) {
        if let Some(body) = self.names.get(name) {
            let pose = self.found(name).pose();
            self.scene.bodies[*body].set_pose(&pose);
            self.scene.body_was_placed(*body);
        }
    }

    fn collider(&mut self, line: &Line, fresh: Outline, changes: &[Outline]) {
        let (name, center, surface) = (line.word(1), line.vector(3), self.surfaces[line.word(2)]);
        let (object, body, mut index) = (self.found(name), self.names.get(name).copied(), None);
        let set = std::iter::once(&fresh).chain(changes).map(|outline| (center, *outline));
        for (center, outline) in [(Vec3::ZERO, fresh); TIMES_WEIGHED_WHEN_MADE].into_iter().chain(set) {
            let place = if body.is_some() {
                place_in_body(&object, &object, center, outline)
            } else {
                place_in_world(&object, center, outline)
            };
            let shape = Shape {
                body,
                layer: 0,
                place,
                form: form(&object, outline),
                surface,
                is_trigger: false,
                hears_lasting_touches: true,
            };
            match index {
                Some(index) => self.scene.reshape(index, shape),
                None => index = Some(self.scene.add_shape(shape)),
            }
            if let Some((body, mass)) = body.zip(self.masses.get(name).copied()) {
                self.weigh(&object, body, mass);
            }
        }
    }

    fn hull(&mut self, line: &Line) {
        let points: Vec<Vec3> = (0..(line.0.len() - 3) / 3).map(|corner| line.vector(3 + corner * 3)).collect();
        let (name, surface) = (line.word(1), self.surfaces[line.word(2)]);
        let (object, body) = (self.found(name), self.names.get(name).copied());
        let solid = Solid::new(Convex::of(&points).expect("a hull"), object.scale());
        let outline = Outline::Box { size: Vec3::ZERO };
        let place = if body.is_some() {
            place_in_body(&object, &object, Vec3::ZERO, outline)
        } else {
            place_in_world(&object, Vec3::ZERO, outline)
        };
        self.scene.add_shape(Shape {
            body,
            layer: 0,
            place,
            form: Form::Hull(Arc::new(solid)),
            surface,
            is_trigger: false,
            hears_lasting_touches: true,
        });
        if let Some((body, mass)) = body.zip(self.masses.get(name).copied()) {
            self.weigh(&object, body, mass);
        }
    }

    /// Unity does this after every change of a collider, and each time the body's place is rounded.
    fn hold(&mut self, name: &str, on: bool) {
        let (body, object) = (self.names[name], self.found(name));
        self.scene.set_kinematic(body, on);
        self.weigh(&object, body, self.masses[name]);
    }

    fn weigh(&mut self, object: &Object, body: BodyId, mass: f32) {
        let own = self.scene.shapes.iter().filter(|shape| shape.body == Some(body));
        let balance = Balance::of(mass, own.map(|shape| (&shape.form, shape.place)));
        self.scene.weigh(body, &balance, &object.pose());
    }

    fn joint(&mut self, line: &Line) {
        let name = line.word(1);
        let (body, other) = (self.names[name], self.names.get(line.word(2)).copied());
        let there = other.map(|_| self.found(line.word(2)));
        for name in [name, line.word(2)].into_iter().filter(|name| self.names.contains_key(*name)) {
            self.scene.place(self.names[name], &self.found(name).pose());
        }
        let anchors = Anchors { own: line.vector(3), connected: None, axis: line.vector(6), secondary: line.vector(9) };
        let [own, there] = joint_frames(&self.found(name), there.as_ref(), &anchors);
        let angle = |at: usize| radians(line.number(at));
        let made = Joint {
            bodies: [Some(body), other],
            bodies_collide: false,
            frames_in_body: [own, there],
            linear: [12, 13, 14].map(|at| line.freedom(at)),
            twist: line.freedom(15),
            swing: [allowed_swing(line.freedom(16), line.number(21)), allowed_swing(line.freedom(17), line.number(22))],
            linear_limit: line.number(18),
            twist_limits: [angle(19), angle(20)],
            swing_limits: [angle(21), angle(22)],
            linear_give: Give::default(),
            twist_give: Give::default(),
            swing_give: Give::default(),
            twist_drive: Drive::default(),
            swing_drive: Drive::default(),
            target: Quat::IDENTITY,
            projection_distance: None,
            break_force: None,
        };
        self.joints.insert(name.to_owned(), self.scene.add_joint(made));
    }

    fn drive(&mut self, line: &Line) {
        let drive = Drive { spring: line.number(5), damper: line.number(6), most_force: line.number(7) };
        let joint = self.scene.joints.last_mut().expect("a joint first");
        (joint.twist_drive, joint.swing_drive) = (drive, drive);
        joint.target = stored_rotation(line.rotation(1));
    }
}

impl Builder {
    fn zone(&mut self, line: &Line) {
        let name = line.word(1);
        let (own, outline) = (self.found(name), Outline::Box { size: line.vector(5) });
        let Form::Box { half } = form(&own, outline) else { unreachable!("a box") };
        let body = self.names.get(name).copied();
        let place = match body {
            Some(_) => place_in_body(&own, &own, line.vector(2), outline),
            None => place_in_world(&own, line.vector(2), outline),
        };
        self.zones.insert(name.into(), Zone { body, place, half, layer: 0 });
    }
}

fn how(word: &str) -> Push {
    match word {
        "Force" => Push::Force,
        "Acceleration" => Push::Acceleration,
        "Impulse" => Push::Impulse,
        _ => Push::Velocity,
    }
}
