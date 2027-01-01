use std::cell::RefCell;
use std::collections::HashMap;
use std::f32::consts::FRAC_1_SQRT_2;
use std::sync::Arc;

use glam::{Affine3A, Mat4, Quat, Vec2, Vec3};
use sf_maps::draw::{Art, Button, Filling, Font, Label, Picture, Screen, Sprite, Trigger};
use sf_physics::math;
use sf_stage::Frame;

use crate::letters::{Corner, Text, lay};
use crate::origo_me_bro;

mod filled;
mod live;
mod selectable;
mod typed;

use filled::Fill;
use live::{Live, Rect};
use selectable::Reactions;
pub use selectable::{Pressed, Selectable};
use typed::Typed;

type Corners = [Vec3; 4];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    Image,
    Letters { sharpness: f32, edge: f32 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub image: Option<usize>,
    pub ink: Ink,
    pub color: [f32; 4],
    pub place: Affine3A,
    pub quads: Vec<[(Vec3, Vec2); 4]>,
    pub masks: Vec<Corners>,
    pub element: usize,
}

impl Sheet {
    fn corners(&self) -> impl Iterator<Item = Vec3> + '_ {
        self.quads.iter().flatten().map(|(at, _)| self.place.transform_point3(*at))
    }

    fn is_in_view(&self, clip_from_world: Mat4) -> bool {
        let corners = || self.corners().map(|at| clip_from_world.project_point3(at));
        let is_beside = |axis: usize| corners().all(|at| at[axis] < -1.0) || corners().all(|at| at[axis] > 1.0);
        !is_beside(0) && !is_beside(1)
    }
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

pub fn middle_of(canvas: &[Sheet]) -> Vec3 {
    let corners = || canvas.iter().flat_map(Sheet::corners);
    let low = corners().fold(Vec3::INFINITY, Vec3::min);
    let high = corners().fold(Vec3::NEG_INFINITY, Vec3::max);
    (low + high) * 0.5
}

fn cut_to_a_byte(color: f32) -> f32 {
    (color.clamp(0.0, 1.0) * 255.0).floor() / 255.0
}

#[derive(Clone)]
pub struct Board {
    screen: Screen,
    states: Vec<Live>,
    places_of_the_file: Vec<Option<[Vec2; 2]>>,
    fonts: Arc<[Font]>,
    typed: Option<Typed>,
    cutouts: HashMap<usize, Cutout>,
    changes: usize,
    unfinished: Option<Frame>,
    kept: RefCell<Option<Kept>>,
    reactions: Reactions,
}

#[derive(Clone)]
struct Kept {
    looks: Vec<(Rect, [f32; 4], Option<Vec3>)>,
    changes: usize,
    seen_by: Option<Mat4>,
    sheets: Arc<[Sheet]>,
    hit: Option<(Vec2, [u32; 2], Option<usize>)>,
}

#[derive(Default)]
struct Laid {
    world: Affine3A,
    rect: [Vec2; 2],
    masks: Vec<Corners>,
}

impl Laid {
    fn corners(&self) -> Corners {
        let [low, high] = self.rect;
        [low, Vec2::new(high.x, low.y), high, Vec2::new(low.x, high.y)]
            .map(|corner| self.world.transform_point3(corner.extend(0.0)))
    }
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
        let states = screen.elements.iter().map(Live::of).collect();
        let mut board = Self {
            states,
            places_of_the_file: vec![],
            screen,
            fonts: fonts.into(),
            cutouts,
            typed: None,
            changes: 0,
            unfinished: None,
            kept: RefCell::default(),
            reactions: Reactions::default(),
        };
        board.places_of_the_file = board.places_that_need_no_anchors();
        for element in board.buttons_in(0) {
            if board.is_seen(element) {
                board.on_enable(element);
            }
        }
        board.wake(Frame::of(0.0));
        board
    }

    /// The engine keeps the place that the file stores for a rectangle and works it out from the anchors only when what
    /// is around it changes. The two differ in the last digits.
    fn places_that_need_no_anchors(&self) -> Vec<Option<[Vec2; 2]>> {
        const LAST_DIGITS: f32 = 0.001;
        let mut rects: Vec<[Vec2; 2]> = Vec::with_capacity(self.states.len());
        let mut places = Vec::with_capacity(self.states.len());
        for (index, element) in self.screen.elements.iter().enumerate() {
            let (size, anchored) = self.size_and_place(index, element.parent.map(|parent| rects[parent]));
            let stored = Vec3::from(element.position).truncate();
            places.push((anchored.distance(stored) < LAST_DIGITS).then_some([anchored, stored]));
            let pivot = Vec2::from(element.frame.unwrap_or_default().pivot);
            rects.push([-pivot * size, (Vec2::ONE - pivot) * size]);
        }
        places
    }

    fn size_and_place(&self, index: usize, around: Option<[Vec2; 2]>) -> (Vec2, Vec2) {
        let rect = &self.states[index].rect;
        let (Some([from, to]), Some(frame)) = (around, self.screen.elements[index].frame) else {
            return (rect.size, rect.position.truncate());
        };
        let (room, [low, high]) = (to - from, frame.anchors.map(Vec2::from));
        let place = from + room * (low + (high - low) * Vec2::from(frame.pivot)) + rect.anchored;
        (rect.size + room * (high - low), place)
    }

    pub fn fill_the_view(&mut self, aspect: f32) {
        const HEIGHT_IN_PIXELS: f32 = 1080.0;
        const TOWARDS_THE_CAMERA: [f32; 4] = [0.0, FRAC_1_SQRT_2, 0.0, FRAC_1_SQRT_2];
        const HEIGHT: f32 = 20.0;
        let (Some(canvas), Some(state)) = (self.screen.elements.first_mut(), self.states.first_mut()) else { return };
        if std::mem::replace(&mut canvas.rotation, TOWARDS_THE_CAMERA) != TOWARDS_THE_CAMERA {
            self.changes += 1;
        }
        state.rect.size = Vec2::new(HEIGHT_IN_PIXELS * aspect, HEIGHT_IN_PIXELS);
        state.rect.position = Vec3::ZERO;
        state.rect.scale = Vec3::splat(HEIGHT / HEIGHT_IN_PIXELS);
    }

    pub fn held_at(&self, element: usize) -> Option<Vec3> {
        self.states[element].held_at
    }

    pub fn hold_at(&mut self, element: usize, at: Vec3) {
        self.states[element].held_at = Some(at);
    }

    pub fn scale_of(&self, element: usize) -> Vec3 {
        self.states[element].rect.scale
    }

    pub fn scale(&mut self, element: usize, scale: Vec3) {
        if std::mem::replace(&mut self.states[element].rect.scale, scale) != scale {
            self.changes += 1;
        }
    }

    pub fn turn_to(&mut self, element: usize, turn: Quat) {
        if self.states[element].turned_to.replace(turn) != Some(turn) {
            self.changes += 1;
        }
    }

    pub fn play(&mut self, element: usize) {
        self.play_during(element, Frame::of(0.0));
    }

    pub fn play_during(&mut self, element: usize, frame: Frame) {
        let is_seen = self.is_seen(element);
        self.states[element].play(&self.screen.elements[element], is_seen, frame);
    }

    pub fn button(&self, element: usize) -> Option<&Button> {
        self.screen.elements[element].button.as_ref()
    }

    pub fn triggers(&self, element: usize) -> Option<&Vec<Trigger>> {
        self.screen.elements[element].triggers.as_ref()
    }

    pub fn with_all_above(&self, element: usize) -> Vec<usize> {
        std::iter::successors(Some(element), |own| self.screen.elements[*own].parent).collect()
    }

    pub fn buttons_in(&self, element: usize) -> Vec<usize> {
        let elements = &self.screen.elements;
        let is_inside =
            |own: usize| std::iter::successors(Some(own), |own| elements[*own].parent).any(|own| own == element);
        (0..elements.len()).filter(|own| elements[*own].button.is_some() && is_inside(*own)).collect()
    }

    pub fn is_inside(&self, element: usize, ancestor: usize) -> bool {
        std::iter::successors(Some(element), |current| {
            self.screen.elements.get(*current).and_then(|element| element.parent)
        })
        .any(|current| current == ancestor)
    }

    pub fn who_selects_itself(&self) -> impl Iterator<Item = usize> + use<'_> {
        (0..self.screen.elements.len()).filter(|own| self.screen.elements[*own].selects_itself)
    }

    pub fn who_selects_itself_in(&self, inside: usize) -> Vec<usize> {
        let seen = self.are_seen();
        self.who_selects_itself().filter(|own| seen[*own] && self.is_inside(*own, inside)).collect()
    }

    pub fn is_seen(&self, element: usize) -> bool {
        let mut above = std::iter::successors(Some(element), |own| self.screen.elements[*own].parent);
        above.all(|own| self.is_on(own))
    }

    pub fn is_on(&self, element: usize) -> bool {
        self.states[element].rect.is_active
    }

    pub fn label(&self, element: usize) -> Option<&Label> {
        self.screen.elements[element].label.as_ref()
    }

    pub fn name(&self, element: usize) -> &str {
        &self.screen.elements[element].name
    }

    pub fn children(&self, element: usize) -> impl Iterator<Item = usize> + use<'_> {
        (0..self.screen.elements.len()).filter(move |own| self.screen.elements[*own].parent == Some(element))
    }

    pub fn find_object(&self, inside: usize, name: &str) -> Option<usize> {
        let is_named = |own: &usize| self.screen.elements[*own].name.eq_ignore_ascii_case(name);
        (0..self.screen.elements.len()).find(|own| is_named(own) && self.is_inside(*own, inside))
    }

    pub fn is_a_picture(&self, element: usize) -> bool {
        self.screen.elements[element].picture.is_some()
    }

    pub fn is_playing(&self, element: usize) -> bool {
        self.states[element].is_playing()
    }

    pub fn world_position(&self, element: usize) -> Vec3 {
        self.lay_alone(element).world.translation.into()
    }

    pub fn set_font_size(&mut self, element: usize, size: f32) {
        if let Some(label) = self.screen.elements[element].label.as_mut()
            && label.size.to_bits() != size.to_bits()
        {
            label.size = size;
            self.changes += 1;
        }
    }

    pub fn alpha(&self, element: usize) -> f32 {
        self.screen.elements[element].picture.as_ref().map_or(1.0, |picture| picture.color[3])
    }

    pub fn set_alpha(&mut self, element: usize, alpha: f32) {
        if let Some(picture) = &mut self.screen.elements[element].picture {
            let before = std::mem::replace(&mut picture.color[3], alpha);
            self.changes += usize::from(before.to_bits() != alpha.to_bits());
        }
    }

    pub fn position_of(&self, element: usize) -> Vec3 {
        self.states[element].rect.position
    }

    pub fn write_text(&mut self, element: usize, text: &str) {
        if let Some(label) = self.screen.elements[element].label.as_mut().filter(|label| label.text != text) {
            label.text = text.into();
            self.changes += 1;
        }
    }

    pub fn find(&self, name: &str) -> Option<usize> {
        self.screen.elements.iter().position(|element| element.name == name)
    }

    pub fn selection_geometry(&self, element: usize) -> Option<([f32; 3], f32)> {
        let rect = &self.states.get(element)?.rect;
        Some(([rect.position.x, rect.position.y, rect.position.z], rect.size.x))
    }

    pub fn text_below(&self, element: usize) -> Option<String> {
        let mut pending = vec![element];
        while let Some(current) = pending.pop() {
            if let Some(text) = self.screen.elements.get(current).and_then(|element| element.label.as_ref()) {
                return Some(text.text.clone());
            }
            pending.extend(
                self.screen
                    .elements
                    .iter()
                    .enumerate()
                    .filter(|(_, candidate)| candidate.parent == Some(current))
                    .map(|(index, _)| index),
            );
        }
        None
    }

    pub fn color_by_id(&mut self, id: usize) {
        for element in &mut self.screen.elements {
            let Some(color) = element.colors_by_id.and_then(|colors| colors.get(id).copied()) else { continue };
            element.picture.iter_mut().for_each(|picture| picture.color = color);
            element.label.iter_mut().for_each(|label| label.color = color);
            self.changes += 1;
        }
    }

    pub fn color_the_picture(&mut self, element: usize, color: [f32; 4]) {
        if let Some(picture) = self.screen.elements[element]
            .picture
            .as_mut()
            .filter(|own| own.color.map(f32::to_bits) != color.map(f32::to_bits))
        {
            picture.color = color;
            self.changes += 1;
        }
    }

    pub fn fill(&mut self, element: usize, amount: f32) {
        let picture = self.screen.elements[element].picture.as_mut();
        if let Some(Picture { filling: Filling::Partly { share, .. }, .. }) = picture
            && share.to_bits() != amount.to_bits()
        {
            *share = amount;
            self.changes += 1;
        }
    }

    pub fn show(&mut self, element: usize, is_active: bool) {
        if self.is_on(element) != is_active {
            self.switch_with_the_buttons(element, is_active);
        }
    }

    pub fn switch(&mut self, element: usize, is_on: bool) {
        match (self.states[element].state1(), &mut self.screen.elements[element].state_animation) {
            (Some(state1), _) => *state1 = is_on,
            (None, Some(before_the_start)) => before_the_start.starts_in_first = is_on,
            (None, None) => {}
        }
    }

    pub fn state1(&self, element: usize) -> bool {
        let stored = self.screen.elements[element].state_animation.as_ref();
        self.states[element].is_in_state1().or(stored.map(|own| own.starts_in_first)).unwrap_or(true)
    }

    pub fn write(&mut self, element: usize, text: &str, color: [f32; 4]) {
        self.write_text(element, text);
        self.color_text(element, color);
    }

    pub fn color_text(&mut self, element: usize, color: [f32; 4]) {
        if let Some(label) = self.screen.elements[element].label.as_mut().filter(|label| !label.color.iter().eq(&color))
        {
            label.color = color;
            self.changes += 1;
        }
    }

    fn are_seen(&self) -> Vec<bool> {
        let mut seen: Vec<bool> = Vec::with_capacity(self.states.len());
        for (element, state) in self.screen.elements.iter().zip(&self.states) {
            seen.push(state.rect.is_active && element.parent.is_none_or(|parent| seen[parent]));
        }
        seen
    }

    fn wake(&mut self, frame: Frame) {
        let seen = self.are_seen();
        for ((element, state), is_seen) in self.screen.elements.iter().zip(&mut self.states).zip(seen) {
            state.wake(element, is_seen, frame);
        }
    }

    pub fn end_of_frame(&mut self) {
        let Some(frame) = self.unfinished.take() else { return };
        let seen = self.are_seen();
        for (state, _) in self.states.iter_mut().zip(seen).filter(|(_, is_seen)| *is_seen) {
            state.end_of_frame(frame);
        }
    }

    pub fn step(&mut self, frame: Frame) {
        self.end_of_frame();
        self.wake(frame);
        self.go_on_with_the_fades();
        let seen = self.are_seen();
        for (state, _) in self.states.iter_mut().zip(seen).filter(|(_, is_seen)| *is_seen) {
            state.step(frame);
        }
        self.unfinished = Some(frame);
    }

    fn lay_out(&self, seen: &[bool]) -> Vec<Laid> {
        let mut laid: Vec<Laid> = Vec::with_capacity(self.states.len());
        for (element, is_seen) in seen.iter().enumerate() {
            let above = self.screen.elements[element].parent.map(|parent| &laid[parent]);
            laid.push(if *is_seen { self.lay_under(element, above) } else { Laid::default() });
        }
        laid
    }

    fn lay_alone(&self, element: usize) -> Laid {
        let above = self.screen.elements[element].parent.map(|parent| self.lay_alone(parent));
        self.lay_under(element, above.as_ref())
    }

    fn lay_under(&self, index: usize, above: Option<&Laid>) -> Laid {
        let (element, state) = (&self.screen.elements[index], &self.states[index]);
        let frame = element.frame.unwrap_or_default();
        let (rect, pivot) = (&state.rect, Vec2::from(frame.pivot));
        let (size, anchored) = self.size_and_place(index, above.map(|above| above.rect));
        let stored = self.places_of_the_file[index].filter(|[from_the_anchors, _]| *from_the_anchors == anchored);
        let mut position = stored.map_or(anchored, |[_, stored]| stored).extend(rect.position.z);
        position.x += self.typed.as_ref().filter(|typed| typed.element == index).map_or(0.0, |typed| typed.scrolled);
        let turn = Quat::from_array(element.rotation);
        let local = Affine3A::from_scale_rotation_translation(rect.scale, turn, position);
        let mut world = above.map_or(local, |above| above.world * local);
        if element.stays_at_origin {
            origo_me_bro::late_update(&mut world);
        }
        if let Some(at) = state.held_at {
            world.translation = at.into();
        }
        if let Some(turn) = state.turned_to {
            let (scale, _, at) = world.to_scale_rotation_translation();
            world = Affine3A::from_scale_rotation_translation(scale, turn, at);
        }
        let masks = above.map_or_else(Vec::new, |above| above.masks.clone());
        let mut own = Laid { world, rect: [-pivot * size, (Vec2::ONE - pivot) * size], masks };
        if element.is_mask {
            own.masks.push(own.corners());
        }
        own
    }

    fn letters(&self, label: &Label, rect: [Vec2; 2], world: &Affine3A) -> (Option<usize>, Ink, Vec<[Corner; 4]>) {
        let font = &self.fonts[label.font];
        let Text { scale, letters } = lay(font, label, rect);
        let weight = if label.is_bold { font.bold_weight } else { font.weight };
        let sharpness = scale * world.matrix3.y_axis.length() * font.spread;
        let edge = (weight * font.weight_ratio).mul_add(-0.5, 0.5);
        (Some(font.image), Ink::Letters { sharpness, edge }, letters)
    }

    fn image(&self, picture: &Picture, rect: [Vec2; 2], pivot: Vec2) -> (Option<usize>, Ink, Vec<[Corner; 4]>) {
        let Some(cutout) = picture.sprite.map(|sprite| &self.cutouts[&sprite]) else {
            return (None, Ink::Image, vec![quad(rect, [Vec2::ZERO, Vec2::ONE])]);
        };
        let quads = match picture.filling {
            Filling::Sliced { has_middle } if cutout.border != [Vec2::ZERO; 2] => sliced(cutout, rect, has_middle),
            Filling::Partly { method, origin, share, clockwise } => {
                let rect = if picture.keeps_its_shape { fitted(cutout, rect, pivot) } else { rect };
                Fill { method, origin: origin as usize, amount: share, clockwise }.quads(rect, cutout.uv)
            }
            _ if picture.keeps_its_shape => vec![quad(fitted(cutout, rect, pivot), cutout.uv)],
            _ => vec![quad(rect, cutout.uv)],
        };
        (cutout.image, Ink::Image, quads)
    }

    fn looks_as_in(&self, kept: &Kept) -> bool {
        let is_alike = |(state, (rect, tint, held_at)): (&Live, &(Rect, [f32; 4], Option<Vec3>))| {
            (&state.rect, state.tint, state.held_at) == (rect, *tint, *held_at)
        };
        kept.changes == self.changes && self.states.iter().zip(&kept.looks).all(is_alike)
    }

    pub fn sheets(&self, seen_by: Option<Mat4>) -> Arc<[Sheet]> {
        let is_the_same = |kept: &&Kept| kept.seen_by == seen_by && self.looks_as_in(kept);
        if let Some(kept) = self.kept.borrow().as_ref().filter(is_the_same) {
            return kept.sheets.clone();
        }
        let is_in_view = |sheet: &Sheet| seen_by.is_none_or(|clip_from_world| sheet.is_in_view(clip_from_world));
        let sheets: Arc<[Sheet]> = self.all_sheets().into_iter().filter(is_in_view).collect();
        let looks = self.states.iter().map(|state| (state.rect.clone(), state.tint, state.held_at)).collect();
        self.kept.replace(Some(Kept { looks, changes: self.changes, seen_by, sheets: sheets.clone(), hit: None }));
        sheets
    }

    fn matrix_of_the_canvas(&self, element: usize, laid: &[Laid]) -> Affine3A {
        let above = self.with_all_above(element).into_iter();
        let mut own = above.filter(|above| self.screen.elements[*above].has_its_own_matrix);
        let has_a_size = |matrix: &Affine3A| matrix.matrix3.determinant() != 0.0;
        own.next().map(|canvas| laid[canvas].world).filter(has_a_size).unwrap_or(Affine3A::IDENTITY)
    }

    fn all_sheets(&self) -> Vec<Sheet> {
        let seen = self.are_seen();
        let laid = self.lay_out(&seen);
        let (mut solid, mut sheets) = (Vec::new(), Vec::new());
        for (index, (element, Laid { world, rect, masks })) in self.screen.elements.iter().zip(&laid).enumerate() {
            if !seen[index] {
                continue;
            }
            let pivot = element.frame.map_or(Vec2::ZERO, |frame| frame.pivot.into());
            let drawn_with = self.matrix_of_the_canvas(index, &laid);
            let in_its_place = drawn_with.inverse() * *world;
            let tint = self.states[index].tint;
            let tinted = |color: [f32; 4]| std::array::from_fn(|part| color[part] * tint[part]);
            let picture = element.picture.iter();
            let picture = picture.map(|own| (tinted(own.color.map(cut_to_a_byte)), self.image(own, *rect, pivot)));
            let shown = element.label.iter();
            let label = shown.clone().map(|own| (own.color.map(cut_to_a_byte), self.letters(own, *rect, world)));
            let caret = shown.filter_map(|own| self.under_the_letters(index, own, *rect));
            let caret = caret.map(|(color, quad)| (color.map(cut_to_a_byte), (None, Ink::Image, vec![quad])));
            let is_solid = element.picture.is_some_and(|own| own.filling == Filling::Solid);
            for (color, (image, ink, quads)) in picture.chain(caret).chain(label) {
                let place = |corner: Corner| (in_its_place.transform_point3(corner.at.extend(0.0)), corner.uv);
                let quads: Vec<_> = quads.into_iter().map(|quad| quad.map(place)).collect();
                if !quads.is_empty() {
                    let sheet =
                        Sheet { image, ink, color, place: drawn_with, quads, masks: masks.clone(), element: index };
                    if is_solid { solid.push(sheet) } else { sheets.push(sheet) }
                }
            }
        }
        solid.append(&mut sheets);
        solid
    }

    pub fn raycast(&self, cursor: Vec2, clip_from_world: Mat4, size: [u32; 2]) -> Option<usize> {
        let mut kept = self.kept.borrow_mut();
        let is_the_same = |kept: &&mut Kept| kept.seen_by == Some(clip_from_world) && self.looks_as_in(kept);
        let Some(kept) = kept.as_mut().filter(is_the_same) else {
            return self.find_under(cursor, clip_from_world, size);
        };
        match kept.hit {
            Some((at, of, hit)) if (at, of) == (cursor, size) => hit,
            _ => {
                let hit = self.find_under(cursor, clip_from_world, size);
                kept.hit = Some((cursor, size, hit));
                hit
            }
        }
    }

    fn find_under(&self, cursor: Vec2, clip_from_world: Mat4, size: [u32; 2]) -> Option<usize> {
        let on_screen = |at: Vec3| {
            let clip = clip_from_world.project_point3(at);
            Vec2::new((clip.x * 0.5 + 0.5) * size[0] as f32, (0.5 - clip.y * 0.5) * size[1] as f32)
        };
        let is_under = |corners: Corners| {
            let [a, b, c, d] = corners.map(on_screen);
            in_triangle(cursor, [a, b, c]) || in_triangle(cursor, [a, c, d])
        };
        let seen = self.are_seen();
        let laid = self.lay_out(&seen);
        let is_hit = |element: &usize| {
            seen[*element]
                && self.screen.elements[*element].takes_the_pointer
                && is_under(laid[*element].corners())
                && laid[*element].masks.iter().all(|mask| is_under(*mask))
        };
        (0..laid.len()).rev().find(is_hit)
    }

    pub fn middle_of_the_frame(&self, element: usize) -> math::Vec3 {
        let Laid { world, rect: [low, high], .. } = self.lay_alone(element);
        math::Vec3::from_array(world.transform_point3(((low + high) * 0.5).extend(0.0)).to_array())
    }

    pub fn point_on_the_edge(&self, element: usize, way: math::Vec3) -> math::Vec3 {
        let Laid { world, rect: [low, high], .. } = self.lay_alone(element);
        let edge = (low + high) * 0.5 + (high - low) * (Vec2::new(way.x, way.y) * 0.5);
        math::Vec3::from_array(world.transform_point3(edge.extend(0.0)).to_array())
    }

    pub fn turned_with(&self, element: usize, way: math::Vec3) -> math::Vec3 {
        let (_, turn, _) = self.lay_alone(element).world.to_scale_rotation_translation();
        math::Vec3::from_array((turn * Vec3::from_array(way.to_array())).to_array())
    }

    pub fn images(&self) -> impl Iterator<Item = usize> {
        let of_pictures = self.cutouts.values().filter_map(|cutout| cutout.image);
        of_pictures.chain(self.fonts.iter().map(|font| font.image))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use glam::{Mat4, Vec2, Vec3};
    use sf_maps::draw::{Element, Frame as Place, Screen};
    use sf_maps::{AnimationType, CodeAnimation, Curve, Key, StateAnimation, StateCurve};
    use sf_stage::Frame;

    use super::Board;
    use crate::invented_screen::{self, button, picture};

    const HALF: Frame = Frame { seconds: 0.0, unscaled_seconds: 0.5, pause_time: 1.0 };
    const STEP: Frame = Frame { seconds: 0.0, unscaled_seconds: 0.01, pause_time: 1.0 };

    fn element(parent: Option<usize>, position: [f32; 2], size: [f32; 2]) -> Element {
        Element {
            frame: Some(Place { anchors: [[0.0; 2], [1.0; 2]], position, size, pivot: [0.5; 2] }),
            picture: parent.map(|_| picture()),
            ..invented_screen::element(parent, "")
        }
    }

    fn board(elements: Vec<Element>) -> Board {
        Board::with(Screen { elements }, &[], HashMap::new())
    }

    fn line(from: f32, to: f32) -> Curve {
        let slope = to - from;
        let key = |time: f32, value: f32| Key { time, value, slope_in: slope, slope_out: slope };
        Curve { keys: vec![key(0.0, from), key(1.0, to)] }
    }

    fn corners(board: &Board) -> Option<[Vec3; 2]> {
        let sheet = board.all_sheets().pop()?;
        Some([3, 1].map(|corner| sheet.place.transform_point3(sheet.quads[0][corner].0)))
    }

    #[test]
    fn a_picture_fills_its_frame_grows_and_hides_itself() {
        let animation = CodeAnimation {
            animates: AnimationType::Scale,
            looping: false,
            play_on_awake: true,
            disables_object: true,
            in_real_time: true,
            axes: [true, true, false],
            curve: line(0.0, 1.0),
            duration: 1.0,
            random_duration: 0.0,
            multiplier: 1.0,
            first_delay: 0.0,
            loops: 0,
            on_end: Vec::new(),
            synced: false,
        };
        let child = Element { code_animation: Some(animation), ..element(Some(0), [10.0, 0.0], [-20.0, 0.0]) };
        let mut board = board(vec![element(None, [0.0; 2], [100.0, 50.0]), child]);
        board.step(HALF);
        board.end_of_frame();
        assert_eq!(corners(&board), Some([Vec3::new(-10.0, -12.5, 0.0), Vec3::new(30.0, 12.5, 0.0)]));
        board.step(Frame { pause_time: 0.0, ..HALF });
        board.end_of_frame();
        assert_eq!(corners(&board), Some([Vec3::new(-10.0, -12.5, 0.0), Vec3::new(30.0, 12.5, 0.0)]));
        board.step(HALF);
        board.end_of_frame();
        board.step(HALF);
        board.end_of_frame();
        assert_eq!(corners(&board), None);
    }

    fn slides(starts_in_first: bool) -> StateAnimation {
        let state = |from: f32, to: f32| StateCurve { curve: line(from, to), duration: 0.02, multiplier: 100.0 };
        StateAnimation {
            animates: AnimationType::Position,
            starts_in_first,
            rect_scale: true,
            scale_with_time_scale: false,
            dont_play_for: 0.0,
            axes: [true, false, false],
            first: state(1.0, 0.0),
            second: state(0.0, 1.0),
        }
    }

    #[test]
    fn a_switch_moves_its_element_from_side_to_side() {
        let child = Element { state_animation: Some(slides(false)), ..element(Some(0), [10.0, 0.0], [0.0, 0.0]) };
        let mut board = board(vec![element(None, [0.0; 2], [2.0, 2.0]), child]);
        let low = |board: &Board| corners(board).expect("a picture")[0] + Vec3::Y;
        assert_eq!(low(&board), Vec3::X * 99.0);
        board.switch(1, true);
        board.step(Frame { unscaled_seconds: 0.005, ..STEP });
        board.end_of_frame();
        assert_eq!(low(&board), Vec3::X * 59.0);
        board.step(STEP);
        board.end_of_frame();
        assert_eq!(low(&board), Vec3::X * 9.0);
    }

    #[test]
    fn the_kept_sheets_follow_every_change() {
        let child = Element { state_animation: Some(slides(false)), ..element(Some(0), [10.0, 0.0], [0.0, 0.0]) };
        let mut board = board(vec![element(None, [0.0; 2], [2.0, 2.0]), child]);
        let changes: [fn(&mut Board); 6] = [
            |board| board.states[1].tint = [0.5; 4],
            |board| board.switch(1, true),
            |board| board.step(STEP),
            |board| board.hold_at(1, Vec3::ONE),
            |board| board.fill_the_view(2.0),
            |board| board.show(1, false),
        ];
        for change in changes {
            let before = board.sheets(None);
            assert!(std::sync::Arc::ptr_eq(&before, &board.sheets(None)));
            change(&mut board);
            assert_eq!(*board.sheets(None), *board.all_sheets());
        }
    }

    #[test]
    fn sheets_outside_the_view_are_left_out() {
        let at = |x: f32| element(Some(0), [x, 0.0], [0.0, 0.0]);
        let board = board(vec![element(None, [0.0; 2], [1.0, 1.0]), at(0.0), at(1.4), at(1.6), at(-9.0)]);
        let seen: Vec<usize> = board.sheets(Some(Mat4::IDENTITY)).iter().map(|sheet| sheet.element).collect();
        assert_eq!(seen, [1, 2]);
    }

    #[test]
    fn a_picture_shows_a_frame_before_its_end() {
        let child = Element { state_animation: Some(slides(false)), ..element(Some(0), [10.0, 0.0], [0.0, 0.0]) };
        let mut board = board(vec![element(None, [0.0; 2], [2.0, 2.0]), child]);
        board.switch(1, true);
        board.step(Frame { unscaled_seconds: 0.005, ..STEP });
        let drawn = corners(&board);
        board.end_of_frame();
        let at_the_end = corners(&board);
        assert_ne!(at_the_end, drawn);
        board.end_of_frame();
        assert_eq!(corners(&board), at_the_end);
    }

    #[test]
    fn a_switch_before_the_start_counts() {
        let child = Element {
            is_active: false,
            state_animation: Some(slides(true)),
            ..element(Some(0), [10.0, 0.0], [0.0, 0.0])
        };
        let mut board = board(vec![element(None, [0.0; 2], [2.0, 2.0]), child]);
        board.switch(1, false);
        assert!(!board.state1(1));
        board.show(1, true);
        board.step(STEP);
        board.end_of_frame();
        assert_eq!(corners(&board).expect("a picture")[0], Vec3::new(99.0, -1.0, 0.0));
    }

    #[test]
    fn a_rectangle_stays_where_the_file_puts_it_until_what_is_around_it_changes() {
        const LAST_DIGITS: f32 = 0.000_015;
        let frame = Place { anchors: [[0.0; 2]; 2], position: [50.0, 50.0], size: [0.0; 2], pivot: [0.5; 2] };
        let position = [LAST_DIGITS, 0.0, 0.0];
        let child = Element { position, frame: Some(frame), ..element(Some(0), [0.0; 2], [0.0; 2]) };
        let mut board = board(vec![element(None, [0.0; 2], [100.0, 100.0]), child]);
        let middle = |board: &Board| corners(board).expect("a picture")[0].x.to_bits();
        assert_eq!(middle(&board), LAST_DIGITS.to_bits());
        board.states[0].rect.size.x = 200.0;
        assert_eq!(middle(&board), (-50.0_f32).to_bits(), "half of 200 to the left, and 50 back");
    }

    #[test]
    fn a_button_is_hit_only_where_the_mask_leaves_it() {
        let mask = Element { is_mask: true, picture: None, ..element(Some(0), [0.0; 2], [-1.0, 0.0]) };
        let child = Element { button: Some(button(2)), ..element(Some(1), [0.0; 2], [1.0, 0.0]) };
        let mut board = board(vec![element(None, [0.0; 2], [2.0, 2.0]), mask, child]);
        let under = |board: &Board, x: f32| board.raycast(Vec2::new(x, 50.0), Mat4::IDENTITY, [100, 100]);
        board.sheets(Some(Mat4::IDENTITY));
        assert_eq!((under(&board, 10.0), under(&board, 50.0), under(&board, 50.0)), (Some(0), Some(2), Some(2)));
        board.show(2, false);
        assert_eq!(under(&board, 50.0), Some(1));
    }
}
