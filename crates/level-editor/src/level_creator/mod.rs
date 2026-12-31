mod brush;
mod dragging;
mod moving;
mod placing;
mod snapping;

use sf_incontrol::KeyCode;
use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::unity::from_euler_degrees;

use crate::action::Action;
use crate::editor_tools_ui::EditorToolsUI;
use crate::error::EditorError;
use crate::frame::{Frame, Managers};
use crate::input::Input;
use crate::interface_manager::InterfaceManager;
use crate::level_editor_input_manager::LevelEditorInputManager;
use crate::level_tools_handler::ToolState;
use crate::map_grid::MapGrid;
use crate::map_space::MapSpace;
use crate::scene::{Bounds, Hit, PropSpecialBehaviour, Scene, Thing};

pub use brush::calculate_center;
pub use moving::Moving;
pub use snapping::{Flat, SnapAxis, SnapCorner, SnapFace, SnapMask, SnapPosition, SnapType, Vector2Pair};

const SNAP_CONNECT_THRESHOLD: f32 = 0.5;
const SNAP_BREAK_THRESHOLD_SNAP: f32 = 1.0;
const SNAP_BREAK_THRESHOLD_GRID: f32 = 0.1;

type Done = Result<(), EditorError>;

#[derive(Clone, Debug)]
pub struct LevelCreator {
    drag_window: Thing,
    drag_window_mirror: Thing,
    spawn_points: Vec<Thing>,
    drag_ground_object: Option<Thing>,
    drag_ground_object_mirror: Option<Thing>,
    selected_game_object: Thing,
    brush_object: Option<Thing>,
    mirror_brush_object: Option<Thing>,
    brush_offset: Vec3,
    show_grid: bool,
    allow_drag_placed_objects: bool,
    map_grid: MapGrid,
    map_space: MapSpace,
    mouse_position: Vec3,
    inited: bool,
    on_drag: Vec<Action>,
    on_place: Vec<Action>,
    on_remove: Vec<Action>,
    on_toggle_changed: Vec<Action>,
    move_object_offset: Vec3,
    begin_drag_position: Vec3,
    end_drag_position: Vec3,
    is_dragging: bool,
    snap_faces: Vec<SnapFace>,
    snap_corners: Vec<SnapCorner>,
    snap_break_threshold: f32,
    current_snap_position: SnapPosition,
    is_snapping: bool,
    moving: Vec<Moving>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gizmo {
    Sphere { at: Vec3, radius: f32, color: GizmoColor },
    Line { from: Vec3, to: Vec3, color: GizmoColor },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GizmoColor {
    Red,
    Green,
    Blue,
}

fn living(thing: Option<Thing>, scene: &impl Scene) -> Option<Thing> {
    thing.filter(|thing| scene.exists(*thing))
}

fn in_the_map([x, y]: Flat) -> Vec3 {
    vec3(0.0, y, x)
}

fn moved(from: f32, size: f32, share: f32) -> f32 {
    (f64::from(from) + f64::from(size) / f64::from(share)) as f32
}

impl LevelCreator {
    pub fn awake(drag_window: Thing, scene: &mut impl Scene) -> Thing {
        let mirror = scene.copy(drag_window);
        scene.set_name(mirror, "DragWindowMirror");
        mirror
    }

    pub fn start(
        [drag_window, drag_window_mirror]: [Thing; 2],
        size_x: i32,
        map: Thing,
        frame: &mut Frame<'_, impl Scene, impl Input>,
    ) -> Result<Self, EditorError> {
        let (map_space, map_grid) = Self::init_editor_settings(size_x, frame.scene);
        let selected_game_object = frame.managers.resources.get_first_object();
        let mut own = Self {
            drag_window,
            drag_window_mirror,
            spawn_points: vec![],
            drag_ground_object: None,
            drag_ground_object_mirror: None,
            selected_game_object,
            brush_object: None,
            mirror_brush_object: None,
            brush_offset: Vec3::ZERO,
            show_grid: false,
            allow_drag_placed_objects: true,
            map_grid,
            map_space,
            mouse_position: Vec3::ZERO,
            inited: false,
            on_drag: vec![],
            on_place: vec![],
            on_remove: vec![],
            on_toggle_changed: vec![],
            move_object_offset: Vec3::ZERO,
            begin_drag_position: Vec3::ZERO,
            end_drag_position: Vec3::ZERO,
            is_dragging: false,
            snap_faces: vec![],
            snap_corners: vec![],
            snap_break_threshold: 1.0,
            current_snap_position: SnapPosition::new(Vec3::ZERO),
            is_snapping: false,
            moving: vec![],
        };
        own.init_actions(frame.managers);
        own.init_spawn_points(map, frame)?;
        own.make_new_brush(frame)?;
        own.generate_snap_corners_faces(frame);
        Ok(own)
    }

    fn init_editor_settings(size_x: i32, scene: &mut impl Scene) -> (MapSpace, MapGrid) {
        let bot_left = scene.viewport_to_world_point(Vec3::ZERO);
        let top_right = scene.viewport_to_world_point(vec3(1.0, 1.0, 0.0));
        let space = MapSpace::new(bot_left, top_right);
        (space, MapGrid::new(&space, size_x, scene))
    }

    fn init_spawn_points(&mut self, map: Thing, frame: &mut Frame<'_, impl Scene, impl Input>) -> Done {
        let find = |(index, name)| frame.scene.find_below(map, name).ok_or(EditorError::NoSpawnPoint(index));
        self.spawn_points = ["1", "2", "3", "4"].into_iter().enumerate().map(find).collect::<Result<_, _>>()?;
        frame.managers.levels.add_spawn_point_refs(self.spawn_points.clone());
        Ok(())
    }

    fn init_actions(&mut self, managers: &mut Managers) {
        managers.tools.clear_actions();
        managers.tools.add_on_mirror_action(Action::OnMirrorStateChanged);
        managers.tools.add_on_snap_action(Action::OnSnapStateChanged);
        managers.tools.add_on_tool_action(Action::OnToolChanged);
        managers.levels.add_on_cleared_action(Action::GenerateSnapCornersFaces);
        self.map_grid.add_on_snap_changed_action(Action::OnMapGridSnapChanged);
        managers.inputs.add_on_input_state_changed_action(Action::OnInputStateChanged);
    }

    pub fn destruct(&mut self, managers: &mut Managers) {
        self.inited = false;
        managers.tools.destruct();
        managers.inputs.destruct();
    }

    pub fn hear(&mut self, actions: Vec<Action>, frame: &mut Frame<'_, impl Scene, impl Input>) -> Done {
        for action in actions {
            match action {
                Action::GenerateSnapCornersFaces => self.generate_snap_corners_faces(frame),
                Action::OnMirrorStateChanged => self.on_mirror_state_changed(frame)?,
                Action::OnSnapStateChanged => self.on_snap_state_changed(frame)?,
                Action::OnMapGridSnapChanged => self.on_map_grid_snap_changed(frame)?,
                Action::OnInputStateChanged => {
                    let use_keyboard = frame.managers.inputs.can_use_keyboard();
                    self.on_input_state_changed(use_keyboard, frame)?;
                }
                other => (frame.outside)(other, frame.scene),
            }
        }
        Ok(())
    }

    pub fn get_grid_visibility(&self) -> bool {
        self.show_grid
    }

    pub fn show_grid(&mut self, show: bool, frame: &mut Frame<'_, impl Scene, impl Input>) -> Done {
        self.show_grid = show;
        let actions = self.map_grid.show_or_hide(show, frame.scene);
        self.hear(actions, frame)
    }

    pub fn init(&mut self) {
        self.inited = true;
    }

    pub fn add_on_drag_action(&mut self, action: Action) {
        self.on_drag.push(action);
    }

    pub fn add_on_place_action(&mut self, action: Action) {
        self.on_place.push(action);
    }

    pub fn add_on_remove_action(&mut self, action: Action) {
        self.on_remove.push(action);
    }

    pub fn add_on_toggle_changed_action(&mut self, action: Action) {
        self.on_toggle_changed.push(action);
    }

    pub fn update(&mut self, frame: &mut Frame<'_, impl Scene, impl Input>) -> Done {
        if !self.inited {
            return Ok(());
        }
        let uses_the_mouse = frame.managers.inputs.can_use_mouse() && !frame.managers.is_dialouge_panel_open;
        if uses_the_mouse && self.has_used_the_mouse(frame)? {
            return Ok(());
        }
        if frame.managers.inputs.can_use_keyboard() { self.check_for_tool_switch(frame) } else { Ok(()) }
    }

    fn has_used_the_mouse(&mut self, frame: &mut Frame<'_, impl Scene, impl Input>) -> Result<bool, EditorError> {
        self.update_mouse_position(frame)?;
        let tool = frame.managers.tools.current_tool_state();
        if tool == ToolState::Placing && self.has_turned_the_brush(frame)? {
            return Ok(true);
        }
        let clicks = frame.managers.inputs.did_click_place(frame.input);
        if clicks && (self.didhit_spawn_point(frame) || self.did_hit_placeable(frame)) {
            return Ok(true);
        }
        self.delete_object(frame)?;
        match frame.managers.tools.current_tool_state() {
            ToolState::Placing => self.place_object(frame)?,
            ToolState::Dragging => self.check_for_drag_input(frame)?,
            ToolState::WeaponPlacing => self.place_weapon(frame)?,
        }
        Ok(false)
    }

    fn has_turned_the_brush(&self, frame: &mut Frame<'_, impl Scene, impl Input>) -> Result<bool, EditorError> {
        let Some(degrees) = Self::wanted_turn(self.brush_object, frame)? else { return Ok(false) };
        let brush = living(self.brush_object, frame.scene).ok_or(EditorError::Gone("brush"))?;
        frame.scene.rotate(brush, degrees);
        Ok(true)
    }

    fn wanted_turn(
        of: Option<Thing>,
        frame: &mut Frame<'_, impl Scene, impl Input>,
    ) -> Result<Option<Vec3>, EditorError> {
        let inputs = &frame.managers.inputs;
        if inputs.did_press_rotate(frame.input) {
            return Ok(Some(vec3(90.0, 0.0, 0.0)));
        }
        if !inputs.did_press_flip(frame.input) {
            return Ok(None);
        }
        let of = living(of, frame.scene).ok_or(EditorError::Gone("brush"))?;
        let flips_around = Self::flips_around_the_up_axis(of, frame.scene);
        Ok(Some(if flips_around { vec3(0.0, 180.0, 0.0) } else { vec3(180.0, 0.0, 0.0) }))
    }

    fn flips_around_the_up_axis(of: Thing, scene: &mut impl Scene) -> bool {
        matches!(scene.special_behaviour(of), Some(PropSpecialBehaviour::FlipAroundYInsteadOfX))
    }

    fn on_input_state_changed(&mut self, use_keyboard: bool, frame: &mut Frame<'_, impl Scene, impl Input>) -> Done {
        frame.scene.info("Input state changed!");
        if use_keyboard {
            return Ok(());
        }
        let actions = self.map_grid.hide(frame.scene);
        self.hear(actions, frame)
    }

    fn check_for_tool_switch(&mut self, frame: &mut Frame<'_, impl Scene, impl Input>) -> Done {
        let input = frame.input;
        let shifts = input.key(KeyCode::LeftShift) || input.key(KeyCode::RightShift);
        if input.key_down(KeyCode::M) {
            if shifts {
                EditorToolsUI::toggle_mirror_rotation(self, frame)?;
            } else {
                EditorToolsUI::toggle_mirror(self, frame)?;
            }
        } else if input.key_down(KeyCode::S) {
            EditorToolsUI::toggle_snap(self, frame)?;
        } else if input.key_down(KeyCode::Escape) {
            self.delete_brush(frame.scene);
        }
        if input.key_down(KeyCode::I) {
            self.pipette_on_cursor(frame)?;
        }
        let controls = input.key(KeyCode::LeftControl);
        if controls && input.key_down(KeyCode::X) {
            self.show_grid = !self.show_grid;
        }
        if controls && input.key_down(KeyCode::D) {
            self.allow_drag_placed_objects = !self.allow_drag_placed_objects;
        }
        let actions = self.map_grid.show_or_hide(self.show_grid != input.key(KeyCode::X), frame.scene);
        self.hear(actions, frame)
    }

    fn on_map_grid_snap_changed(&mut self, frame: &mut Frame<'_, impl Scene, impl Input>) -> Done {
        if self.map_grid.using_grid(frame.scene) {
            self.snap_break_threshold = SNAP_BREAK_THRESHOLD_GRID;
        } else {
            self.end_snap(frame)?;
            self.snap_break_threshold = SNAP_BREAK_THRESHOLD_SNAP;
        }
        Ok(())
    }

    pub fn generate_snap_corners_faces(&mut self, frame: &mut Frame<'_, impl Scene, impl Input>) {
        self.snap_corners.clear();
        self.snap_faces.clear();
        for id in frame.managers.levels.placed_level_objects() {
            let own = frame.managers.levels.level_object(*id);
            if own.object_properties.generate_snap_faces {
                self.snap_to(own.visible_object, own.has_vegetation(), frame.scene);
            }
        }
    }

    fn snap_to(&mut self, thing: Thing, has_vegetation: bool, scene: &mut impl Scene) {
        if scene.bounds(thing).is_none() {
            scene.add_a_box_collider(thing);
        }
        let bounds = scene.bounds(thing).unwrap_or(Bounds::NOTHING);
        let [top_left, top_right, low_left, low_right] = corners_of(bounds.center, bounds.size());
        let mask = if has_vegetation { SnapMask::Corner } else { SnapMask::None };
        self.add_corners([top_left, top_right], mask);
        self.add_face([top_left, top_right], mask);
        self.add_corners([low_left, low_right], SnapMask::None);
        for face in [[top_left, low_left], [top_right, low_right], [low_left, low_right]] {
            self.add_face(face, SnapMask::None);
        }
        if has_vegetation {
            scene.info("Doing Corners For Drag...");
            let [left, right, ..] = corners_of(scene.position(thing), scene.lossy_scale(thing));
            self.add_corners([left, right], SnapMask::Drag);
            self.add_face([left, right], SnapMask::Drag);
        }
    }

    fn add_corners(&mut self, corners: [Flat; 2], mask: SnapMask) {
        self.snap_corners.extend(corners.map(|point| SnapCorner { point, mask }));
    }

    fn add_face(&mut self, [vec_a, vec_b]: [Flat; 2], mask: SnapMask) {
        self.snap_faces.push(SnapFace { face: Vector2Pair { vec_a, vec_b }, mask });
    }

    pub fn on_draw_gizmos(&self, is_playing: bool) -> Vec<Gizmo> {
        if !is_playing {
            return vec![];
        }
        let corner = |corner: &SnapCorner| Gizmo::Sphere {
            at: in_the_map(corner.point),
            radius: 0.5,
            color: match corner.mask {
                SnapMask::None => GizmoColor::Red,
                SnapMask::Drag => GizmoColor::Blue,
                SnapMask::Corner => GizmoColor::Green,
            },
        };
        let face = |SnapFace { face, .. }: &SnapFace| {
            let [from, to] = [face.vec_a, face.vec_b].map(in_the_map);
            Gizmo::Line { from, to, color: GizmoColor::Blue }
        };
        let snapped = Gizmo::Sphere { at: self.current_snap_position.point, radius: 1.0, color: GizmoColor::Green };
        let corners = self.snap_corners.iter().map(corner);
        corners.chain(self.snap_faces.iter().map(face)).chain(self.is_snapping.then_some(snapped)).collect()
    }

    fn cast_raycast_from_mouse(frame: &Frame<'_, impl Scene, impl Input>) -> Option<Hit> {
        Self::cast_raycast_from_screen_pos(frame.input.mouse_position(), frame.scene)
    }

    pub fn cast_raycast_from_screen_pos(at: Vec3, scene: &impl Scene) -> Option<Hit> {
        scene.raycast(scene.screen_point_to_ray(at))
    }

    fn is_mouse_over_spawn_point(&self, frame: &Frame<'_, impl Scene, impl Input>) -> Option<Thing> {
        Self::cast_raycast_from_mouse(frame).map(|hit| hit.thing).filter(|thing| self.spawn_points.contains(thing))
    }

    pub fn on_mirror_state_changed(&mut self, frame: &mut Frame<'_, impl Scene, impl Input>) -> Done {
        let is_mirroring = frame.managers.tools.is_mirroring();
        if is_mirroring {
            self.update_mouse_position(frame)?;
        }
        if let Some(mirror) = living(self.mirror_brush_object, frame.scene) {
            frame.scene.set_active(mirror, is_mirroring);
        }
        if self.is_dragging || !is_mirroring {
            frame.scene.set_active(self.drag_window_mirror, is_mirroring);
            if let Some(ground) = living(self.drag_ground_object_mirror, frame.scene) {
                frame.scene.set_active(ground, is_mirroring);
            }
        }
        self.hear(self.on_toggle_changed.clone(), frame)
    }

    pub fn on_snap_state_changed(&mut self, frame: &mut Frame<'_, impl Scene, impl Input>) -> Done {
        if !frame.managers.tools.is_snapping() {
            self.end_snap(frame)?;
        }
        self.hear(self.on_toggle_changed.clone(), frame)
    }

    pub fn on_tool_changed(&mut self, before: ToolState, scene: &mut impl Scene) {
        if before == ToolState::Dragging {
            self.is_dragging = false;
            scene.set_active(self.drag_window, false);
            scene.set_active(self.drag_window_mirror, false);
        }
    }

    fn set_new_tool_state(&mut self, new: ToolState, frame: &mut Frame<'_, impl Scene, impl Input>) {
        for (action, before) in frame.managers.tools.set_new_tool_state(new, frame.scene) {
            if action == Action::OnToolChanged {
                self.on_tool_changed(before, frame.scene);
            }
        }
    }

    pub fn on_play_test_started(&self, scene: &mut impl Scene) {
        for brush in [self.brush_object, self.mirror_brush_object] {
            if let Some(brush) = living(brush, scene) {
                scene.set_active(brush, false);
            }
        }
        self.spawn_points.iter().for_each(|point| scene.set_active(*point, false));
    }

    pub fn on_play_test_ended(&mut self, frame: &mut Frame<'_, impl Scene, impl Input>) {
        if let Some(brush) = living(self.brush_object, frame.scene) {
            frame.scene.set_active(brush, true);
        }
        let mirror = living(self.mirror_brush_object, frame.scene);
        if let Some(mirror) = mirror.filter(|_| frame.managers.tools.is_mirroring()) {
            frame.scene.set_active(mirror, true);
        }
        self.spawn_points.iter().for_each(|point| frame.scene.set_active(*point, true));
        self.generate_snap_corners_faces(frame);
    }

    fn is_outside(frame: &Frame<'_, impl Scene, impl Input>) -> bool {
        InterfaceManager::is_outside_of_editor_area(frame.input, frame.scene)
    }

    fn holds_place(frame: &Frame<'_, impl Scene, impl Input>) -> bool {
        LevelEditorInputManager::is_holding_place(&frame.managers.inputs, frame.input)
    }

    fn get_mirrored_rotation(&self, do_mirror_rot: bool, scene: &mut impl Scene) -> Quat {
        let Some(brush) = living(self.brush_object, scene) else { return Quat::IDENTITY };
        let turned = if do_mirror_rot { 180.0 } else { 0.0 };
        let mut degrees = scene.degrees(brush);
        if Self::flips_around_the_up_axis(brush, scene) {
            degrees.y += turned;
        } else {
            degrees.x += turned;
        }
        from_euler_degrees(degrees.to_array())
    }

    fn get_mirrored_position(&self, position: Vec3, scene: &mut impl Scene) -> Vec3 {
        const TOO_NEAR: f32 = 0.5;
        let mirrored = self.map_space.get_mirrored_position(position);
        if let Some(brush) = living(self.mirror_brush_object, scene) {
            scene.set_active(brush, self.map_space.get_distance_to_middle(mirrored).abs() >= TOO_NEAR);
        }
        mirrored
    }
}

fn corners_of(center: Vec3, size: Vec3) -> [Flat; 4] {
    let [left, right] = [-2.0, 2.0].map(|share| moved(center.z, size.z, share));
    let [low, high] = [-2.0, 2.0].map(|share| moved(center.y, size.y, share));
    [[left, high], [right, high], [left, low], [right, low]]
}
