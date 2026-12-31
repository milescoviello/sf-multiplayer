use sf_physics::math::{Vec3, vec3};

use crate::touch_controls::{Color, Gizmos, change, colors_are_the_same};
use crate::utility::{mathf_min, move_color_towards};
use crate::{Place, Touch, TouchUnitType, TouchView, Vector2, round_vector};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    pub id: u32,
    pub width: f32,
    pub height: f32,
    pub bounds: Vector2,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TouchSpriteShape {
    #[default]
    Oval,
    Rectangle,
}

#[derive(Clone, Debug)]
pub struct SpriteObject {
    pub name: &'static str,
    pub local_position: Vec3,
    pub local_scale: Vec3,
    pub layer: i32,
    pub sprite: Option<Sprite>,
    pub sorting_order: i32,
    pub color: Color,
    is_destroyed: bool,
}

#[derive(Clone, Debug)]
pub struct TouchSprite {
    idle_sprite: Option<Sprite>,
    busy_sprite: Option<Sprite>,
    idle_color: Color,
    busy_color: Color,
    shape: TouchSpriteShape,
    size_unit_type: TouchUnitType,
    size: Vector2,
    pub lock_aspect_ratio: bool,
    world_size: Vector2,
    sprite_object: Option<SpriteObject>,
    forgotten_objects: Vec<SpriteObject>,
    state: bool,
    pub dirty: bool,
    pub ready: bool,
}

impl Default for TouchSprite {
    fn default() -> Self {
        Self::with_size(10.0)
    }
}

fn is(a: Option<Sprite>, b: Option<Sprite>) -> bool {
    a.map(|sprite| sprite.id) == b.map(|sprite| sprite.id)
}

fn share_of(factors: [f32; 2], divisor: f32) -> f32 {
    (f64::from(factors[0]) * f64::from(factors[1]) / f64::from(divisor)) as f32
}

impl TouchSprite {
    pub fn with_size(size: f32) -> Self {
        Self {
            idle_sprite: None,
            busy_sprite: None,
            idle_color: [1.0, 1.0, 1.0, 0.5],
            busy_color: [1.0; 4],
            shape: TouchSpriteShape::Oval,
            size_unit_type: TouchUnitType::Percent,
            size: Vector2 { x: size, y: size },
            lock_aspect_ratio: true,
            world_size: Vector2::ZERO,
            sprite_object: None,
            forgotten_objects: vec![],
            state: false,
            dirty: false,
            ready: false,
        }
    }

    pub fn state(&self) -> bool {
        self.state
    }

    pub fn set_state(&mut self, value: bool) {
        change(&mut self.state, value, |a, b| a == b, &mut self.dirty);
    }

    pub fn busy_sprite(&self) -> Option<Sprite> {
        self.busy_sprite
    }

    pub fn set_busy_sprite(&mut self, value: Option<Sprite>) {
        change(&mut self.busy_sprite, value, is, &mut self.dirty);
    }

    pub fn idle_sprite(&self) -> Option<Sprite> {
        self.idle_sprite
    }

    pub fn set_idle_sprite(&mut self, value: Option<Sprite>) {
        change(&mut self.idle_sprite, value, is, &mut self.dirty);
    }

    pub fn set_sprite(&mut self, value: Option<Sprite>) {
        self.set_idle_sprite(value);
        self.set_busy_sprite(value);
    }

    pub fn busy_color(&self) -> Color {
        self.busy_color
    }

    pub fn set_busy_color(&mut self, value: Color) {
        change(&mut self.busy_color, value, colors_are_the_same, &mut self.dirty);
    }

    pub fn idle_color(&self) -> Color {
        self.idle_color
    }

    pub fn set_idle_color(&mut self, value: Color) {
        change(&mut self.idle_color, value, colors_are_the_same, &mut self.dirty);
    }

    pub fn shape(&self) -> TouchSpriteShape {
        self.shape
    }

    pub fn set_shape(&mut self, value: TouchSpriteShape) {
        change(&mut self.shape, value, |a, b| a == b, &mut self.dirty);
    }

    pub fn size_unit_type(&self) -> TouchUnitType {
        self.size_unit_type
    }

    pub fn set_size_unit_type(&mut self, value: TouchUnitType) {
        change(&mut self.size_unit_type, value, |a, b| a == b, &mut self.dirty);
    }

    pub fn size(&self) -> Vector2 {
        self.size
    }

    pub fn set_size(&mut self, value: Vector2) {
        change(&mut self.size, value, Vector2::is_the_same_as, &mut self.dirty);
    }

    pub fn world_size(&self) -> Vector2 {
        self.world_size
    }

    pub fn position(&self, parent: &Place) -> Vec3 {
        self.sprite_object.as_ref().map_or(Vec3::ZERO, |object| parent.position + object.local_position)
    }

    pub fn set_position(&mut self, value: Vec3, parent: &Place) {
        if let Some(object) = &mut self.sprite_object {
            object.local_position = value - parent.position;
        }
    }

    pub fn sprite_objects(&self) -> impl Iterator<Item = &SpriteObject> {
        self.forgotten_objects.iter().chain(&self.sprite_object)
    }

    pub fn create(&mut self, game_object_name: &'static str, parent: &Place, sorting_order: i32) {
        let made = SpriteObject {
            name: game_object_name,
            local_position: Vec3::ZERO,
            local_scale: vec3(1.0, 1.0, 1.0),
            layer: parent.layer,
            sprite: self.idle_sprite,
            sorting_order,
            color: self.idle_color,
            is_destroyed: false,
        };
        self.forgotten_objects.extend(self.sprite_object.replace(made));
        self.ready = true;
    }

    pub fn delete(&mut self) {
        self.ready = false;
        if let Some(object) = &mut self.sprite_object {
            object.is_destroyed = true;
        }
    }

    pub(super) fn end_the_frame(&mut self) {
        self.sprite_object.take_if(|object| object.is_destroyed);
        self.forgotten_objects.retain(|object| !object.is_destroyed);
    }

    pub fn update(&mut self, force_update: bool, view: &TouchView) {
        if self.dirty || force_update {
            let shown = if self.state { self.busy_sprite } else { self.idle_sprite };
            if let Some(object) = &mut self.sprite_object {
                object.sprite = shown;
            }
            match self.size_unit_type {
                TouchUnitType::Pixels => {
                    let size = round_vector(self.size);
                    self.scale_sprite_in_pixels(size, view);
                    self.world_size = size.times(view.pixel_to_world());
                }
                TouchUnitType::Percent => {
                    self.scale_sprite_in_percent(self.size, view);
                    self.world_size = if self.lock_aspect_ratio {
                        self.size.times(view.percent_to_world())
                    } else {
                        self.size.scaled(view.view_size().into())
                    };
                }
            }
            self.dirty = false;
        }
        let color = if self.state { self.busy_color } else { self.idle_color };
        if let Some(object) = &mut self.sprite_object
            && !colors_are_the_same(object.color, color)
        {
            object.color = move_color_towards(object.color, color, 5.0 * view.delta_time);
        }
    }

    fn scale_sprite_in_pixels(&mut self, size: Vector2, view: &TouchView) {
        let Some(SpriteObject { sprite: Some(sprite), local_scale, .. }) = &mut self.sprite_object else { return };
        let pixels_per_unit = sprite.width / sprite.bounds.x;
        let scale = view.pixel_to_world() * pixels_per_unit;
        *local_scale = vec3(share_of([scale, size.x], sprite.width), share_of([scale, size.y], sprite.height), 0.0);
    }

    fn scale_sprite_in_percent(&mut self, size: Vector2, view: &TouchView) {
        let Some(SpriteObject { sprite: Some(sprite), local_scale, .. }) = &mut self.sprite_object else { return };
        let mut whole = Vector2::from(view.view_size());
        if self.lock_aspect_ratio {
            let least = mathf_min(whole.x, whole.y);
            whole = Vector2 { x: least, y: least };
        }
        let Vector2 { x, y } = sprite.bounds;
        *local_scale = vec3(share_of([whole.x, size.x], x), share_of([whole.y, size.y], y), 0.0);
    }

    pub fn contains(&self, test_world_point: Vector2, parent: &Place) -> bool {
        let position = Vector2::from(self.position(parent));
        match self.shape {
            TouchSpriteShape::Oval => {
                let share = |test: f32, position: f32, size: f32| {
                    ((f64::from(test) - f64::from(position)) / f64::from(size)) as f32
                };
                let x = share(test_world_point.x, position.x, self.world_size.x);
                let y = share(test_world_point.y, position.y, self.world_size.y);
                Vector2 { x, y }.sqr_magnitude() < 0.25
            }
            TouchSpriteShape::Rectangle => {
                let away = test_world_point.minus(position);
                away.x.abs() * 2.0 <= self.world_size.x && away.y.abs() * 2.0 <= self.world_size.y
            }
        }
    }

    pub fn contains_touch(&self, touch: &Touch, parent: &Place, view: &TouchView) -> bool {
        self.contains(view.screen_to_world_point(touch.position).into(), parent)
    }

    pub fn draw_gizmos(&self, position: Vec3, color: Color, gizmos: &mut Gizmos) {
        gizmos.color = color;
        match self.shape {
            TouchSpriteShape::Oval => gizmos.draw_oval_gizmo(position.into(), self.world_size),
            TouchSpriteShape::Rectangle => gizmos.draw_rect_gizmo_around(position.into(), self.world_size),
        }
    }
}
