use super::screen::{Element, Filling, Frame, Label, rects_of};
use super::{Art, Font};
use crate::extract::hierarchy::Hierarchy;
use crate::managed::{Record, Value};
use crate::unity::{Result, fail};

const ACROSS: usize = 0;
const DOWN: usize = 1;

struct LayoutGroup {
    along: usize,
    padding_before: [f64; 2],
    padding: [f64; 2],
    alignment: [f64; 2],
    spacing: f64,
    forces_to_expand: [bool; 2],
    sets_sizes: [bool; 2],
}

#[derive(Clone, Copy, Debug)]
struct Child {
    size: [f64; 2],
    preferred: [f64; 2],
}

#[derive(Clone, Copy)]
struct Wanted {
    min: f64,
    preferred: f64,
    flexible: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Span {
    from: f64,
    size: f64,
}

/// A text that has to break its lines, or to become smaller, would want another height.
fn fits_in_one_line(label: &Label, font: &Font, scale: f64, room: f64) -> bool {
    let bold = if label.is_bold { 1.0 + f64::from(font.bold_advance) * 0.01 } else { 1.0 };
    let advance = |letter: char| font.glyphs.get(&letter).map_or(0.0, |glyph| f64::from(glyph.advance) * bold * scale);
    !label.text.contains('\n') && (!label.wraps || label.text.chars().map(advance).sum::<f64>() < room)
}

fn height_of_one_line(label: &Label, font: &Font, width: f64) -> Result<f64> {
    let [point_size, scale] = [font.point_size, font.scale].map(f64::from);
    let scale = single(f64::from(label.size) / point_size * scale);
    let [left, top, right, bottom] = label.margins.map(|margin| f64::from(margin.max(0.0)));
    if label.fits_between.is_some() || !fits_in_one_line(label, font, scale, width - left - right) {
        return fail(format!("a layout that sets the size of a text with several lines or sizes: {}", label.text));
    }
    let [above, below] = [font.ascender, font.descender].map(|own| single(f64::from(own) * scale));
    let height = single(single(single(above - below) + top) + bottom);
    Ok(single(f64::from((height * 100.0 + 1.0) as i32) / 100.0))
}

fn single(value: f64) -> f64 {
    f64::from(value as f32)
}

impl LayoutGroup {
    fn of(along: usize, settings: &Record) -> Result<Self> {
        let Value::Integers(padding) = settings.get("m_Padding")? else { return fail("a layout without a padding") };
        let [left, right, top, bottom] = padding[..] else { return fail("a padding that has not four sides") };
        let alignment = settings.integer("m_ChildAlignment")?;
        Ok(Self {
            along,
            padding_before: [left, top].map(f64::from),
            padding: [left + right, top + bottom].map(f64::from),
            alignment: [alignment % 3, alignment / 3].map(|side| side as f64 * 0.5),
            spacing: f64::from(settings.number("m_Spacing")?),
            forces_to_expand: [settings.flag("m_ChildForceExpandWidth")?, settings.flag("m_ChildForceExpandHeight")?],
            sets_sizes: [settings.flag("m_ChildControlWidth")?, settings.flag("m_ChildControlHeight")?],
        })
    }

    fn start_offset(&self, axis: usize, room: f64, required_without_padding: f64) -> f64 {
        let left = single(room - single(required_without_padding + self.padding[axis]));
        single(self.padding_before[axis] + left * self.alignment[axis])
    }

    fn wanted(&self, child: &Child, axis: usize) -> Wanted {
        let flexible = f64::from(u8::from(self.forces_to_expand[axis]));
        if self.sets_sizes[axis] {
            Wanted { min: 0.0, preferred: child.preferred[axis], flexible }
        } else {
            Wanted { min: child.size[axis], preferred: child.size[axis], flexible }
        }
    }

    fn span(&self, axis: usize, child: &Child, from: f64, size: f64) -> Span {
        if self.sets_sizes[axis] {
            return Span { from, size };
        }
        let own = child.size[axis];
        Span { from: single(from + single((size - own) * self.alignment[axis])), size: own }
    }

    fn beside_each_other(&self, axis: usize, room: f64, children: &[Child]) -> Vec<Span> {
        let inside = single(room - self.padding[axis]);
        let span = |child: &Child| {
            let Wanted { min, preferred, flexible } = self.wanted(child, axis);
            let most = if flexible > 0.0 { room } else { preferred };
            let size = if inside < min { min } else { inside.min(most) };
            self.span(axis, child, self.start_offset(axis, room, size), size)
        };
        children.iter().map(span).collect()
    }

    fn total(&self, axis: usize, children: &[Child], part: fn(&Wanted) -> f64) -> f64 {
        let add = |sum: f64, child: &Child| single(sum + (part(&self.wanted(child, axis)) + self.spacing));
        let sum = children.iter().fold(self.padding[axis], add);
        if children.is_empty() { sum } else { single(sum - self.spacing) }
    }

    fn after_each_other(&self, axis: usize, room: f64, children: &[Child]) -> Vec<Span> {
        let all: Vec<_> = children.iter().map(|child| self.wanted(child, axis)).collect();
        let min = self.total(axis, children, |own| own.min);
        let preferred = self.total(axis, children, |own| own.preferred).max(min);
        let flexible = all.iter().map(|own| own.flexible).sum::<f64>();
        let mut at = if flexible == 0.0 && preferred < room {
            self.start_offset(axis, room, single(preferred - self.padding[axis]))
        } else {
            self.padding_before[axis]
        };
        let share = if min.to_bits() == preferred.to_bits() {
            0.0
        } else {
            single((room - min) / (preferred - min)).clamp(0.0, 1.0)
        };
        let each = if room > preferred && flexible > 0.0 { single((room - preferred) / flexible) } else { 0.0 };
        let span = |(child, own): (&Child, &Wanted)| {
            let size = single(own.min + (own.preferred - own.min) * share);
            let size = single(size + own.flexible * each);
            let span = self.span(axis, child, at, size);
            at = single(at + (size + self.spacing));
            span
        };
        children.iter().zip(&all).map(span).collect()
    }

    fn spans(&self, axis: usize, room: f64, children: &[Child]) -> Vec<Span> {
        if axis == self.along {
            self.after_each_other(axis, room, children)
        } else {
            self.beside_each_other(axis, room, children)
        }
    }
}

fn set_inset_and_size_from_the_upper_left(frame: Frame, [across, down]: [Span; 2]) -> Frame {
    const UPPER_LEFT: [f32; 2] = [0.0, 1.0];
    let [x, y] = frame.pivot.map(f64::from);
    let position = [(across.from + across.size * x) as f32, (0.0 - down.from - down.size * (1.0 - y)) as f32];
    Frame { anchors: [UPPER_LEFT; 2], position, size: [across.size as f32, down.size as f32], ..frame }
}

impl Art {
    fn child_of_a_layout(&self, element: &Element, width: f64) -> Result<Child> {
        const REFERENCE_PIXELS_PER_UNIT: f32 = 100.0;
        let size = element.frame.unwrap_or_default().size.map(f64::from);
        if let Some(label) = &element.label {
            return Ok(Child { size, preferred: [0.0, height_of_one_line(label, &self.fonts()[label.font], width)?] });
        }
        let preferred = element.picture.and_then(|picture| Some((picture.filling, &self.sprites()[picture.sprite?])));
        let preferred = preferred.map_or([0.0; 2], |(filling, sprite)| {
            let [left, bottom, right, top] = sprite.border;
            let [_, _, width, height] = sprite.pixels;
            let size = match filling {
                Filling::Sliced { .. } | Filling::Tiled => [left + right, bottom + top],
                _ => [width, height],
            };
            size.map(|size| f64::from(size / (sprite.pixels_per_unit / REFERENCE_PIXELS_PER_UNIT)))
        });
        Ok(Child { size, preferred })
    }

    fn layout_of(&self, hierarchy: &Hierarchy, index: usize) -> Result<Option<LayoutGroup>> {
        for (along, name) in ["HorizontalLayoutGroup", "VerticalLayoutGroup"].into_iter().enumerate() {
            let Some(part) = hierarchy.script(index, name) else { continue };
            if part.is_enabled()? {
                let settings = self.settings.read(&self.files, &part.at)?;
                return LayoutGroup::of(along, &settings.values).map(Some);
            }
        }
        Ok(None)
    }

    fn fits_the_least_height(&self, hierarchy: &Hierarchy, index: usize) -> Result<bool> {
        const UNCONSTRAINED: i64 = 0;
        const MIN_SIZE: i64 = 1;
        let Some(part) = hierarchy.script(index, "ContentSizeFitter") else { return Ok(false) };
        let settings = self.settings.read(&self.files, &part.at)?.values;
        match [settings.integer("m_HorizontalFit")?, settings.integer("m_VerticalFit")?] {
            [UNCONSTRAINED, UNCONSTRAINED] => Ok(false),
            [UNCONSTRAINED, MIN_SIZE] => Ok(true),
            other => fail(format!("a rectangle that fits its content in the unknown way {other:?}")),
        }
    }

    pub(super) fn layout_groups(&self, hierarchy: &Hierarchy, elements: &mut [Element]) -> Result<()> {
        for (index, raw) in hierarchy.nodes.iter().enumerate() {
            let Some(layout) = self.layout_of(hierarchy, index)? else { continue };
            let counts = |child: &&usize| elements[**child].is_active && elements[**child].frame.is_some();
            let children: Vec<usize> = raw.children.iter().filter(counts).copied().collect();
            let room = |elements: &[Element], axis: usize| {
                let (low, high) = rects_of(elements)[index];
                f64::from(high[axis] - low[axis])
            };
            let width = room(elements, ACROSS) - layout.padding[ACROSS];
            let own = children.iter().map(|child| {
                let element = &elements[*child];
                if layout.sets_sizes.contains(&true) {
                    return self.child_of_a_layout(element, width);
                }
                Ok(Child { size: element.frame.unwrap_or_default().size.map(f64::from), preferred: [0.0; 2] })
            });
            let own = own.collect::<Result<Vec<_>>>()?;
            if let (true, Some(frame)) = (self.fits_the_least_height(hierarchy, index)?, &mut elements[index].frame) {
                let [low, high] = frame.anchors;
                if low[DOWN].to_bits() != high[DOWN].to_bits() {
                    return fail("a stretched rectangle that fits its content");
                }
                frame.size[DOWN] = layout.total(DOWN, &own, |own| own.min) as f32;
            }
            let [across, down] = [ACROSS, DOWN].map(|axis| layout.spans(axis, room(elements, axis), &own));
            for (child, spans) in children.into_iter().zip(across.into_iter().zip(down)) {
                let frame = elements[child].frame.unwrap_or_default();
                elements[child].frame = Some(set_inset_and_size_from_the_upper_left(frame, spans.into()));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{ACROSS, Child, DOWN, Frame, LayoutGroup, Span, set_inset_and_size_from_the_upper_left};

    fn layout(alignment: [f64; 2], forces_to_expand: [bool; 2], sets_sizes: [bool; 2]) -> LayoutGroup {
        let (padding_before, padding, spacing) = ([1.0, 2.0], [3.0, 6.0], 5.0);
        LayoutGroup { along: DOWN, padding_before, padding, alignment, spacing, forces_to_expand, sets_sizes }
    }

    const CHILDREN: [Child; 2] =
        [Child { size: [40.0, 10.0], preferred: [0.0, 30.0] }, Child { size: [20.0, 20.0], preferred: [0.0, 10.0] }];

    fn spans(own: [[f64; 2]; 2]) -> Vec<Span> {
        own.map(|[from, size]| Span { from, size }).to_vec()
    }

    #[test]
    fn what_has_room_is_aligned_and_what_expands_shares_it() {
        let upper_center = layout([0.5, 0.0], [true, false], [false; 2]);
        assert_eq!(upper_center.spans(ACROSS, 100.0, &CHILDREN), spans([[29.5, 40.0], [39.5, 20.0]]));
        assert_eq!(upper_center.spans(DOWN, 100.0, &CHILDREN), spans([[2.0, 10.0], [17.0, 20.0]]));
        let middle = layout([0.0, 0.5], [false; 2], [false; 2]);
        assert_eq!(middle.spans(ACROSS, 100.0, &CHILDREN), spans([[1.0, 40.0], [1.0, 20.0]]));
        assert_eq!(middle.spans(DOWN, 100.0, &CHILDREN), spans([[31.5, 10.0], [46.5, 20.0]]));
        let stretched = layout([0.0; 2], [false, true], [false; 2]);
        assert_eq!(stretched.spans(DOWN, 101.0, &CHILDREN), spans([[2.0, 10.0], [47.0, 20.0]]));
    }

    #[test]
    fn a_layout_that_sets_sizes_goes_by_what_the_pictures_want() {
        let fills = layout([0.0; 2], [true; 2], [true; 2]);
        assert_eq!(fills.spans(ACROSS, 100.0, &CHILDREN), spans([[1.0, 97.0], [1.0, 97.0]]));
        assert_eq!(fills.spans(DOWN, 101.0, &CHILDREN), spans([[2.0, 55.0], [62.0, 35.0]]));
        let squeezed = layout([0.0; 2], [false; 2], [true; 2]);
        assert_eq!(squeezed.spans(DOWN, 31.0, &CHILDREN), spans([[2.0, 15.0], [22.0, 5.0]]));
    }

    #[test]
    fn a_horizontal_layout_shares_its_width() {
        let own = LayoutGroup { along: ACROSS, ..layout([0.0; 2], [true; 2], [true, false]) };
        assert_eq!(own.spans(ACROSS, 108.0, &CHILDREN), spans([[1.0, 50.0], [56.0, 50.0]]));
        assert_eq!(own.spans(DOWN, 100.0, &CHILDREN), spans([[2.0, 10.0], [2.0, 20.0]]));
    }

    #[test]
    fn a_child_hangs_set_inset_and_size_from_the_upper_left_corner_by_its_pivot() {
        let frame = Frame { anchors: [[0.5; 2]; 2], position: [7.0, 7.0], size: [1.0, 1.0], pivot: [0.5, 0.25] };
        let spans = [Span { from: 30.0, size: 40.0 }, Span { from: 2.0, size: 10.0 }];
        let set = set_inset_and_size_from_the_upper_left(frame, spans);
        assert_eq!((set.anchors, set.position, set.size), ([[0.0, 1.0]; 2], [50.0, -9.5], [40.0, 10.0]));
    }
}
