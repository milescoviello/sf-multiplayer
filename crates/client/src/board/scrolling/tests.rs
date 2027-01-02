use std::collections::HashMap;

use glam::Vec2;
use sf_maps::draw::{Element, Frame, Screen, ScrollView, Scrollbar};

use crate::board::Board;
use crate::invented_screen;

const PANEL: usize = 1;
const VIEW: usize = 2;
const VIEWPORT: usize = 3;
const LEVELS: usize = 4;
const NOT_TURNED: [f32; 4] = [-0.0, -0.0, -0.0, 1.0];

const EMPTY: [u32; 8] =
    [0x3d93_5000, 0x43e1_7fff, 0x4384_8935, 0xb800_0000, 0x0000_0000, 0x3f80_0000, 0x3f80_0000, 0x3f80_0000];
const FILLED: [u32; 8] =
    [0x3d93_5000, 0x43e1_7fff, 0x4380_4935, 0xb800_0000, 0x0000_0000, 0x3f7f_f6d1, 0x3f80_0000, 0x3f75_1c22];
const FRAMES: [(f32, u32, [u32; 8]); 11] = [
    (
        -1.0,
        0x3c94_29b8,
        [0x3d8b_c000, 0x43eb_84d3, 0x4380_48bc, 0x41a0_4d30, 0x0000_0000, 0x3f7f_f6d1, 0x0000_0000, 0x3f64_d373],
    ),
    (
        -3.0,
        0x3c8d_a6b2,
        [0x3d85_1d20, 0x4419_7a57, 0x4380_4852, 0x4322_e95c, 0xc437_9107, 0x3f7f_f749, 0x0000_0000, 0x3f23_9676],
    ),
    (
        0.0,
        0x3c9f_7f21,
        [0x3d7a_9a89, 0x4414_f5a7, 0x4380_47d5, 0x4310_d69c, 0xc484_3261, 0x3f7f_f7b3, 0x0000_0000, 0x3f27_75ef],
    ),
    (
        0.0,
        0x3c88_bd3e,
        [0x3d6f_6fb0, 0x4410_6853, 0x4380_477c, 0x42fd_4298, 0xc489_b00d, 0x3f7f_f830, 0x0000_0000, 0x3f31_487a],
    ),
    (
        0.0,
        0x3c86_bc47,
        [0x3d65_0bbc, 0x440b_fd9c, 0x4380_4728, 0x42d9_ece0, 0xc481_9aea, 0x3f7f_f889, 0x0000_0000, 0x3f3b_2dd0],
    ),
    (
        0.0,
        0x3cfe_1aee,
        [0x3d47_6de1, 0x4404_cb42, 0x4380_463c, 0x42a0_5a10, 0xc449_1227, 0x3f7f_f8dd, 0x0000_0000, 0x3f44_c7e7],
    ),
    (
        0.0,
        0x3e7a_6b28,
        [0x3bd1_d8fd, 0x43ed_4662, 0x4380_40d2, 0x41bc_6620, 0xc275_730c, 0x3f7f_f9c8, 0x0000_0000, 0x3f54_6d09],
    ),
    (
        0.0,
        0x3c87_aa4e,
        [0x3bc8_a980, 0x43ec_d535, 0x4380_40c9, 0x41b5_5350, 0xc238_ba1a, 0x3f7f_ff2f, 0x0000_0000, 0x3f73_337a],
    ),
    (
        0.0,
        0x3c87_b8fc,
        [0x3bbf_dd8e, 0x43ec_8016, 0x4380_40c0, 0x41b0_0160, 0xc20a_b82a, 0x3f7f_ff38, 0x0000_0000, 0x3f73_ae7e],
    ),
    (
        0.0,
        0x3d22_5f3b,
        [0x3b9b_b1df, 0x43ec_00f0, 0x4380_409c, 0x41a8_0f00, 0xc18a_93cd, 0x3f7f_ff41, 0x0000_0000, 0x3f74_0b04],
    ),
    (
        0.0,
        0x3ca8_a1aa,
        [0x3b91_a818, 0x43eb_daaa, 0x4380_4092, 0x41a5_aaa0, 0xc140_a542, 0x3f7f_ff65, 0x0000_0000, 0x3f74_9539],
    ),
];

type Row = (usize, [[f32; 2]; 2], [f32; 2], [f32; 2], [f32; 2]);

fn element((parent, anchors, position, size, pivot): Row) -> Element {
    let frame = Some(Frame { anchors, position, size, pivot });
    Element { frame, rotation: NOT_TURNED, ..invented_screen::element(Some(parent), "") }
}

fn empty_list() -> Board {
    const MIDDLE: [f32; 2] = [0.5; 2];
    const WHOLE: [[f32; 2]; 2] = [[0.0; 2], [1.0; 2]];
    let rows = [
        (0, [MIDDLE; 2], [576.723_94, -178.0], [700.0, 1000.0], MIDDLE),
        (1, [MIDDLE; 2], [-11.0, 94.0], [530.0, 451.0], MIDDLE),
        (VIEW, WHOLE, [0.0; 2], [0.0; 2], [0.0, 1.0]),
        (VIEWPORT, [[0.0; 2], [1.0, 0.0]], [0.071_917_46, 434.000_03], [-16.978, 0.0], [0.5, 1.0]),
        (VIEW, [[0.0; 2], [1.0, 0.0]], [0.0; 2], [0.0, 20.0], [0.0; 2]),
        (5, WHOLE, [0.0; 2], [-20.0; 2], MIDDLE),
        (6, WHOLE, [0.0; 2], [20.0; 2], MIDDLE),
        (VIEW, [[1.0, 0.0], [1.0; 2]], [10.0, 0.0], [20.0, 0.0], [1.0; 2]),
        (8, WHOLE, [0.0; 2], [-20.0; 2], MIDDLE),
        (9, WHOLE, [0.0; 2], [20.0; 2], MIDDLE),
    ];
    let mut elements: Vec<Element> = rows.into_iter().map(element).collect();
    elements[0].position = [576.723_94, -178.0, 0.0];
    for (element, scale) in [(0, 1.000_08), (1, 0.999_920_1), (3, 1.000_08)] {
        elements[element].scale = [scale; 3];
    }
    elements[3].position = [265.0719, -16.999_97, 6.5603e-7];
    let canvas = Element {
        position: [0.0, 0.0, 97.72],
        rotation: [-0.0, -1.490_116_1e-8, -0.0, 1.0],
        scale: [0.018_518_519; 3],
        ..element((0, [MIDDLE; 2], [0.0; 2], [1920.0, 1080.0], MIDDLE))
    };
    elements.insert(0, Element { parent: None, ..canvas });
    let bar =
        |element, axis| Scrollbar { element, handle: element + 2, axis, is_reversed: false, value: 0.0, size: 1.0 };
    let view = ScrollView {
        element: VIEW,
        content: LEVELS,
        viewport: VIEWPORT,
        bars: [bar(5, 0), bar(8, 1)],
        spacing: [-3.0; 2],
        elasticity: 0.1,
        deceleration_rate: 0.135,
        sensitivity: 50.0,
    };
    let screen = Screen { elements, scroll_views: vec![view], ..Screen::default() };
    Board::with(screen, &[], HashMap::new())
}

fn numbers(board: &Board) -> [u32; 8] {
    let (own, place) = (&board.scrolling[0], board.local_position(LEVELS));
    let (at, [across, down]) = (own.content_at(board), &own.bars);
    [at.x, at.y, place.x, place.y, own.velocity.y, across.size, down.value, down.size].map(f32::to_bits)
}

#[test]
fn a_list_that_is_scrolled_beyond_its_end_comes_back_as_in_the_game() {
    let mut board = empty_list();
    board.late_update_the_scrolling(0.05);
    assert_eq!(numbers(&board), EMPTY);
    let at = board.states[LEVELS].rect.anchored;
    board.set_place(LEVELS, at, Vec2::new(-16.978, 471.0));
    board.scrolling[0].has_rebuilt_its_layout = false;
    for height_of_the_panel in [-688.0, -713.427_86, -178.0] {
        board.set_place(PANEL, Vec2::new(576.723_94, height_of_the_panel), Vec2::new(700.0, 1000.0));
        board.late_update_the_scrolling(0.05);
    }
    assert_eq!(numbers(&board), FILLED);
    for (turned, seconds, in_the_game) in FRAMES {
        if turned != 0.0 {
            board.scroll(VIEW, Vec2::new(0.0, turned));
        }
        board.late_update_the_scrolling(f32::from_bits(seconds));
        assert_eq!(numbers(&board), in_the_game);
    }
}
