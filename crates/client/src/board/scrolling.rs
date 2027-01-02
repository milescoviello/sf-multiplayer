use glam::{Affine3A, Vec2, Vec3};
use sf_level_editor::scene::Ray;
use sf_maps::draw::{Frame, ScrollView, Scrollbar};
use sf_physics::math::{self, Transform, vec3};
use sf_physics::script::{clamp, dot, lerp, turn_vector};

use super::rect_transform::are_alike;
use super::{Board, Branch};

const ACROSS: usize = 0;
const DOWN: usize = 1;
const NEARLY_NOTHING: f32 = 0.01;

#[derive(Clone, Copy, Debug, Default)]
struct Bounds {
    center: Vec2,
    extents: Vec2,
}

#[derive(Clone, Debug)]
struct Bar {
    settings: Scrollbar,
    value: f32,
    size: f32,
    offset: Vec2,
    is_pointer_down_and_not_dragging: bool,
}

#[derive(Clone, Debug)]
pub(super) struct Scrolling {
    settings: ScrollView,
    bars: [Bar; 2],
    view: Bounds,
    content: Bounds,
    velocity: Vec2,
    is_dragging: bool,
    pointer_start: Vec2,
    content_start: Vec2,
    before: (Bounds, Bounds, Vec2),
    has_rebuilt_its_layout: bool,
}

/// Mono works out a whole expression in 64 bits and rounds it only where it is stored.
fn rounded(value: f64) -> f32 {
    value as f32
}

fn is_elsewhere(a: Vec2, b: Vec2) -> bool {
    const SQUARE_OF_NOTHING: f32 = 9.999_999_4e-11;
    let [x, y] = (a - b).to_array().map(f64::from);
    rounded(x * x + y * y) >= SQUARE_OF_NOTHING
}

impl Bounds {
    fn differs_from(&self, other: &Self) -> bool {
        is_elsewhere(self.center, other.center) || is_elsewhere(self.extents, other.extents)
    }

    fn of([low, size]: [Vec2; 2]) -> Self {
        Self { center: low + size / 2.0, extents: size * 0.5 }
    }

    fn around(corners: [Vec3; 4], local_from_world: Affine3A) -> Self {
        let [x, y, z] = local_from_world.matrix3.to_cols_array_2d();
        let along = |axis: usize, at: Vec3| {
            let parts = [(x, at.x), (y, at.y), (z, at.z)].map(|(side, by)| f64::from(side[axis]) * f64::from(by));
            rounded(parts.iter().sum::<f64>() + f64::from(local_from_world.translation[axis]))
        };
        let corners = corners.map(|corner| Vec2::new(along(ACROSS, corner), along(DOWN, corner)));
        let low = corners.into_iter().fold(Vec2::MAX, Vec2::min);
        let high = corners.into_iter().fold(Vec2::MIN, Vec2::max);
        let extents = (high - low) * 0.5;
        Self { center: low + extents, extents }
    }

    fn min(&self) -> Vec2 {
        self.center - self.extents
    }

    fn max(&self) -> Vec2 {
        self.center + self.extents
    }

    fn size(&self) -> Vec2 {
        self.extents * 2.0
    }
}

fn smooth_damp(current: f32, target: f32, velocity: &mut f32, smooth_time: f32, delta_time: f32) -> f32 {
    let pull = 2.0 / smooth_time.max(0.0001);
    let x = f64::from(pull * delta_time);
    let [a, b] = [0.48_f32, 0.235].map(f64::from);
    let kept = f64::from(rounded(1.0 / (1.0 + x + a * x * x + b * x * x * x)));
    let away = f64::from(current - target);
    let target_now = f64::from(rounded(f64::from(current) - away));
    let pull = f64::from(pull);
    let moved = f64::from(rounded((f64::from(*velocity) + pull * away) * f64::from(delta_time)));
    *velocity = rounded((f64::from(*velocity) - pull * moved) * kept);
    let found = rounded(target_now + (away + moved) * kept);
    if (target - current > 0.0) == (found > target) {
        *velocity = 0.0;
        return target;
    }
    found
}

fn rubber_delta(over_stretching: f32, view_size: f32) -> f32 {
    let [over, size, share] = [over_stretching.abs(), view_size, 0.55].map(f64::from);
    rounded((1.0 - 1.0 / (over * share / size + 1.0)) * size * f64::from(over_stretching.signum()))
}

impl Board {
    fn rect_of(&self, element: usize) -> [Vec2; 2] {
        self.lay_alone(element).rect
    }

    fn set_anchors(&mut self, element: usize, anchors: [Vec2; 2]) {
        let Some(frame) = &mut self.screen.elements[element].frame else { return };
        let [before, now] = [frame.anchors.map(Vec2::from), anchors];
        if !(are_alike(before[0], now[0]) && are_alike(before[1], now[1])) {
            frame.anchors = anchors.map(|own| own.to_array());
            self.work_out_from_the_anchors(element, true);
        }
    }

    fn set_place(&mut self, element: usize, anchored: Vec2, size: Vec2) {
        let rect = &mut self.states[element].rect;
        let has_grown = !are_alike(rect.size, size);
        if has_grown || !are_alike(rect.anchored, anchored) {
            (rect.anchored, rect.size) = (anchored, size);
            self.work_out_from_the_anchors(element, has_grown);
        }
    }

    fn work_out_from_the_anchors(&mut self, element: usize, has_grown: bool) {
        self.changes += 1;
        self.places_of_the_file[element] = None;
        let mut grown = if has_grown { vec![element] } else { vec![] };
        while let Some(around) = grown.pop() {
            for (below, own) in self.screen.elements.iter().enumerate().filter(|(_, own)| own.parent == Some(around)) {
                self.places_of_the_file[below] = None;
                let grows_along = |frame: &Frame| !are_alike(frame.anchors[0].into(), frame.anchors[1].into());
                grown.extend(own.frame.filter(grows_along).map(|_| below));
            }
        }
    }

    pub(super) fn local_point(&self, element: usize, mouse: Ray) -> Vec2 {
        let branch = self.lay_alone(element).branch;
        let math::Vec3 { x, y, .. } = branch.inverse_point(Self::world_point(&branch, mouse));
        Vec2::new(x, y)
    }

    pub(super) fn world_point(branch: &Branch, mouse: Ray) -> math::Vec3 {
        let Transform { position, rotation } = branch.place();
        let toward_the_eye = turn_vector(rotation, vec3(0.0, 0.0, -1.0));
        let distance = -dot(toward_the_eye, position);
        let away = rounded(-f64::from(dot(mouse.origin, toward_the_eye)) - f64::from(distance));
        mouse.origin + mouse.direction * (away / dot(mouse.direction, toward_the_eye))
    }

    fn with_the_scrolling(&mut self, mut act: impl FnMut(&mut Scrolling, &mut Self)) {
        let mut all = std::mem::take(&mut self.scrolling);
        for own in &mut all {
            act(own, self);
        }
        self.scrolling = all;
    }

    pub(super) fn late_update_the_scrolling(&mut self, unscaled_seconds: f32) {
        self.with_the_scrolling(|own, board| {
            if board.is_seen(own.settings.element) {
                own.late_update(board, unscaled_seconds);
            }
        });
    }

    pub fn is_a_scroll_view(&self, element: usize) -> bool {
        self.screen.scroll_views.iter().any(|own| own.element == element)
    }

    pub fn is_a_scrollbar(&self, element: usize) -> bool {
        self.screen.scroll_views.iter().flat_map(|own| &own.bars).any(|own| own.element == element)
    }

    fn scroll_in(&mut self, element: usize, mut act: impl FnMut(&mut Scrolling, &mut Self)) {
        self.with_the_scrolling(|own, board| {
            if own.settings.element == element {
                act(own, board);
            }
        });
    }

    fn slide_the_bar(&mut self, element: usize, mut act: impl FnMut(&mut Scrolling, usize, &mut Self)) {
        self.with_the_scrolling(|own, board| {
            if let Some(axis) = own.bars.iter().position(|bar| bar.settings.element == element) {
                act(own, axis, board);
            }
        });
    }

    pub fn scroll(&mut self, view: usize, delta: Vec2) {
        self.scroll_in(view, |own, board| own.on_scroll(board, delta));
    }

    pub fn stop_scrolling(&mut self, view: usize) {
        self.scroll_in(view, |own, _| own.velocity = Vec2::ZERO);
    }

    pub fn begin_to_drag(&mut self, element: usize, mouse: Ray) {
        self.scroll_in(element, |own, board| own.on_begin_drag(board, mouse));
        self.slide_the_bar(element, |own, axis, board| own.bars[axis].on_begin_drag(board, mouse));
    }

    pub fn drag(&mut self, element: usize, mouse: Ray) {
        self.scroll_in(element, |own, board| own.on_drag(board, mouse));
        self.slide_the_bar(element, |own, axis, board| own.drag_the_bar(axis, board, mouse));
    }

    pub fn end_the_drag(&mut self, view: usize) {
        self.scroll_in(view, |own, _| own.is_dragging = false);
    }

    pub fn press_the_bar(&mut self, element: usize, is_down: bool) {
        self.slide_the_bar(element, |own, axis, _| own.bars[axis].is_pointer_down_and_not_dragging = is_down);
    }

    pub fn repeat_the_clicks_on_bars(&mut self, mouse: Ray) {
        self.with_the_scrolling(|own, board| (0..2).for_each(|axis| own.repeat_the_click(axis, board, mouse)));
    }
}

impl Bar {
    fn update_visuals(&self, board: &mut Board) {
        let axis = self.settings.axis;
        let (mut from, mut to) = (Vec2::ZERO, Vec2::ONE);
        let size = f64::from(self.size);
        let before = f64::from(rounded(f64::from(self.value) * (1.0 - size)));
        let (first, last) =
            if self.settings.is_reversed { (1.0 - before - size, 1.0 - before) } else { (before, before + size) };
        (from[axis], to[axis]) = (rounded(first), rounded(last));
        board.set_anchors(self.settings.handle, [from, to]);
    }

    fn set_size(&mut self, size: f32, board: &mut Board) {
        let size = clamp(size, 0.0, 1.0);
        if std::mem::replace(&mut self.size, size).to_bits() != size.to_bits() {
            self.update_visuals(board);
        }
    }

    fn container(&self, board: &Board) -> usize {
        board.screen.elements[self.settings.handle].parent.unwrap_or_default()
    }

    fn holds(&self, board: &Board, mouse: Ray) -> Option<Vec2> {
        let [low, high] = board.rect_of(self.settings.handle);
        let at = board.local_point(self.settings.handle, mouse);
        (at.cmpge(low).all() && at.cmplt(high).all()).then(|| at - (low + high) * 0.5)
    }

    fn on_begin_drag(&mut self, board: &Board, mouse: Ray) {
        self.is_pointer_down_and_not_dragging = false;
        self.offset = self.holds(board, mouse).unwrap_or_default();
    }

    fn dragged_to(&self, board: &Board, mouse: Ray) -> Option<f32> {
        let (container, axis) = (self.container(board), self.settings.axis);
        let [low, high] = board.rect_of(container);
        let [handle_low, handle_high] = board.rect_of(self.settings.handle);
        let at = board.local_point(container, mouse) - self.offset - low;
        let corner = at - (handle_high - handle_low - board.states[self.settings.handle].rect.size) * 0.5;
        let room = rounded(f64::from(high[axis] - low[axis]) * (1.0 - f64::from(self.size)));
        let share = (room > 0.0).then(|| f64::from(corner[axis]) / f64::from(room))?;
        Some(rounded(if self.settings.is_reversed { 1.0 - share } else { share }))
    }
}

impl Scrolling {
    pub fn new(settings: ScrollView) -> Self {
        Self {
            settings,
            bars: settings.bars.map(|settings| Bar {
                settings,
                value: settings.value,
                size: settings.size,
                offset: Vec2::ZERO,
                is_pointer_down_and_not_dragging: false,
            }),
            view: Bounds::default(),
            content: Bounds::default(),
            velocity: Vec2::ZERO,
            is_dragging: false,
            pointer_start: Vec2::ZERO,
            content_start: Vec2::ZERO,
            before: Default::default(),
            has_rebuilt_its_layout: false,
        }
    }

    pub fn go_on_with(&self, settings: ScrollView) -> Self {
        let mut own = Self { settings, has_rebuilt_its_layout: false, ..self.clone() };
        for (bar, settings) in own.bars.iter_mut().zip(settings.bars) {
            bar.settings = settings;
        }
        own
    }

    pub fn element(&self) -> usize {
        self.settings.element
    }

    pub fn settings(&self) -> ScrollView {
        self.settings
    }

    fn bounds(&self, board: &Board) -> [Bounds; 2] {
        let (view, content) = (board.lay_alone(self.settings.viewport), board.lay_alone(self.settings.content));
        let corners = content.corners_by_the_transform();
        [Bounds::of(view.low_and_size()), Bounds::around(corners, view.branch.local_from_world())]
    }

    fn pivot(&self, board: &Board) -> Vec2 {
        board.screen.elements[self.settings.content].frame.unwrap_or_default().pivot.into()
    }

    fn update_bounds(&mut self, board: &Board) {
        let [view, content] = self.bounds(board);
        let (mut size, mut center, pivot) = (content.size(), content.center, self.pivot(board));
        for axis in [ACROSS, DOWN] {
            let room = view.size()[axis] - size[axis];
            if room > 0.0 {
                center[axis] = rounded(f64::from(center[axis]) - f64::from(room) * (f64::from(pivot[axis]) - 0.5));
                size[axis] = view.size()[axis];
            }
        }
        (self.view, self.content) = (view, Bounds { center, extents: size * 0.5 });
    }

    fn needs_a_bar(&self, axis: usize) -> bool {
        self.content.size()[axis] > self.view.size()[axis] + NEARLY_NOTHING
    }

    fn rebuild_the_layout(&mut self, board: &mut Board) {
        let ScrollView { viewport, spacing, .. } = self.settings;
        let room_for = |axis: usize| {
            let [low, high] = board.rect_of(self.settings.bars[axis].element);
            -((high - low)[1 - axis] + spacing[axis])
        };
        let (height_of_the_horizontal, width_of_the_vertical) = (room_for(ACROSS), room_for(DOWN));
        board.set_anchors(viewport, [Vec2::ZERO, Vec2::ONE]);
        let mut size = Vec2::ZERO;
        board.set_place(viewport, Vec2::ZERO, size);
        [self.view, self.content] = self.bounds(board);
        if self.needs_a_bar(DOWN) {
            size.x = width_of_the_vertical;
            board.set_place(viewport, Vec2::ZERO, size);
            [self.view, self.content] = self.bounds(board);
        }
        if self.needs_a_bar(ACROSS) {
            size.y = height_of_the_horizontal;
            board.set_place(viewport, Vec2::ZERO, size);
            [self.view, self.content] = self.bounds(board);
        }
        if self.needs_a_bar(DOWN) && size.x == 0.0 && size.y < 0.0 {
            size.x = width_of_the_vertical;
            board.set_place(viewport, Vec2::ZERO, size);
        }
        let beside = [(ACROSS, self.needs_a_bar(DOWN), size.x), (DOWN, self.needs_a_bar(ACROSS), size.y)];
        for (axis, is_shorter, shorter) in beside {
            self.stretch_the_bar(axis, if is_shorter { shorter } else { 0.0 }, board);
        }
        self.update_bounds(board);
        self.update_scrollbars(Vec2::ZERO, board);
        self.before = (self.view, self.content, self.content_at(board));
        self.has_rebuilt_its_layout = true;
    }

    fn stretch_the_bar(&self, axis: usize, shorter: f32, board: &mut Board) {
        let bar = self.settings.bars[axis].element;
        let [mut from, mut to] = board.screen.elements[bar].frame.unwrap_or_default().anchors.map(Vec2::from);
        (from[axis], to[axis]) = (0.0, 1.0);
        board.set_anchors(bar, [from, to]);
        let (mut anchored, mut size) = (board.states[bar].rect.anchored, board.states[bar].rect.size);
        (anchored[axis], size[axis]) = (0.0, shorter);
        board.set_place(bar, anchored, size);
    }

    fn content_at(&self, board: &Board) -> Vec2 {
        board.states[self.settings.content].rect.anchored
    }

    fn put_the_content(&mut self, at: Vec2, board: &mut Board) {
        if is_elsewhere(at, self.content_at(board)) {
            let size = board.states[self.settings.content].rect.size;
            board.set_place(self.settings.content, at, size);
            self.update_bounds(board);
        }
    }

    fn offset(&self, delta: Vec2) -> Vec2 {
        let (low, high) = (self.content.min() + delta, self.content.max() + delta);
        let (view_low, view_high) = (self.view.min(), self.view.max());
        let across = if low.x > view_low.x {
            view_low.x - low.x
        } else if high.x < view_high.x {
            view_high.x - high.x
        } else {
            0.0
        };
        let up = if high.y < view_high.y {
            view_high.y - high.y
        } else if low.y > view_low.y {
            view_low.y - low.y
        } else {
            0.0
        };
        Vec2::new(across, up)
    }

    fn normalized_position(&self, axis: usize) -> f32 {
        let (view, content) = (self.view, self.content);
        let hidden = content.size()[axis] - view.size()[axis];
        if hidden <= 0.0 {
            return f32::from(u8::from(view.min()[axis] > content.min()[axis]));
        }
        let before = f64::from(view.min()[axis]) - f64::from(content.min()[axis]);
        rounded(before / (f64::from(content.size()[axis]) - f64::from(view.size()[axis])))
    }

    fn set_normalized_position(&mut self, value: f32, axis: usize, board: &mut Board) {
        self.update_bounds(board);
        let hidden = self.content.size()[axis] - self.view.size()[axis];
        let low = rounded(f64::from(self.view.min()[axis]) - f64::from(value) * f64::from(hidden));
        let mut place = board.local_position(self.settings.content);
        let to = f64::from(place[axis]) + f64::from(low) - f64::from(self.content.min()[axis]);
        if (place[axis] - rounded(to)).abs() > NEARLY_NOTHING {
            place[axis] = rounded(to);
            board.set_local_position(self.settings.content, place);
            self.velocity[axis] = 0.0;
            self.update_bounds(board);
        }
    }

    fn set_the_bar(&mut self, axis: usize, value: f32, board: &mut Board) {
        let value = clamp(value, 0.0, 1.0);
        if std::mem::replace(&mut self.bars[axis].value, value).to_bits() != value.to_bits() {
            self.bars[axis].update_visuals(board);
            self.set_normalized_position(value, axis, board);
        }
    }

    fn update_scrollbars(&mut self, offset: Vec2, board: &mut Board) {
        for axis in [ACROSS, DOWN] {
            let whole = self.content.size()[axis];
            let seen = f64::from(self.view.size()[axis]) - f64::from(offset[axis].abs());
            let shown = if whole > 0.0 { rounded(seen / f64::from(whole)) } else { 1.0 };
            self.bars[axis].set_size(shown, board);
            self.set_the_bar(axis, self.normalized_position(axis), board);
        }
    }

    fn late_update(&mut self, board: &mut Board, unscaled_seconds: f32) {
        if !self.has_rebuilt_its_layout {
            self.rebuild_the_layout(board);
        }
        for axis in [DOWN, ACROSS] {
            board.show(self.settings.bars[axis].element, self.needs_a_bar(axis));
        }
        self.update_bounds(board);
        let offset = self.offset(Vec2::ZERO);
        let moves = |by: Vec2| is_elsewhere(by, Vec2::ZERO);
        if !self.is_dragging && (moves(offset) || moves(self.velocity)) {
            let at = self.slid_on(self.content_at(board), offset, unscaled_seconds);
            if moves(self.velocity) {
                self.put_the_content(at, board);
            }
        }
        if self.is_dragging {
            let now = (self.content_at(board) - self.before.2) / unscaled_seconds;
            let share = clamp(unscaled_seconds * 10.0, 0.0, 1.0);
            self.velocity = Vec2::new(lerp(self.velocity.x, now.x, share), lerp(self.velocity.y, now.y, share));
        }
        let (view, content, at) = self.before;
        let has_grown = self.view.differs_from(&view) || self.content.differs_from(&content);
        if has_grown || is_elsewhere(self.content_at(board), at) {
            self.update_scrollbars(offset, board);
            self.before = (self.view, self.content, self.content_at(board));
        }
    }

    fn slid_on(&mut self, mut at: Vec2, offset: Vec2, unscaled_seconds: f32) -> Vec2 {
        const SLOWEST: f32 = 1.0;
        for axis in [ACROSS, DOWN] {
            let velocity = &mut self.velocity[axis];
            if offset[axis] == 0.0 {
                let kept = f64::from(self.settings.deceleration_rate).powf(unscaled_seconds.into());
                *velocity *= rounded(kept);
            } else {
                let target = at[axis] + offset[axis];
                at[axis] = smooth_damp(at[axis], target, velocity, self.settings.elasticity, unscaled_seconds);
            }
            if velocity.abs() < SLOWEST {
                *velocity = 0.0;
            }
            if offset[axis] == 0.0 {
                at[axis] = rounded(f64::from(at[axis]) + f64::from(*velocity) * f64::from(unscaled_seconds));
            }
        }
        at
    }

    fn on_scroll(&mut self, board: &mut Board, delta: Vec2) {
        self.update_bounds(board);
        let by = Vec2::new(delta.x, -delta.y) * self.settings.sensitivity;
        self.put_the_content(self.content_at(board) + by, board);
        self.update_bounds(board);
    }

    fn on_begin_drag(&mut self, board: &Board, mouse: Ray) {
        self.update_bounds(board);
        self.pointer_start = board.local_point(self.settings.viewport, mouse);
        (self.content_start, self.is_dragging) = (self.content_at(board), true);
    }

    fn on_drag(&mut self, board: &mut Board, mouse: Ray) {
        let point = board.local_point(self.settings.viewport, mouse);
        self.update_bounds(board);
        let mut at = self.content_start + (point - self.pointer_start);
        let offset = self.offset(at - self.content_at(board));
        at += offset;
        for axis in [ACROSS, DOWN] {
            if offset[axis] != 0.0 {
                at[axis] -= rubber_delta(offset[axis], self.view.size()[axis]);
            }
        }
        self.put_the_content(at, board);
    }

    fn drag_the_bar(&mut self, axis: usize, board: &mut Board, mouse: Ray) {
        if let Some(value) = self.bars[axis].dragged_to(board, mouse) {
            self.set_the_bar(axis, value, board);
        }
    }

    fn repeat_the_click(&mut self, axis: usize, board: &mut Board, mouse: Ray) {
        let bar = &self.bars[axis];
        if !bar.is_pointer_down_and_not_dragging || bar.holds(board, mouse).is_some() {
            return;
        }
        let beside = board.local_point(bar.settings.handle, mouse)[bar.settings.axis];
        let by = if beside < 0.0 { -bar.size } else { bar.size };
        self.set_the_bar(axis, bar.value + by, board);
    }
}

#[cfg(test)]
mod tests;
