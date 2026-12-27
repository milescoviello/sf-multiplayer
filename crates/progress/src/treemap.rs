#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

pub fn squarified(area: Area, largest_first: &[usize]) -> Vec<Area> {
    let mut left = area;
    let mut rest = largest_first;
    let mut found = Vec::with_capacity(largest_first.len());
    while !rest.is_empty() {
        let scale = left.width * left.height / rest.iter().sum::<usize>() as f64;
        let side = left.width.min(left.height);
        let mut count = 1;
        while count < rest.len() && worst(&rest[..=count], scale, side) <= worst(&rest[..count], scale, side) {
            count += 1;
        }
        let (strip, others) = rest.split_at(count);
        let depth = strip.iter().sum::<usize>() as f64 * scale / side;
        let mut along = 0.0;
        for size in strip {
            let length = *size as f64 * scale / depth;
            found.push(if left.width > left.height {
                Area { x: left.x, y: left.y + along, width: depth, height: length }
            } else {
                Area { x: left.x + along, y: left.y, width: length, height: depth }
            });
            along += length;
        }
        if left.width > left.height {
            left = Area { x: left.x + depth, width: left.width - depth, ..left };
        } else {
            left = Area { y: left.y + depth, height: left.height - depth, ..left };
        }
        rest = others;
    }
    found
}

fn worst(strip: &[usize], scale: f64, side: f64) -> f64 {
    let depth = strip.iter().sum::<usize>() as f64 * scale / side;
    strip
        .iter()
        .map(|size| *size as f64 * scale / depth)
        .map(|length| (length / depth).max(depth / length))
        .fold(0.0, f64::max)
}

pub fn cells(area: Area, count: usize) -> Vec<Area> {
    let rows = ((count as f64 * area.height / area.width).sqrt().round() as usize).clamp(1, count.max(1));
    let height = area.height / rows as f64;
    (0..rows)
        .flat_map(|row| {
            let in_row = count / rows + usize::from(row < count % rows);
            let width = area.width / in_row as f64;
            (0..in_row).map(move |column| Area {
                x: area.x + column as f64 * width,
                y: area.y + row as f64 * height,
                width,
                height,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Area, cells, squarified};

    const AREA: Area = Area { x: 0.0, y: 0.0, width: 6.0, height: 4.0 };

    #[test]
    fn the_example_of_the_paper_by_bruls_divides_as_published() {
        let found = squarified(AREA, &[6, 6, 4, 3, 2, 2, 1]);
        assert_eq!(found[0], Area { x: 0.0, y: 0.0, width: 3.0, height: 2.0 });
        assert_eq!(found[1], Area { x: 0.0, y: 2.0, width: 3.0, height: 2.0 });
        let sizes: Vec<f64> = found.iter().map(|part| (part.width * part.height * 1e6).round() / 1e6).collect();
        assert_eq!(sizes, [6.0, 6.0, 4.0, 3.0, 2.0, 2.0, 1.0]);
    }

    #[test]
    fn cells_fill_their_area() {
        for count in 1..40 {
            let found = cells(AREA, count);
            assert_eq!(found.len(), count);
            let filled: f64 = found.iter().map(|cell| cell.width * cell.height).sum();
            assert!((filled - 24.0).abs() < 1e-9, "{count} cells fill {filled}");
        }
    }
}
