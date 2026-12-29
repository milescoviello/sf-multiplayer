use std::collections::HashMap;
use std::sync::Arc;

use glam::{Affine3A, Mat4, Quat, Vec2, Vec3};
use sf_maps::draw::{Art, Element, Filling, Font, Frame, Label, Motion, Picture, Screen, Sprite, Switch};
use sf_maps::{Animated, StateCurve, evaluate};

use crate::letters::{Corner, end_of, lay, tail};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    Image,
    Letters { spread: f32, weight: f32 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub image: Option<usize>,
    pub ink: Ink,
    pub color: [f32; 4],
    pub quads: Vec<[(Vec3, Vec2); 4]>,
    pub world_space: bool,
    pub element: usize,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Cutout {
    image: Option<usize>,
    size: Vec2,
    uv: [Vec2; 2],
    border: [Vec2; 2],
    units_per_pixel: f32,
    border_uv: [Vec2; 2],
}

#[derive(Clone, Debug, Default)]
struct State {
    is_active: bool,
    was_seen: bool,
    since_played: Option<f32>,
    played_to: Option<f32>,
    is_on: bool,
    wants_on: bool,
    since_switched: Option<f32>,
    switched_to: Option<f32>,
    never_switched: bool,
    held_at: Option<Vec3>,
}

#[derive(Clone)]
pub struct Board {
    screen: Screen,
    states: Vec<State>,
    fonts: Arc<[Font]>,
    typed: Option<usize>,
    caret: Option<(usize, [f32; 4])>,
    cutouts: HashMap<usize, Cutout>,
}

struct Laid {
    world: Affine3A,
    rect: [Vec2; 2],
}

impl Cutout {
    fn of(sprite: &Sprite, art: &Art) -> Self {
        const PIXELS_PER_UNIT: f32 = 100.0;
        let [x, y, width, height] = sprite.pixels;
        let [left, bottom, right, top] = sprite.border;
        let whole = sprite.image.map_or(Vec2::ONE, |image| {
            let image = &art.images()[image];
            Vec2::new(image.width as f32, image.height as f32)
        });
        let (from, size) = (Vec2::new(x, y), Vec2::new(width, height));
        let border = [Vec2::new(left, bottom), Vec2::new(right, top)];
        Self {
            image: sprite.image,
            size,
            uv: [from / whole, (from + size) / whole],
            border,
            units_per_pixel: PIXELS_PER_UNIT / sprite.pixels_per_unit,
            border_uv: border.map(|border| border / whole),
        }
    }
}

fn along_the_axes(axes: [bool; 3], change: impl Fn(usize) -> f32, now: &mut [f32]) {
    for (axis, now) in now.iter_mut().enumerate().filter(|(axis, _)| axes[*axis]) {
        *now = change(axis);
    }
}

fn at(curve: &StateCurve, since: f32) -> f32 {
    evaluate(&curve.curve, since / curve.duration) * curve.multiplier
}

impl State {
    fn of(element: &Element) -> Self {
        let is_on = element.switch.as_ref().is_none_or(|switch| switch.is_on);
        let off = element.switch.as_ref().filter(|switch| !switch.is_on);
        let switched_to = off.map(|Switch { animates, stretches_the_frame, on, off, .. }| {
            let end = evaluate(&off.curve, 1.0);
            match animates {
                Animated::Position => end * off.multiplier,
                Animated::Scale if *stretches_the_frame => end * on.multiplier,
                Animated::Scale => end,
            }
        });
        Self {
            is_active: element.is_active,
            is_on,
            wants_on: is_on,
            switched_to,
            never_switched: true,
            ..Self::default()
        }
    }

    fn play(&mut self, motion: &Motion, seconds: f32) {
        const SMALLEST: f32 = 0.001;
        let Some(since) = &mut self.since_played else { return };
        *since += seconds;
        if *since < 0.0 {
            return;
        }
        let value = evaluate(&motion.curve, *since / motion.seconds) * motion.multiplier;
        let is_nothing = value == 0.0 && motion.animates == Animated::Scale;
        self.played_to = Some(if is_nothing { SMALLEST } else { value });
        if *since >= motion.seconds {
            self.since_played = motion.loops.then_some(0.0);
            if motion.hides_at_the_end {
                (self.is_active, self.played_to) = (false, None);
            }
        }
    }

    fn turn(&mut self, switch: &Switch, seconds: f32) {
        const LONGEST_STEP: f32 = 0.02;
        if self.since_switched.is_none() && self.wants_on != self.is_on {
            (self.is_on, self.since_switched, self.never_switched) = (self.wants_on, Some(0.0), false);
        }
        let Some(since) = &mut self.since_switched else { return };
        *since += seconds.min(LONGEST_STEP);
        let curve = if self.is_on { &switch.on } else { &switch.off };
        self.switched_to = Some(at(curve, *since));
        if *since >= curve.duration {
            self.since_switched = None;
        }
    }
}

fn moved(element: &Element, state: &State) -> (Option<Frame>, [f32; 3], [f32; 3]) {
    let (mut frame, mut position, mut scale) = (element.frame, element.position, element.scale);
    if let Some((motion, value)) = element.motion.as_ref().zip(state.played_to) {
        match motion.animates {
            Animated::Scale => along_the_axes(motion.axes, |axis| value * element.scale[axis], &mut scale),
            Animated::Position => {
                along_the_axes(motion.axes, |axis| value + element.position[axis], &mut position);
                if let Some((frame, own)) = frame.as_mut().zip(element.frame) {
                    along_the_axes(motion.axes, |axis| value + own.position[axis], &mut frame.position);
                }
            }
        }
    }
    if let Some((switch, value)) = element.switch.as_ref().zip(state.switched_to) {
        match (switch.animates, &mut frame) {
            (Animated::Position, Some(frame)) => {
                let from = if state.never_switched { [0.0; 2] } else { frame.position };
                along_the_axes(switch.axes, |axis| value + from[axis], &mut frame.position);
            }
            (Animated::Position, None) => {
                along_the_axes(switch.axes, |axis| value + element.position[axis], &mut position);
            }
            (Animated::Scale, Some(frame)) if switch.stretches_the_frame => {
                let size = frame.size;
                along_the_axes(switch.axes, |axis| value * size[axis], &mut frame.size);
            }
            (Animated::Scale, _) => along_the_axes(switch.axes, |axis| value * element.scale[axis], &mut scale),
        }
    }
    (frame, position, scale)
}

fn quad([low, high]: [Vec2; 2], [uv_low, uv_high]: [Vec2; 2]) -> [Corner; 4] {
    let corner = |x: f32, y: f32, u: f32, v: f32| Corner { at: Vec2::new(x, y), uv: Vec2::new(u, v) };
    [
        corner(low.x, high.y, uv_low.x, uv_high.y),
        corner(high.x, high.y, uv_high.x, uv_high.y),
        corner(high.x, low.y, uv_high.x, uv_low.y),
        corner(low.x, low.y, uv_low.x, uv_low.y),
    ]
}

fn in_triangle(point: Vec2, [a, b, c]: [Vec2; 3]) -> bool {
    let side = |a: Vec2, b: Vec2, c: Vec2| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let sides = [side(a, b, point), side(b, c, point), side(c, a, point)];
    !sides.iter().any(|value| *value < 0.0) || !sides.iter().any(|value| *value > 0.0)
}

fn sliced(cutout: &Cutout, [low, high]: [Vec2; 2], has_middle: bool) -> Vec<[Corner; 4]> {
    let room = high - low;
    let border = cutout.border.map(|border| border * cutout.units_per_pixel);
    let squeezed = (room / (border[0] + border[1]).max(Vec2::splat(f32::MIN_POSITIVE))).min(Vec2::ONE);
    let across = [low, low + border[0] * squeezed, high - border[1] * squeezed, high];
    let uv = [cutout.uv[0], cutout.uv[0] + cutout.border_uv[0], cutout.uv[1] - cutout.border_uv[1], cutout.uv[1]];
    let mut quads = Vec::new();
    for (column, row) in (0..3).flat_map(|column| (0..3).map(move |row| (column, row))) {
        let part = |of: &[Vec2; 4]| [Vec2::new(of[column].x, of[row].y), Vec2::new(of[column + 1].x, of[row + 1].y)];
        let [from, to] = part(&across);
        if to.cmpgt(from).all() && (has_middle || (column, row) != (1, 1)) {
            quads.push(quad([from, to], part(&uv)));
        }
    }
    quads
}

fn fitted(cutout: &Cutout, [low, high]: [Vec2; 2], pivot: Vec2) -> [Vec2; 2] {
    let room = high - low;
    let size = cutout.size * (room / cutout.size).min_element();
    let from = low + (room - size) * pivot;
    [from, from + size]
}

impl Board {
    pub fn new(art: &Art, screen: Screen) -> Self {
        let sprites = screen.elements.iter().filter_map(|element| element.picture?.sprite);
        let cutouts = sprites.map(|sprite| (sprite, Cutout::of(&art.sprites()[sprite], art))).collect();
        Self::with(screen, art.fonts(), cutouts)
    }

    pub(crate) fn with(screen: Screen, fonts: &[Font], cutouts: HashMap<usize, Cutout>) -> Self {
        let states = screen.elements.iter().map(State::of).collect();
        Self { states, screen, fonts: fonts.into(), cutouts, typed: None, caret: None }
    }

    pub fn fill_the_view(&mut self, aspect: f32) {
        const HEIGHT_IN_PIXELS: f32 = 1080.0;
        const HEIGHT: f32 = 20.0;
        let Some(canvas) = self.screen.elements.first_mut() else { return };
        let frame = canvas.frame.unwrap_or_default();
        canvas.frame = Some(Frame { size: [HEIGHT_IN_PIXELS * aspect, HEIGHT_IN_PIXELS], ..frame });
        canvas.position = [0.0; 3];
        canvas.scale = [HEIGHT / HEIGHT_IN_PIXELS; 3];
    }

    pub fn hold_at(&mut self, element: usize, at: Vec3) {
        self.states[element].held_at = Some(at);
    }

    pub fn play(&mut self, element: usize) {
        self.states[element].since_played = Some(0.0);
    }

    pub fn write_text(&mut self, element: usize, text: &str) {
        if let Some(label) = &mut self.screen.elements[element].label {
            label.text = text.into();
        }
    }

    pub fn type_text(&mut self, element: usize, text: &str, caret: Option<[f32; 4]>) {
        self.write_text(element, text);
        self.typed = Some(element);
        self.caret = caret.map(|color| (element, color));
    }

    pub fn find(&self, name: &str) -> Option<usize> {
        self.screen.elements.iter().position(|element| element.name == name)
    }

    pub fn show(&mut self, element: usize, is_active: bool) {
        self.states[element].is_active = is_active;
    }

    pub fn switch(&mut self, element: usize, is_on: bool) {
        self.states[element].wants_on = is_on;
    }

    pub fn write(&mut self, element: usize, text: &str, color: [f32; 4]) {
        if let Some(label) = &mut self.screen.elements[element].label {
            (label.text, label.color) = (text.into(), color);
        }
    }

    fn are_seen(&self) -> Vec<bool> {
        let mut seen: Vec<bool> = Vec::with_capacity(self.states.len());
        for (element, state) in self.screen.elements.iter().zip(&self.states) {
            seen.push(state.is_active && element.parent.is_none_or(|parent| seen[parent]));
        }
        seen
    }

    pub fn step(&mut self, real_seconds: f32, seconds: f32) {
        let seen = self.are_seen();
        for ((element, state), is_seen) in self.screen.elements.iter().zip(&mut self.states).zip(seen) {
            let appears = is_seen && !state.was_seen;
            state.was_seen = is_seen;
            if !is_seen {
                (state.since_played, state.played_to) = (None, None);
                continue;
            }
            if let Some(motion) = &element.motion {
                if appears && motion.plays_at_once {
                    state.since_played = Some(-motion.delay);
                }
                state.play(motion, if motion.in_real_time { real_seconds } else { seconds });
            }
            if let Some(switch) = &element.switch {
                state.turn(switch, if switch.in_real_time { real_seconds } else { seconds });
            }
        }
    }

    fn lay_out(&self) -> Vec<Laid> {
        let mut laid: Vec<Laid> = Vec::with_capacity(self.states.len());
        for (element, state) in self.screen.elements.iter().zip(&self.states) {
            let (frame, mut position, scale) = moved(element, state);
            let above = element.parent.map(|parent| &laid[parent]);
            let Frame { anchors: [low, high], position: anchored, size, pivot } = frame.unwrap_or_default();
            let (mut size, pivot) = (Vec2::from(size), Vec2::from(pivot));
            if let (Some(above), Some(_)) = (above, frame) {
                let room = above.rect[1] - above.rect[0];
                let (low, high) = (Vec2::from(low), Vec2::from(high));
                size += room * (high - low);
                let place = above.rect[0] + room * (low + (high - low) * pivot) + Vec2::from(anchored);
                [position[0], position[1]] = place.to_array();
            }
            let turn = Quat::from_array(element.rotation);
            let local = Affine3A::from_scale_rotation_translation(scale.into(), turn, position.into());
            let mut world = above.map_or(local, |above| above.world * local);
            if let Some(at) = state.held_at {
                world.translation = at.into();
            }
            laid.push(Laid { world, rect: [-pivot * size, (Vec2::ONE - pivot) * size] });
        }
        laid
    }

    fn what_fits(&self, index: usize, label: &Label, rect: [Vec2; 2]) -> Label {
        let is_typed = self.typed == Some(index);
        let text = if is_typed { tail(&self.fonts[label.font], label, rect) } else { &label.text };
        Label { text: text.into(), ..label.clone() }
    }

    fn letters(&self, label: &Label, rect: [Vec2; 2]) -> (Option<usize>, Ink, Vec<[Corner; 4]>) {
        let font = &self.fonts[label.font];
        let weight = if label.is_bold { font.bold_weight } else { font.weight };
        let ink = Ink::Letters { spread: font.spread, weight: weight * font.weight_ratio * 0.5 };
        (Some(font.image), ink, lay(font, label, rect))
    }

    fn caret(&self, index: usize, label: &Label, rect: [Vec2; 2]) -> Option<([f32; 4], [Corner; 4])> {
        const WIDTH: Vec2 = Vec2::X;
        let (_, color) = self.caret.filter(|(own, _)| *own == index)?;
        let [low, high] = end_of(&self.fonts[label.font], label, rect);
        Some((color, quad([low, high + WIDTH], [Vec2::ZERO, Vec2::ONE])))
    }

    fn image(&self, picture: &Picture, rect: [Vec2; 2], pivot: Vec2) -> (Option<usize>, Ink, Vec<[Corner; 4]>) {
        let Some(cutout) = picture.sprite.map(|sprite| &self.cutouts[&sprite]) else {
            return (None, Ink::Image, vec![quad(rect, [Vec2::ZERO, Vec2::ONE])]);
        };
        let quads = match picture.filling {
            Filling::Sliced { has_middle } if cutout.border != [Vec2::ZERO; 2] => sliced(cutout, rect, has_middle),
            _ if picture.keeps_its_shape => vec![quad(fitted(cutout, rect, pivot), cutout.uv)],
            _ => vec![quad(rect, cutout.uv)],
        };
        (cutout.image, Ink::Image, quads)
    }

    pub fn sheets(&self) -> Vec<Sheet> {
        let (laid, seen) = (self.lay_out(), self.are_seen());
        let (mut solid, mut sheets) = (Vec::new(), Vec::new());
        for (index, (element, Laid { world, rect })) in self.screen.elements.iter().zip(&laid).enumerate() {
            if !seen[index] {
                continue;
            }
            let pivot = element.frame.map_or(Vec2::ZERO, |frame| frame.pivot.into());
            let picture = element.picture.iter().map(|own| (own.color, self.image(own, *rect, pivot)));
            let shown = element.label.as_ref().map(|own| self.what_fits(index, own, *rect));
            let label = shown.iter().map(|own| (own.color, self.letters(own, *rect)));
            let caret = shown.iter().filter_map(|own| self.caret(index, own, *rect));
            let caret = caret.map(|(color, quad)| (color, (None, Ink::Image, vec![quad])));
            let is_solid = element.picture.is_some_and(|own| own.filling == Filling::Solid);
            for (color, (image, ink, quads)) in picture.chain(label).chain(caret) {
                let place = |corner: Corner| (world.transform_point3(corner.at.extend(0.0)), corner.uv);
                let quads: Vec<_> = quads.into_iter().map(|quad| quad.map(place)).collect();
                if !quads.is_empty() {
                    let world_space = quads
                        .iter()
                        .find_map(|quad| {
                            let normal = (quad[1].0 - quad[0].0).cross(quad[2].0 - quad[0].0);
                            (normal.length_squared() > f32::EPSILON)
                                .then_some(normal.x.abs() > normal.y.abs() && normal.x.abs() > normal.z.abs())
                        })
                        .unwrap_or(false);
                    let sheet = Sheet { image, ink, color, quads, world_space, element: index };
                    if is_solid { solid.push(sheet) } else { sheets.push(sheet) }
                }
            }
        }
        solid.append(&mut sheets);
        solid
    }

    pub fn hit_test(&self, cursor: Vec2, clip_from_world: Mat4, size: [u32; 2]) -> Option<usize> {
        if size[0] == 0 || size[1] == 0 {
            return None;
        }
        for sheet in self.sheets() {
            for quad in sheet.quads {
                let points = quad.map(|(at, _)| {
                    let world = if sheet.world_space { at } else { Vec3::new(at.z, at.y, -at.x) };
                    let clip = clip_from_world.project_point3(world);
                    Vec2::new((clip.x * 0.5 + 0.5) * size[0] as f32, (0.5 - clip.y * 0.5) * size[1] as f32)
                });
                if in_triangle(cursor, [points[0], points[1], points[2]])
                    || in_triangle(cursor, [points[0], points[2], points[3]])
                {
                    return Some(sheet.element);
                }
            }
        }
        None
    }

    pub fn images(&self) -> impl Iterator<Item = usize> {
        let of_pictures = self.cutouts.values().filter_map(|cutout| cutout.image);
        of_pictures.chain(self.fonts.iter().map(|font| font.image))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::f32::consts::FRAC_1_SQRT_2;

    use glam::Vec3;
    use sf_maps::draw::{Element, Filling, Frame, Motion, Picture, Screen, Switch};
    use sf_maps::{Animated, Curve, Key, StateCurve};

    use super::Board;

    fn element(parent: Option<usize>, position: [f32; 2], size: [f32; 2]) -> Element {
        let picture = Picture { sprite: None, color: [1.0; 4], filling: Filling::Whole, keeps_its_shape: false };
        Element {
            name: String::new(),
            parent,
            is_active: true,
            frame: Some(Frame { anchors: [[0.0; 2], [1.0; 2]], position, size, pivot: [0.5; 2] }),
            position: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            label: None,
            picture: parent.map(|_| picture),
            motion: None,
            switch: None,
        }
    }

    fn line(from: f32, to: f32) -> Curve {
        let slope = to - from;
        let key = |time: f32, value: f32| Key { time, value, slope_in: slope, slope_out: slope };
        Curve { keys: vec![key(0.0, from), key(1.0, to)] }
    }

    fn corners(board: &Board) -> Option<[Vec3; 2]> {
        let quads = &board.sheets().pop()?.quads;
        Some([quads[0][3].0, quads[0][1].0])
    }

    #[test]
    fn a_picture_fills_its_frame_grows_and_hides_itself() {
        let motion = Motion {
            animates: Animated::Scale,
            loops: false,
            plays_at_once: true,
            hides_at_the_end: true,
            in_real_time: true,
            axes: [true, true, false],
            curve: line(0.0, 1.0),
            seconds: 1.0,
            multiplier: 1.0,
            delay: 0.0,
        };
        let child = Element { motion: Some(motion), ..element(Some(0), [10.0, 0.0], [-20.0, 0.0]) };
        let screen = Screen { elements: vec![element(None, [0.0; 2], [100.0, 50.0]), child] };
        let mut board = Board::with(screen, &[], HashMap::new());
        assert_eq!(corners(&board), Some([Vec3::new(-30.0, -25.0, 0.0), Vec3::new(50.0, 25.0, 0.0)]));
        board.step(0.5, 0.0);
        assert_eq!(corners(&board), Some([Vec3::new(-10.0, -12.5, 0.0), Vec3::new(30.0, 12.5, 0.0)]));
        board.step(0.5, 0.0);
        assert_eq!(corners(&board), None);
        board.step(0.1, 0.0);
        board.show(1, true);
        board.step(0.5, 0.0);
        assert_eq!(corners(&board), Some([Vec3::new(-10.0, -12.5, 0.0), Vec3::new(30.0, 12.5, 0.0)]));
    }

    #[test]
    fn a_switch_moves_its_element_from_side_to_side() {
        let state = |from: f32, to: f32| StateCurve { curve: line(from, to), duration: 0.02, multiplier: 100.0 };
        let switch = Switch {
            animates: Animated::Position,
            is_on: false,
            stretches_the_frame: false,
            in_real_time: true,
            axes: [true, false, false],
            on: state(1.0, 0.0),
            off: state(0.0, 1.0),
        };
        let child = Element { switch: Some(switch), ..element(Some(0), [10.0, 0.0], [0.0, 0.0]) };
        let screen = Screen { elements: vec![element(None, [0.0; 2], [2.0, 2.0]), child] };
        let mut board = Board::with(screen, &[], HashMap::new());
        let low = |board: &Board| corners(board).expect("a picture")[0] + Vec3::Y;
        assert_eq!(low(&board), Vec3::X * 99.0);
        board.switch(1, true);
        board.step(0.01, 0.0);
        assert_eq!(low(&board), Vec3::X * 59.0);
        board.step(0.01, 0.0);
        assert_eq!(low(&board), Vec3::X * 9.0);
    }

    #[test]
    fn camera_facing_elements_use_world_space() {
        let screen =
            Screen { elements: vec![element(None, [0.0; 2], [2.0, 2.0]), element(Some(0), [0.0; 2], [2.0, 2.0])] };
        let board = Board::with(screen.clone(), &[], HashMap::new());
        let sheets = board.sheets();
        assert_ne!(sheets.len(), 0);
        assert!(sheets.iter().all(|sheet| !sheet.world_space));
        let mut rotated = screen;
        rotated.elements[1].rotation = [0.0, FRAC_1_SQRT_2, 0.0, FRAC_1_SQRT_2];
        let board = Board::with(rotated, &[], HashMap::new());
        let sheets = board.sheets();
        assert_ne!(sheets.len(), 0);
        assert!(sheets.iter().all(|sheet| sheet.world_space));
    }
}
