use crate::Vector2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchControlAnchor {
    TopLeft,
    CenterLeft,
    BottomLeft,
    TopCenter,
    Center,
    BottomCenter,
    TopRight,
    CenterRight,
    BottomRight,
}

pub fn anchor_to_view_point(touch_control_anchor: TouchControlAnchor) -> Vector2 {
    use TouchControlAnchor::{
        BottomCenter, BottomLeft, BottomRight, Center, CenterLeft, CenterRight, TopCenter, TopLeft, TopRight,
    };
    let x = match touch_control_anchor {
        TopLeft | CenterLeft | BottomLeft => 0.0,
        TopCenter | Center | BottomCenter => 0.5,
        TopRight | CenterRight | BottomRight => 1.0,
    };
    let y = match touch_control_anchor {
        TopLeft | TopCenter | TopRight => 1.0,
        CenterLeft | Center | CenterRight => 0.5,
        BottomLeft | BottomCenter | BottomRight => 0.0,
    };
    Vector2 { x, y }
}

pub fn round_vector(vector: Vector2) -> Vector2 {
    vector.rounded()
}
