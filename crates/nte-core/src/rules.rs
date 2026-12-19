mod roll;

pub use roll::{NonPullRoll, split_roll_points};
pub(crate) use roll::{ROLL_POINTS, accepts_roll_points};

pub(crate) const TEN_PULL_SIZE: u64 = 10;
pub(crate) const CURRENCY_PER_PULL: u64 = 160;

include!("rules/resolution.rs");
include!("rules/derived.rs");
include!("rules/tests.rs");
