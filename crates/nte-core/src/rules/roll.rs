use crate::PoolKind;
use std::ops::RangeInclusive;

pub(crate) const ROLL_POINTS: RangeInclusive<i64> = 1..=6;

pub(crate) fn accepts_roll_points(pool: PoolKind) -> bool {
    pool != PoolKind::ForkLottery
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i64)]
pub enum NonPullRoll {
    Gift = 0,
    Sleep = u32::MAX as i64,
}

impl NonPullRoll {
    pub(crate) const ALL: [Self; 2] = [Self::Gift, Self::Sleep];

    pub fn label_id(self) -> &'static str {
        match self {
            Self::Gift => "BPUI_LotteryResult_jidianzengli",
            Self::Sleep => "BPUI_LotteryResult_chenmiandi",
        }
    }

    pub(crate) fn roll_points(self) -> i64 {
        self as i64
    }

    pub(crate) fn from_points(points: i64) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|roll| roll.roll_points() == points)
    }

    pub(crate) fn from_label_id(label: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|roll| roll.label_id() == label)
    }
}

pub fn split_roll_points<T: Copy + Into<i64>>(
    points: Option<T>,
) -> (Option<T>, Option<&'static str>) {
    match points.and_then(|value| NonPullRoll::from_points(value.into())) {
        Some(roll) => (None, Some(roll.label_id())),
        None => (points, None),
    }
}
