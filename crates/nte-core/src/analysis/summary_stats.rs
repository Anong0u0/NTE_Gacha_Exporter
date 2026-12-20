struct BannerSummarySortRow {
    summary: BannerSummary,
    latest_item_time: Option<String>,
}

fn banner_summaries(
    grouped: &BTreeMap<ArcStr, Vec<SharedRecord>>,
    gaps: &[TimelineGap],
) -> Vec<BannerSummary> {
    let mut summaries = grouped
        .iter()
        .filter_map(|(occurrence_id, banner_records)| {
            let first = banner_records.first()?;
            let latest = latest_countable_record(banner_records, Some(occurrence_id));
            let latest_item_time = latest_item_time(banner_records);
            let counts = summary_counts(banner_records);
            let five_star_pity = banner_records
                .iter()
                .filter_map(|record| hit_pity_distance(record, 5))
                .collect::<Vec<_>>();
            let roll_point_costs = roll_point_costs_to_5star(banner_records, Some(occurrence_id));
            let fork_win_stats = fork_win_stats(banner_records);
            let latest_hit = banner_records
                .iter()
                .filter(|record| matches!(record.derived.hit_rarity, Some(5 | 4)))
                .max_by_key(|record| record.derived.pull_no_in_banner_occurrence)
                .cloned();
            let no_detail_pulls = no_detail_pulls_in(gaps, occurrence_id);

            Some(BannerSummarySortRow {
                latest_item_time,
                summary: BannerSummary {
                    occurrence_id: occurrence_id.to_string(),
                    source_id: first
                        .derived
                        .banner_source_id
                        .as_deref()
                        .unwrap_or_default()
                        .to_owned(),
                    resolution_source: first.banner_occurrence.resolution_source,
                    pool_id: first.pool_id.to_string(),
                    pool_kind: first.pool_kind,
                    banner_type: first.banner_source.banner_type.clone(),
                    resolution_issue: first.banner_source.resolution_issue,
                    title: first
                        .banner_source
                        .title
                        .clone()
                        .unwrap_or_else(|| occurrence_id.to_string()),
                    version: first
                        .derived
                        .banner_occurrence_version
                        .as_deref()
                        .map(str::to_owned),
                    active_from: first.banner_occurrence.active_from.clone(),
                    active_until: first.banner_occurrence.active_until.clone(),
                    asset_refs: first.banner_source.asset_refs.clone(),
                    total_pulls: counts.known + counts.missing + no_detail_pulls,
                    roll_points_total: counts.roll_points,
                    known_roll_point_records: counts.known,
                    missing_roll_point_records: counts.missing + no_detail_pulls,
                    five_star_count: counts.five_hits,
                    four_star_count: counts.four_hits.total(),
                    current_5star_pity: latest
                        .map(current_5star_pity_after_record)
                        .unwrap_or_default(),
                    average_5star_pity: average_u64(&five_star_pity),
                    rate_up_5_count: counts.five_items.up,
                    off_rate_5_count: counts.five_items.off_rate,
                    not_applicable_rate_up_5_count: counts.five_items.not_applicable,
                    unknown_rate_up_5_count: counts.five_items.unknown,
                    fork_win_count: fork_win_stats.win_count,
                    fork_loss_count: fork_win_stats.loss_count,
                    fork_forced_up_count: fork_win_stats.forced_up_count,
                    fork_observed_25_75_win_rate: fork_win_stats.observed_win_rate(),
                    rate_up_4_count: counts.four_hits.up,
                    off_rate_4_count: counts.four_hits.off_rate,
                    not_applicable_rate_up_4_count: counts.four_hits.not_applicable,
                    unknown_rate_up_4_count: counts.four_hits.unknown,
                    average_roll_points_to_5star: average_i64(&roll_point_costs),
                    roll_point_cost_samples_5star: roll_point_costs.len() as u64,
                    latest_hit,
                },
            })
        })
        .collect::<Vec<_>>();

    summaries.sort_by(|left, right| {
        compare_latest_item_time_desc(
            left.latest_item_time.as_deref(),
            right.latest_item_time.as_deref(),
        )
    });
    summaries.into_iter().map(|row| row.summary).collect()
}

fn latest_item_time(records: &[SharedRecord]) -> Option<String> {
    records
        .iter()
        .filter_map(|record| record.time.as_deref())
        .max()
        .map(str::to_string)
}

fn compare_latest_item_time_desc(left: Option<&str>, right: Option<&str>) -> std::cmp::Ordering {
    match (left, right) {
        (Some(left), Some(right)) => right.cmp(left),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    }
}

fn time_stats(records: &[SharedRecord]) -> TimeStats {
    let mut monthly: BTreeMap<&str, BucketAccumulator> = BTreeMap::new();
    let mut daily: BTreeMap<&str, BucketAccumulator> = BTreeMap::new();
    let mut missing_time_records = 0;

    for record in records {
        if !record.derived.counts_as_pull {
            continue;
        }
        let monthly_bucket = record.time.as_deref().and_then(|time| date_bucket(time, 7));
        let daily_bucket = record
            .time
            .as_deref()
            .and_then(|time| date_bucket(time, 10));
        if monthly_bucket.is_none() || daily_bucket.is_none() {
            missing_time_records += 1;
        }
        if let Some(bucket) = monthly_bucket {
            monthly.entry(bucket).or_default().add(record);
        }
        if let Some(bucket) = daily_bucket {
            daily.entry(bucket).or_default().add(record);
        }
    }

    TimeStats {
        monthly: monthly
            .into_iter()
            .map(|(bucket, accumulator)| accumulator.into_summary(bucket.to_owned()))
            .collect(),
        daily: daily
            .into_iter()
            .map(|(bucket, accumulator)| accumulator.into_summary(bucket.to_owned()))
            .collect(),
        missing_time_records,
    }
}

#[derive(Default)]
struct RateCounts {
    up: u64,
    off_rate: u64,
    not_applicable: u64,
    unknown: u64,
}

impl RateCounts {
    fn add(&mut self, result: RateUpResult) {
        match result {
            RateUpResult::Up => self.up += 1,
            RateUpResult::OffRate => self.off_rate += 1,
            RateUpResult::NotApplicable => self.not_applicable += 1,
            RateUpResult::Unknown => self.unknown += 1,
        }
    }

    fn total(&self) -> u64 {
        self.up + self.off_rate + self.not_applicable + self.unknown
    }
}

#[derive(Default)]
struct SummaryCounts {
    roll_points: i64,
    known: u64,
    missing: u64,
    five_hits: u64,
    five_items: RateCounts,
    four_hits: RateCounts,
}

fn summary_counts(records: &[SharedRecord]) -> SummaryCounts {
    let mut counts = SummaryCounts::default();
    for record in records {
        let derived = &record.derived;
        if !derived.counts_as_pull {
            continue;
        }
        match record.reward.roll_points {
            Some(points) => {
                counts.roll_points += points;
                counts.known += 1;
            }
            None => counts.missing += 1,
        }
        if record.reward.rarity == Some(5) {
            counts.five_items.add(derived.rate_up_result);
        }
        match derived.hit_rarity {
            Some(5) => counts.five_hits += 1,
            Some(4) => counts.four_hits.add(derived.rate_up_result),
            _ => {}
        }
    }
    counts
}

#[derive(Default)]
struct RollPointCostInterval {
    total: i64,
    has_missing: bool,
}

impl RollPointCostInterval {
    fn add(&mut self, roll_points: Option<i64>) {
        match roll_points {
            Some(value) => self.total += value,
            None => self.has_missing = true,
        }
    }

    fn close_into(&mut self, costs: &mut Vec<i64>) {
        if !self.has_missing {
            costs.push(self.total);
        }
        *self = Self::default();
    }
}

fn roll_point_costs_to_5star<'a>(
    records: impl IntoIterator<Item = &'a SharedRecord>,
    banner_id: Option<&str>,
) -> Vec<i64> {
    let mut costs = Vec::new();
    let mut five_star_interval = RollPointCostInterval::default();
    for (record, after_gap) in scoped_pulls(records, banner_id) {
        five_star_interval.has_missing |= after_gap;
        five_star_interval.add(record.reward.roll_points);
        if record.derived.hit_rarity == Some(5) {
            if record.derived.pity_5_state != PityState::Exact {
                five_star_interval.has_missing = true;
            }
            five_star_interval.close_into(&mut costs);
        }
    }
    costs
}

fn average_4star_pity_from_display_refs<'a>(
    records: impl IntoIterator<Item = &'a SharedRecord>,
    banner_id: Option<&str>,
) -> Option<f64> {
    let mut intervals = Vec::new();
    let mut current = 0;
    for (record, after_gap) in scoped_pulls(records, banner_id) {
        if after_gap {
            current = 0;
        }
        if !record.detail {
            current = 0;
            continue;
        }
        current += 1;
        if matches!(record.derived.hit_rarity, Some(4 | 5)) {
            intervals.push(current);
            current = 0;
        }
    }
    average_u64(&intervals)
}

#[derive(Default)]
struct BucketAccumulator {
    total_pulls: u64,
    five_star_count: u64,
    four_star_count: u64,
    roll_points_total: i64,
    known_roll_point_records: u64,
    missing_roll_point_records: u64,
    five_star_pity: Vec<u64>,
}

impl BucketAccumulator {
    fn add(&mut self, record: &SharedRecord) {
        if !record.derived.counts_as_pull {
            return;
        }
        self.total_pulls += 1;
        match record.reward.roll_points {
            Some(roll_points) => {
                self.roll_points_total += roll_points;
                self.known_roll_point_records += 1;
            }
            None => self.missing_roll_point_records += 1,
        }
        match record.derived.hit_rarity {
            Some(5) => {
                self.five_star_count += 1;
                if record.derived.pity_5_state == PityState::Exact {
                    self.five_star_pity.push(record.derived.pity_5_before + 1);
                }
            }
            Some(4) => {
                self.four_star_count += 1;
            }
            _ => {}
        }
    }

    fn into_summary(self, bucket: String) -> TimeBucketSummary {
        TimeBucketSummary {
            bucket,
            total_pulls: self.total_pulls,
            five_star_count: self.five_star_count,
            four_star_count: self.four_star_count,
            roll_points_total: self.roll_points_total,
            known_roll_point_records: self.known_roll_point_records,
            missing_roll_point_records: self.missing_roll_point_records,
            average_5star_pity: average_u64(&self.five_star_pity),
        }
    }
}

fn is_focused_five_star_wall_record(record: &SharedRecord) -> bool {
    record.origin != RecordOrigin::Hidden
        && match record.pool_kind {
            PoolKind::ForkLottery => {
                record.derived.hit_rarity == Some(5)
                    && record.derived.rate_up_result == RateUpResult::Up
            }
            PoolKind::MonopolyLimited | PoolKind::MonopolyStandard => {
                record.reward.item_kind == ItemKind::Character && record.reward.rarity == Some(5)
            }
        }
}

fn hit_pity_distance(record: &SharedRecord, rarity: u8) -> Option<u64> {
    if !record.derived.counts_as_pull {
        return None;
    }
    if record.derived.hit_rarity != Some(rarity) {
        return None;
    }
    match rarity {
        5 if record.derived.pity_5_state == PityState::Exact => {
            Some(record.derived.pity_5_before + 1)
        }
        _ => None,
    }
}

fn latest_countable_record<'a>(
    records: &'a [SharedRecord],
    banner_id: Option<&str>,
) -> Option<&'a SharedRecord> {
    records
        .iter()
        .filter(|record| record.derived.counts_as_pull)
        .max_by_key(|record| scoped_pull_no(record, banner_id))
}

fn current_5star_pity_after_record(record: &SharedRecord) -> u64 {
    if record.derived.hit_rarity == Some(5) {
        0
    } else {
        record.derived.pity_5_after
    }
}

fn scoped_pull_no(record: &SharedRecord, banner_id: Option<&str>) -> Option<u64> {
    match banner_id {
        Some(_) => record.derived.pull_no_in_banner_occurrence,
        None => record.derived.pull_no_in_pool_kind,
    }
}

fn scoped_pulls<'a>(
    records: impl IntoIterator<Item = &'a SharedRecord>,
    banner_id: Option<&str>,
) -> impl Iterator<Item = (&'a SharedRecord, bool)> {
    let mut ordered = records
        .into_iter()
        .filter(|record| record.derived.counts_as_pull)
        .collect::<Vec<_>>();
    ordered.sort_by_key(|record| scoped_pull_no(record, banner_id));
    let mut previous = None;
    ordered.into_iter().map(move |record| {
        let pull_no = scoped_pull_no(record, banner_id);
        let after_gap = pull_no.is_some_and(|pull_no| pull_no > previous.unwrap_or(0) + 1);
        previous = pull_no;
        (record, after_gap)
    })
}

fn average_u64(values: &[u64]) -> Option<f64> {
    (!values.is_empty()).then(|| values.iter().sum::<u64>() as f64 / values.len() as f64)
}

fn average_i64(values: &[i64]) -> Option<f64> {
    (!values.is_empty()).then(|| values.iter().sum::<i64>() as f64 / values.len() as f64)
}

fn date_bucket(time: &str, len: usize) -> Option<&str> {
    let value = time.trim();
    match len {
        7 if value.len() >= 7 && is_valid_month_prefix(value) => Some(&value[..7]),
        10 if value.len() >= 10 && is_valid_day_prefix(value) => Some(&value[..10]),
        _ => None,
    }
}

fn is_valid_month_prefix(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() >= 7
        && bytes[0..4].iter().all(u8::is_ascii_digit)
        && bytes[4] == b'-'
        && bytes[5..7].iter().all(u8::is_ascii_digit)
}

fn is_valid_day_prefix(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() >= 10
        && is_valid_month_prefix(value)
        && bytes[7] == b'-'
        && bytes[8..10].iter().all(u8::is_ascii_digit)
}

#[derive(Default)]
struct ForkWinStats {
    win_count: u64,
    loss_count: u64,
    forced_up_count: u64,
}

impl ForkWinStats {
    fn observed_win_rate(&self) -> Option<f64> {
        let sample_count = self.win_count + self.loss_count;
        (sample_count > 0).then(|| self.win_count as f64 / sample_count as f64)
    }
}

fn fork_win_stats<'a>(records: impl IntoIterator<Item = &'a SharedRecord>) -> ForkWinStats {
    let mut stats = ForkWinStats::default();
    for record in records {
        if record.pool_kind != PoolKind::ForkLottery || record.derived.hit_rarity != Some(5) {
            continue;
        }
        match record.derived.rate_up_result {
            RateUpResult::Up if record.derived.fork_forced_up == Some(true) => {
                stats.forced_up_count += 1;
            }
            RateUpResult::Up => stats.win_count += 1,
            RateUpResult::OffRate => stats.loss_count += 1,
            RateUpResult::NotApplicable | RateUpResult::Unknown => {}
        }
    }
    stats
}
