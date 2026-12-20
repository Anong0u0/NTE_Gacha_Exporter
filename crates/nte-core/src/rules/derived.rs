pub fn derive_pool_kind_hits(
    records: &[InternalRecord],
    map: &MapData,
    pool_kind: PoolKind,
) -> Result<PoolKindDerivedStats, GuiError> {
    let occurrences = map.resolve_banner_occurrences(records);
    let derived = crate::derive_records(records, map)?;
    let mut five_star_history = Vec::new();
    let mut summary_rule: Option<RuleResolution> = None;
    let mut current_5star_pity = 0_u64;
    let mut current_5star_guarantee = None;
    let mut total_pulls = 0_u64;

    for record in derived
        .into_iter()
        .filter(|record| record.rule.pool_kind == pool_kind)
    {
        if !record.counts_as_pull {
            continue;
        }
        total_pulls += 1;
        current_5star_pity = if record.hit_rarity == Some(5) {
            0
        } else {
            record.pity_5_after
        };
        current_5star_guarantee = record.guarantee_5_after;
        if summary_rule.is_none() {
            summary_rule = Some(rule_resolution_from_view(&record.rule));
        }
        let Some(rarity) = record.hit_rarity else {
            continue;
        };
        if rarity == 5 {
            let Some(source) = records
                .iter()
                .find(|source| source.record_id == record.record_id)
                .cloned()
            else {
                continue;
            };
            let banner_source = map.resolve_banner_source(crate::BannerResolveInput {
                pool_id: &source.pool_id,
                lottery_id: source.lottery_id.as_deref(),
            });
            let Some(banner_occurrence) = occurrences.get(record.record_id.as_str()) else {
                continue;
            };
            let hit = derived_hit_from_record(
                source,
                banner_source,
                banner_occurrence.as_ref().clone(),
                &record,
                rarity,
            );
            five_star_history.push(hit);
        }
    }

    Ok(PoolKindDerivedStats {
        total_pulls,
        current_5star_pity,
        current_5star_guarantee,
        five_star_history,
        summary_rule: summary_rule.unwrap_or_else(|| {
            fallback_rule_resolution(
                pool_kind,
                RuleResolutionIssue::FallbackPoolKind,
                "pool has no records; using pool-kind fallback",
            )
        }),
    })
}

impl RuleResolution {
    pub fn view(&self) -> GachaRuleView {
        GachaRuleView {
            resolution_issue: self.resolution_issue,
            reason: self.reason.clone(),
            rule_id: self.rule.rule_id.clone(),
            pool_kind: self.rule.pool_kind,
            hard_pity_5: self.rule.hard_pity_5,
            hard_up_pity_5: self.rule.hard_up_pity_5,
            pickup_win_rate_5: self.rule.pickup_win_rate_5,
            has_guarantee_5: self.rule.has_guarantee_5,
            guarantee_scope: self.rule.guarantee_scope.clone(),
            carry_scope: self.rule.carry_scope.clone(),
        }
    }
}

fn derived_hit_from_record(
    record: InternalRecord,
    banner_source: ResolvedBannerSource,
    banner_occurrence: ResolvedBannerOccurrence,
    derived: &RecordDerived,
    rarity: u8,
) -> DerivedHit {
    DerivedHit {
        record,
        banner_source,
        banner_occurrence,
        rule: rule_resolution_from_view(&derived.rule),
        rarity,
        pity_distance: match rarity {
            5 => derived.pity_5_before + 1,
            _ => 0,
        },
        result: derived.rate_up_result,
        guarantee_before: (rarity == 5).then_some(derived.guarantee_5_before).flatten(),
        guarantee_after: (rarity == 5).then_some(derived.guarantee_5_after).flatten(),
    }
}

pub(crate) fn update_five_guarantee<'a>(
    state: &mut std::collections::HashMap<&'a str, bool>,
    rule: &GachaRule,
    occurrence: &'a ResolvedBannerOccurrence,
    result: Option<RateUpResult>,
) -> (Option<bool>, Option<bool>) {
    match rule.has_guarantee_5 {
        Some(false) => return (Some(false), Some(false)),
        None => return (None, None),
        Some(true) => {}
    }
    let scope = match rule.carry_scope.as_deref() {
        Some("pool_kind") => Some(rule.pool_kind.as_str()),
        Some("banner") => occurrence.occurrence_id.as_deref(),
        _ => None,
    };
    let Some(scope) = scope else {
        return (None, None);
    };
    let guaranteed = state.entry(scope).or_default();
    let before = *guaranteed;
    match result {
        Some(RateUpResult::OffRate) => *guaranteed = true,
        Some(RateUpResult::Up) => *guaranteed = false,
        Some(RateUpResult::NotApplicable | RateUpResult::Unknown) | None => {}
    }
    (Some(before), Some(*guaranteed))
}

fn rule_resolution_from_view(view: &GachaRuleView) -> RuleResolution {
    RuleResolution {
        resolution_issue: view.resolution_issue,
        reason: view.reason.clone(),
        rule: GachaRule {
            rule_id: view.rule_id.clone(),
            pool_kind: view.pool_kind,
            hard_pity_5: view.hard_pity_5,
            hard_up_pity_5: view.hard_up_pity_5,
            pickup_win_rate_5: view.pickup_win_rate_5,
            has_guarantee_5: view.has_guarantee_5,
            guarantee_scope: view.guarantee_scope.clone(),
            carry_scope: view.carry_scope.clone(),
        },
    }
}

fn rule_from_map(rule: &MapGachaRule, fallback_kind: PoolKind) -> GachaRule {
    GachaRule {
        rule_id: Some(rule.rule_id.clone()),
        pool_kind: pool_kind_from_str(&rule.pool_kind).unwrap_or(fallback_kind),
        hard_pity_5: rule.hard_pity_5,
        hard_up_pity_5: rule.hard_up_pity_5,
        pickup_win_rate_5: rule.pickup_win_rate_5,
        has_guarantee_5: rule.has_guarantee_5,
        guarantee_scope: rule.guarantee_scope.clone(),
        carry_scope: rule.carry_scope.clone(),
    }
}

fn unsupported_scope(rule: &MapGachaRule) -> bool {
    let valid = |value: &str| matches!(value, "pool_kind" | "banner" | "unknown");
    rule.guarantee_scope
        .as_deref()
        .is_some_and(|value| !valid(value))
        || rule
            .carry_scope
            .as_deref()
            .is_some_and(|value| !valid(value))
}

pub(crate) fn pool_kind_from_str(value: &str) -> Option<PoolKind> {
    match value {
        "monopoly_limited" => Some(PoolKind::MonopolyLimited),
        "monopoly_standard" => Some(PoolKind::MonopolyStandard),
        "fork_lottery" => Some(PoolKind::ForkLottery),
        _ => None,
    }
}
