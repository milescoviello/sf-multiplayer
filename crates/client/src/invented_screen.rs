use sf_maps::draw::{Along, Button, Element, Filling, Label, Navigation, Neighbours, Picture, Upward};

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
        is_mask: false,
        stays_at_origin: false,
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
        graphic,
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
        is_bold: false,
        is_italic: false,
        along: Along::Left,
        upward: Upward::Top,
        wraps: false,
        is_cut: false,
        margins: [0.0; 4],
    }
}
