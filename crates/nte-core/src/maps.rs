use std::sync::OnceLock;

use crate::model::{BannerResolutionIssue, GuiError, ItemKind, PoolKind, ResolvedBannerSource};

#[cfg(test)]
mod compile;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BannerResolveInput<'a> {
    pub pool_id: &'a str,
    pub lottery_id: Option<&'a str>,
}

include!("maps/types.rs");
include!("maps/loading.rs");
include!("maps/map_data.rs");
include!("maps/resolve.rs");
include!("maps/occurrence.rs");
include!("maps/tests.rs");
