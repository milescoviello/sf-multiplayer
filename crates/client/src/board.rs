use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use glam::{Affine3A, Mat4, Quat, Vec2, Vec3};
use sf_maps::draw::{Above, Art, Button, Filling, Font, Label, Picture, Screen, Trigger};
use sf_physics::math;
use sf_physics::unity::Local;
use sf_stage::Frame;

use crate::letters::{Corner, Text, lay};
use crate::origo_me_bro::{self, CanvasAtTheOrigin};

pub mod branch;
mod exchange;
mod filled;
mod image;
mod listeners;
mod live;
pub mod rect_transform;
mod scrolling;
mod selectable;
mod typed;

use branch::Branch;
use image::{Cutout, populate_mesh, quad};
use live::{Live, Rect};
use scrolling::Scrolling;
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

pub fn middle_of(canvas: &[Sheet]) -> Vec3 {
    let corners = || canvas.iter().flat_map(Sheet::corners);
    let low = corners().fold(Vec3::INFINITY, Vec3::min);
    let high = corners().fold(Vec3::NEG_INFINITY, Vec3::max);
    (low + high) * 0.5
}

fn cut_to_a_byte(color: f32) -> f32 {
    (color.clamp(0.0, 1.0) * 255.0).floor() / 255.0
}

/// A picture gives its color to the mesh as cut bytes. The engine multiplies them by the color of the renderer and rounds.
fn tinted(color: [f32; 4], tint: [f32; 4]) -> [f32; 4] {
    std::array::from_fn(|part| ((cut_to_a_byte(color[part]) * tint[part]).clamp(0.0, 1.0) * 255.0).round() / 255.0)
}

#[derive(Clone)]
pub struct Board {
    screen: Screen,
    hangs_from: Branch,
    stands_at: Option<Branch>,
    states: Vec<Live>,
    places_of_the_file: Vec<Option<[Vec2; 2]>>,
    fonts: Arc<[Font]>,
    typed: Option<Typed>,
    cutouts: HashMap<usize, Cutout>,
    changes: usize,
    frame: Frame,
    is_unfinished: bool,
    kept: RefCell<Option<Kept>>,
    reactions: Reactions,
    scrolling: Vec<Scrolling>,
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
    branch: Branch,
    world: Affine3A,
    rect: [Vec2; 2],
    size: Vec2,
    masks: Vec<Corners>,
    cuts: Vec<Corners>,
}

impl Laid {
    fn low_and_size(&self) -> [Vec2; 2] {
        [self.rect[0], self.size]
    }

    fn corners(&self) -> Corners {
        self.corners_inside(0.0)
    }

    fn local_corners(&self, edge: f32) -> Corners {
        let [low, high] = [self.rect[0] + edge, self.rect[1] - edge];
        [low, Vec2::new(high.x, low.y), high, Vec2::new(low.x, high.y)].map(|corner| corner.extend(0.0))
    }

    fn corners_inside(&self, edge: f32) -> Corners {
        self.local_corners(edge).map(|corner| self.world.transform_point3(corner))
    }

    fn corners_by_the_transform(&self) -> Corners {
        self.local_corners(0.0).map(|corner| Vec3::from_array(self.branch.point(kept(corner)).to_array()))
    }
}

fn kept(at: Vec3) -> math::Vec3 {
    math::Vec3::from_array(at.to_array())
}

fn rotation([x, y, z, w]: [f32; 4]) -> math::Quat {
    math::Quat { x, y, z, w }
}

fn placed_by(above: &Above) -> Local {
    Local { position: kept(above.position.into()), rotation: rotation(above.rotation), scale: kept(above.scale.into()) }
}

fn in_triangle(point: Vec2, [a, b, c]: [Vec2; 3]) -> bool {
    let side = |a: Vec2, b: Vec2, c: Vec2| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let sides = [side(a, b, point), side(b, c, point), side(c, a, point)];
    !sides.iter().any(|value| *value < 0.0) || !sides.iter().any(|value| *value > 0.0)
}

impl Board {
    pub fn new(art: &Art, screen: Screen) -> Self {
        let sprites = screen.elements.iter().filter_map(|element| element.picture?.sprite);
        let cutouts = sprites.map(|sprite| (sprite, Cutout::of(&art.sprites()[sprite], art))).collect();
        Self::with(screen, art.fonts(), cutouts)
    }

    pub(crate) fn with(screen: Screen, fonts: &[Font], cutouts: HashMap<usize, Cutout>) -> Self {
        let states = screen.elements.iter().map(Live::of).collect();
        let hangs_from = screen.above.iter().map(placed_by).collect();
        let mut board = Self {
            states,
            places_of_the_file: vec![],
            scrolling: screen.scroll_views.iter().copied().map(Scrolling::new).collect(),
            screen,
            hangs_from,
            stands_at: None,
            fonts: fonts.into(),
            cutouts,
            typed: None,
            changes: 0,
            frame: Frame::of(0.0),
            is_unfinished: false,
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
            rects.push([-pivot * size, size]);
        }
        places
    }

    /// The sums go in the order of the engine: another one ends in other last bits, and letters then stand a hair beside.
    fn size_and_place(&self, index: usize, low_and_size_around: Option<[Vec2; 2]>) -> (Vec2, Vec2) {
        let rect = &self.states[index].rect;
        let (Some([from, room]), Some(frame)) = (low_and_size_around, self.screen.elements[index].frame) else {
            return (rect.size, rect.position.truncate());
        };
        let (pivot, [first, last]) =
            (Vec2::from(frame.pivot), frame.anchors.map(|share| room * Vec2::from(share) + from));
        let size = (last - first) + rect.size;
        let low = (first + rect.anchored) - rect.size * pivot;
        (size, size * pivot + low)
    }

    pub fn fill_the_view(&mut self, aspect: f32) {
        const HEIGHT_IN_PIXELS: f32 = 1080.0;
        const HEIGHT: f32 = 20.0;
        const BEFORE_THE_CAMERA_OF_THE_PAUSE: f32 = -1.28;
        let Some(state) = self.states.first_mut() else { return };
        state.rect.size = Vec2::new(HEIGHT_IN_PIXELS * aspect, HEIGHT_IN_PIXELS);
        state.rect.position = Vec3::Z * BEFORE_THE_CAMERA_OF_THE_PAUSE;
        state.rect.scale = Vec3::splat(HEIGHT / HEIGHT_IN_PIXELS);
    }

    pub fn stand_at(&mut self, there: Branch) {
        if self.stands_at.as_ref() != Some(&there) {
            self.stands_at = Some(there);
            self.changes += 1;
        }
    }

    pub fn canvas_at_the_origin(&self) -> Option<CanvasAtTheOrigin> {
        let canvas = self.screen.elements.first().filter(|canvas| canvas.stays_at_origin)?;
        Some(CanvasAtTheOrigin::of(canvas.frame?))
    }

    pub fn held_at(&self, element: usize) -> Option<Vec3> {
        self.states[element].held_at
    }

    pub fn hold_at(&mut self, element: usize, at: Vec3) {
        self.states[element].held_at = Some(at);
    }

    pub fn place(&mut self, element: usize, there: Local) {
        if self.states[element].placed.replace(there) != Some(there) {
            self.changes += 1;
        }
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

    /// The first part of a coroutine runs at once, with the time of the frame that is on. So this comes after `step`.
    pub fn play(&mut self, element: usize) {
        let is_seen = self.is_seen(element);
        self.states[element].play(&self.screen.elements[element], is_seen, self.frame);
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

    pub fn first_label_in(&self, element: usize) -> Option<usize> {
        let elements = self.screen.elements.iter().enumerate().skip(element);
        elements
            .into_iter()
            .find(|(own, part)| part.label.is_some() && self.is_inside(*own, element))
            .map(|(own, _)| own)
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

    /// An object that comes on in a fixed step starts its coroutine there, with the seconds since the step before.
    pub fn show_since(&mut self, element: usize, unscaled_seconds: f32) {
        self.end_of_frame();
        self.show(element, true);
        let (is_seen, frame) = (self.is_seen(element), Frame { unscaled_seconds, ..self.frame });
        self.states[element].wake(&self.screen.elements[element], is_seen, frame);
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
        if !std::mem::take(&mut self.is_unfinished) {
            return;
        }
        let seen = self.are_seen();
        for (state, _) in self.states.iter_mut().zip(seen).filter(|(_, is_seen)| *is_seen) {
            state.end_of_frame(self.frame);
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
        self.late_update_the_scrolling(frame.unscaled_seconds);
        (self.frame, self.is_unfinished) = (frame, true);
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
        let (size, anchored) = self.size_and_place(index, above.map(Laid::low_and_size));
        let stored = self.places_of_the_file[index].filter(|[from_the_anchors, _]| *from_the_anchors == anchored);
        let mut position = stored.map_or(anchored, |[_, stored]| stored).extend(rect.position.z);
        position.x += self.typed.as_ref().filter(|typed| typed.element == index).map_or(0.0, |typed| typed.scrolled);
        let own = Local { position: kept(position), rotation: rotation(element.rotation), scale: kept(rect.scale) };
        let own = state.placed.map_or(own, |there| Local { scale: own.scale, ..there });
        let stands_at = self.stands_at.as_ref().filter(|_| above.is_none());
        let hanging = || above.map_or(&self.hangs_from, |above| &above.branch).holding(own);
        let mut branch = stands_at.cloned().unwrap_or_else(hanging);
        if element.stays_at_origin && stands_at.is_none() {
            origo_me_bro::late_update(&mut branch);
        }
        if let Some(at) = state.held_at {
            branch.put_at(kept(at));
        }
        if let Some(turn) = state.turned_to {
            branch.turn_to(rotation(turn.to_array()));
        }
        let world = branch.world_from_local();
        let (masks, cuts) = above.map_or_else(Default::default, |above| (above.masks.clone(), above.cuts.clone()));
        let mut own = Laid { branch, world, rect: [-pivot * size, -pivot * size + size], size, masks, cuts };
        if let Some(mask) = element.mask {
            own.masks.push(own.corners());
            own.cuts.push(own.corners_inside(mask.see_through_edge));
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
        let cutout = picture.sprite.map(|sprite| &self.cutouts[&sprite]);
        (cutout.and_then(|own| own.image), Ink::Image, populate_mesh(picture, cutout, rect, pivot))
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

    fn canvas_of<'a>(&self, element: usize, laid: &'a [Laid]) -> Option<&'a Laid> {
        let above = self.with_all_above(element).into_iter();
        let canvas = above.filter(|above| self.screen.elements[*above].has_its_own_matrix).map(|own| &laid[own]).next();
        canvas.filter(|canvas| canvas.world.matrix3.determinant() != 0.0)
    }

    fn all_sheets(&self) -> Vec<Sheet> {
        let seen = self.are_seen();
        let laid = self.lay_out(&seen);
        let (mut solid, mut sheets) = (Vec::new(), Vec::new());
        for (index, (element, Laid { world, rect, cuts, .. })) in self.screen.elements.iter().zip(&laid).enumerate() {
            if !seen[index] {
                continue;
            }
            let pivot = element.frame.map_or(Vec2::ZERO, |frame| frame.pivot.into());
            let canvas = self.canvas_of(index, &laid);
            let drawn_with = canvas.map_or(Affine3A::IDENTITY, |canvas| canvas.world);
            let is_a_mesh_of_its_own = element.has_its_own_matrix && element.label.is_some();
            let in_its_place = match canvas {
                Some(_) if is_a_mesh_of_its_own => Affine3A::IDENTITY,
                Some(canvas) => canvas.branch.local_from_world() * *world,
                None => *world,
            };
            let tint = self.states[index].tint;
            let picture = element.picture.iter();
            let picture = picture.map(|own| (tinted(own.color, tint), self.image(own, *rect, pivot)));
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
                        Sheet { image, ink, color, place: drawn_with, quads, masks: cuts.clone(), element: index };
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
impl Board {
    pub fn picture_color(&self, element: usize) -> [f32; 4] {
        self.screen.elements[element].picture.map_or([0.0; 4], |picture| picture.color)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::f32::consts::FRAC_1_SQRT_2;

    use glam::{Mat4, Vec2, Vec3};
    use sf_maps::draw::{Above, Element, Frame as Place, Label, Mask, Picture, Screen};
    use sf_maps::{AnimationType, CodeAnimation, Curve, Key, StateAnimation, StateCurve};
    use sf_stage::Frame;

    use super::{Board, Branch, Local, math, tinted};
    use crate::answers::compare;
    use crate::dice::Dice;
    use crate::invented_screen::{self, button, picture};
    use crate::letters::lay;
    use crate::letters::tests::{font, label};

    fn hue(dice: &mut Dice) -> [f32; 4] {
        [(); 4].map(|()| dice.roll(17) as f32 / 16.0)
    }

    fn told(color: Option<[f32; 4]>) -> String {
        color.map_or("none".into(), |color| color.map(|part| format!("{:08x}", part.to_bits())).join(","))
    }

    #[test]
    fn a_bar_takes_the_color_of_its_player() {
        compare("SetImageColorByID", |dice, answers| {
            dice.roll(1_000_000);
            let id = (!dice.one_in(6)).then(|| dice.roll(6) as i32 - 1);
            let has_a_picture = !dice.one_in(4);
            let has_a_text = !dice.chance();
            let mut bar = invented_screen::element(None, "bar");
            bar.picture = has_a_picture.then(|| Picture { color: hue(dice), ..picture() });
            bar.label = has_a_text.then(|| Label { color: hue(dice), ..invented_screen::label() });
            bar.colors_by_id = Some([(); 4].map(|()| hue(dice)));
            let mut board = Board::with(Screen { elements: vec![bar], ..Screen::default() }, &[], HashMap::new());
            if let Some(id) = id.and_then(|id| usize::try_from(id).ok()) {
                board.color_by_id(id);
            }
            let bar = &board.screen.elements[0];
            let colors = [bar.picture.as_ref().map(|own| own.color), bar.label.as_ref().map(|own| own.color)];
            answers.say(colors.map(told).join(" "));
        });
    }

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
        Board::with(Screen { elements, ..Screen::default() }, &[], HashMap::new())
    }

    fn line(from: f32, to: f32) -> Curve {
        let slope = to - from;
        let key = |time: f32, value: f32| Key { time, value, slope_in: slope, slope_out: slope };
        Curve { keys: vec![key(0.0, from), key(1.0, to)] }
    }

    fn corners(board: &Board) -> Option<[Vec3; 2]> {
        let sheet = board.all_sheets().pop()?;
        Some([0, 2].map(|corner| sheet.place.transform_point3(sheet.quads[0][corner].0)))
    }

    fn grows(play_on_awake: bool) -> CodeAnimation {
        CodeAnimation {
            animates: AnimationType::Scale,
            looping: false,
            play_on_awake,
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
        }
    }

    #[test]
    fn a_picture_fills_its_frame_grows_and_hides_itself() {
        let child = Element { code_animation: Some(grows(true)), ..element(Some(0), [10.0, 0.0], [-20.0, 0.0]) };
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

    #[test]
    fn a_played_animation_begins_with_the_frame_that_is_on() {
        let child = Element { code_animation: Some(grows(false)), ..element(Some(0), [10.0, 0.0], [-20.0, 0.0]) };
        let mut board = board(vec![element(None, [0.0; 2], [100.0, 50.0]), child]);
        board.step(HALF);
        board.play(1);
        assert_eq!(board.scale_of(1).x, 0.5);
        board.end_of_frame();
        assert_eq!(board.scale_of(1).x, 1.0);
    }

    #[test]
    fn what_comes_on_in_a_step_grows_by_the_seconds_of_the_step_first() {
        let child = element(Some(0), [10.0, 0.0], [-20.0, 0.0]);
        let child = Element { code_animation: Some(grows(true)), is_active: false, ..child };
        let mut board = board(vec![element(None, [0.0; 2], [100.0, 50.0]), child]);
        board.step(HALF);
        board.show_since(1, 0.125);
        assert_eq!(board.scale_of(1).x, 0.125);
        board.step(Frame { unscaled_seconds: 0.25, ..HALF });
        assert_eq!(board.scale_of(1).x, 0.125);
        board.end_of_frame();
        assert_eq!(board.scale_of(1).x, 0.375);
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
    fn the_menu_hangs_where_the_game_has_it() {
        let management = Above { position: [0.0; 3], rotation: [0.0, -1.490_116_1e-8, 0.0, 1.0], scale: [1.0; 3] };
        let screen = Screen {
            elements: vec![element(None, [0.0; 2], [1.0, 1.0])],
            above: vec![management],
            scroll_views: vec![],
        };
        let mut board = Board::with(screen, &[], HashMap::new());
        board.fill_the_view(16.0 / 9.0);
        let size = 0x3c97_b426;
        let in_the_game =
            [size, 0, 0x3017_b426, 0, size, 0, 0xb017_b426, 0, size, 0x3323_d70a, 0, 0xbfa3_d70a].map(f32::from_bits);
        assert_eq!(board.lay_alone(0).world.to_cols_array(), in_the_game);
    }

    #[test]
    fn letters_with_a_matrix_of_their_own_keep_their_corners() {
        let text = Element {
            label: Some(label("A")),
            picture: None,
            has_its_own_matrix: true,
            rotation: [0.0, FRAC_1_SQRT_2, 0.0, FRAC_1_SQRT_2],
            ..element(None, [0.3, 0.7], [100.0, 100.0])
        };
        let in_points = lay(&font(), &label("A"), [Vec2::splat(-50.0), Vec2::splat(50.0)]).letters;
        let board = Board::with(Screen { elements: vec![text], ..Screen::default() }, &[font()], HashMap::new());
        let corners = board.sheets(None)[0].quads[0].map(|(at, _)| at);
        assert_eq!(corners, in_points[0].map(|corner| corner.at.extend(0.0)));
    }

    #[test]
    fn a_loose_sign_stands_and_turns_as_its_body_does() {
        let mut board = board(vec![element(None, [0.0; 2], [1.0, 1.0]), element(Some(0), [3.0, 4.0], [1.0, 1.0])]);
        let body = Local {
            position: math::vec3(0.1, -2.3, 0.7),
            rotation: math::Quat { x: 0.0, y: FRAC_1_SQRT_2, z: 0.0, w: FRAC_1_SQRT_2 },
            scale: math::vec3(1.0, 1.0, 1.0),
        };
        board.place(1, body);
        assert_eq!(board.lay_alone(1).world, Branch::default().holding(body).world_from_local());
    }

    #[test]
    fn a_tinted_color_is_cut_to_a_byte_and_then_rounded() {
        let byte = |byte: u8| f32::from(byte) / 255.0;
        assert_eq!(tinted([0.2353, 0.2353, 1.5, 0.5], [0.5, 0.48, 1.0, 1.0]), [30, 29, 255, 127].map(byte));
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
        let mask = Element { mask: Some(Mask::default()), picture: None, ..element(Some(0), [0.0; 2], [-1.0, 0.0]) };
        let child = Element { button: Some(button(2)), ..element(Some(1), [0.0; 2], [1.0, 0.0]) };
        let mut board = board(vec![element(None, [0.0; 2], [2.0, 2.0]), mask, child]);
        let under = |board: &Board, x: f32| board.raycast(Vec2::new(x, 50.0), Mat4::IDENTITY, [100, 100]);
        board.sheets(Some(Mat4::IDENTITY));
        assert_eq!((under(&board, 10.0), under(&board, 50.0), under(&board, 50.0)), (Some(0), Some(2), Some(2)));
        board.show(2, false);
        assert_eq!(under(&board, 50.0), Some(1));
    }
}
