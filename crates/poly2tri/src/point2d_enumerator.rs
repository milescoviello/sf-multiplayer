use super::PointRef;

#[derive(Clone, Debug)]
pub struct Point2DEnumerator<'a> {
    points: &'a [PointRef],
    position: Option<usize>,
}

impl<'a> Point2DEnumerator<'a> {
    pub fn new(points: &'a [PointRef]) -> Self {
        Self { points, position: None }
    }

    pub fn current(&self) -> Option<&'a PointRef> {
        self.points.get(self.position?)
    }

    pub fn move_next(&mut self) -> bool {
        let position = self.position.map_or(0, |position| position + 1);
        self.position = Some(position);
        position < self.points.len()
    }

    pub fn reset(&mut self) {
        self.position = None;
    }
}
