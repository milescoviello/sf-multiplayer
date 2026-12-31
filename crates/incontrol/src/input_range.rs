use crate::utility::{clamp01, inverse_lerp, lerp, mathf_max, mathf_min};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InputRange {
    pub value0: f32,
    pub value1: f32,
    is_none: bool,
}

const fn from_to(value0: f32, value1: f32) -> InputRange {
    InputRange { value0, value1, is_none: false }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputRangeType {
    #[default]
    None,
    MinusOneToOne,
    OneToMinusOne,
    ZeroToOne,
    ZeroToMinusOne,
    OneToZero,
    MinusOneToZero,
    ZeroToNegativeInfinity,
    ZeroToPositiveInfinity,
    Everything,
}

impl InputRangeType {
    const ALL: [Self; 10] = [
        Self::None,
        Self::MinusOneToOne,
        Self::OneToMinusOne,
        Self::ZeroToOne,
        Self::ZeroToMinusOne,
        Self::OneToZero,
        Self::MinusOneToZero,
        Self::ZeroToNegativeInfinity,
        Self::ZeroToPositiveInfinity,
        Self::Everything,
    ];
}

impl From<InputRangeType> for InputRange {
    fn from(range_type: InputRangeType) -> Self {
        Self::BY_TYPE[range_type as usize]
    }
}

impl InputRange {
    pub const NONE: Self = Self { value0: 0.0, value1: 0.0, is_none: true };
    pub const MINUS_ONE_TO_ONE: Self = from_to(-1.0, 1.0);
    pub const ONE_TO_MINUS_ONE: Self = from_to(1.0, -1.0);
    pub const ZERO_TO_ONE: Self = from_to(0.0, 1.0);
    pub const ZERO_TO_MINUS_ONE: Self = from_to(0.0, -1.0);
    pub const ONE_TO_ZERO: Self = from_to(1.0, 0.0);
    pub const MINUS_ONE_TO_ZERO: Self = from_to(-1.0, 0.0);
    pub const ZERO_TO_NEGATIVE_INFINITY: Self = from_to(0.0, f32::NEG_INFINITY);
    pub const ZERO_TO_POSITIVE_INFINITY: Self = from_to(0.0, f32::INFINITY);
    pub const EVERYTHING: Self = from_to(f32::NEG_INFINITY, f32::INFINITY);

    pub(crate) const BY_TYPE: [Self; 10] = [
        Self::NONE,
        Self::MINUS_ONE_TO_ONE,
        Self::ONE_TO_MINUS_ONE,
        Self::ZERO_TO_ONE,
        Self::ZERO_TO_MINUS_ONE,
        Self::ONE_TO_ZERO,
        Self::MINUS_ONE_TO_ZERO,
        Self::ZERO_TO_NEGATIVE_INFINITY,
        Self::ZERO_TO_POSITIVE_INFINITY,
        Self::EVERYTHING,
    ];

    pub fn range_type(&self) -> InputRangeType {
        let place = Self::BY_TYPE.iter().position(|own| own == self);
        place.map_or(InputRangeType::None, |place| InputRangeType::ALL[place])
    }

    pub fn includes(&self, value: f32) -> bool {
        !self.excludes(value)
    }

    pub fn excludes(&self, value: f32) -> bool {
        self.is_none || value < mathf_min(self.value0, self.value1) || value > mathf_max(self.value0, self.value1)
    }

    pub fn remap(value: f32, source_range: &Self, target_range: &Self) -> f32 {
        if source_range.excludes(value) {
            return 0.0;
        }
        let t = inverse_lerp(source_range.value0, source_range.value1, value);
        lerp(target_range.value0, target_range.value1, clamp01(t))
    }
}
