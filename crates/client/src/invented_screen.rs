use sf_maps::draw::{Along, Button, Element, Filling, Label, Navigation, Neighbours, Picture, Upward};
use sf_maps::{AnimationType, Curve, Key, StateAnimation, StateCurve};

pub fn element(parent: Option<usize>, name: &str) -> Element {
    Element {
        name: name.into(),
        parent,
        is_active: true,
        frame: None,
        position: [0.0; 3],
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [1.0; 3],
        label: None,
        picture: None,
        code_animation: None,
        state_animation: None,
        mask: None,
        stays_at_origin: false,
        has_its_own_matrix: false,
        selects_itself: false,
        button: None,
        triggers: None,
        takes_the_pointer: true,
        colors_by_id: None,
    }
}

pub fn button(graphic: usize) -> Button {
    Button {
        normal: [1.0; 4],
        highlighted: [0.5; 4],
        pressed: [0.25; 4],
        disabled: [0.1; 4],
        fade_duration: 0.1,
        is_interactable: true,
        graphic: Some(graphic),
        navigation: Navigation::Explicit(Neighbours::default()),
        toggle: None,
        on_click: vec![],
    }
}

pub fn picture() -> Picture {
    Picture { sprite: None, color: [1.0; 4], filling: Filling::Whole, keeps_its_shape: false }
}

pub fn label() -> Label {
    Label {
        text: String::new(),
        font: 0,
        size: 0.0,
        units_per_point: 1.0,
        line_spacing: 0.0,
        fits_between: None,
        color: [1.0; 4],
        has_extra_padding: false,
        is_bold: false,
        is_italic: false,
        along: Along::Left,
        upward: Upward::Top,
        wraps: false,
        is_cut: false,
        margins: [0.0; 4],
    }
}

pub fn state_animation() -> StateAnimation {
    let key = |time, value| Key { time, value, slope_in: 0.0, slope_out: 0.0 };
    let curve = Curve { keys: vec![key(0.0, 0.0), key(1.0, 1.0)] };
    let state = StateCurve { curve, duration: 0.4, multiplier: 1.0 };
    StateAnimation {
        animates: AnimationType::Position,
        starts_in_first: false,
        rect_scale: false,
        scale_with_time_scale: false,
        dont_play_for: 0.0,
        axes: [true, false, false],
        first: state.clone(),
        second: state,
    }
}
