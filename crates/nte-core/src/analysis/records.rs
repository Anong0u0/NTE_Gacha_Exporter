pub fn list_records(
    data: ProfileData<'_>,
    map: &MapData,
    filter: &RecordFilter,
) -> Result<RecordList, GuiError> {
    Ok(AnalysisSnapshot::new(data, map)?.list_records(filter))
}

pub fn record_position(
    data: ProfileData<'_>,
    map: &MapData,
    filter: &RecordFilter,
    row_id: &str,
) -> Result<Option<usize>, GuiError> {
    Ok(AnalysisSnapshot::new(data, map)?.record_position(filter, row_id))
}

struct FilteredRecords {
    filter: RecordFilter,
    indices: Arc<[usize]>,
}

impl AnalysisSnapshot<'_> {
    fn selected_records<'a>(&'a self, filter: &'a RecordFilter) -> SelectedRecords<'a> {
        let mut matcher = RecordMatcher::new(filter);
        let indices = if matcher.includes_all() {
            None
        } else {
            // Only the most recent filter survives. Paging and direction do not affect membership.
            let key = RecordFilter {
                offset: None,
                limit: None,
                sort_direction: None,
                ..filter.clone()
            };
            let mut cached = self.filtered.lock().expect("record filter lock poisoned");
            let entry = match cached.as_ref() {
                Some(entry) if entry.filter == key => entry,
                _ => {
                    let indices = self
                        .timeline
                        .records
                        .iter()
                        .enumerate()
                        .filter_map(|(index, record)| matcher.matches(record).then_some(index))
                        .collect();
                    cached.insert(FilteredRecords {
                        filter: key,
                        indices,
                    })
                }
            };
            Some(Arc::clone(&entry.indices))
        };
        SelectedRecords {
            timeline: &self.timeline,
            descending: filter.sort_direction.unwrap_or_default() == SortDirection::Desc,
            indices,
            matcher,
        }
    }

    pub fn list_records(&self, filter: &RecordFilter) -> RecordList {
        let selected = self.selected_records(filter);
        let total = selected.len();
        let limit = filter.limit.unwrap_or(200).min(1000) as usize;
        let offset = filter.offset.unwrap_or(0) as usize;
        let end = offset.saturating_add(limit).min(total);
        let records = |position| RecordRow::Record {
            record: selected.record(position).clone(),
        };
        let mut rows = Vec::with_capacity(end.saturating_sub(offset));
        let mut cursor = offset;
        for (before, row) in selected.extras() {
            // Extras follow the preceding visible record, or lead the first page.
            if before > end {
                break;
            }
            if before <= offset && offset != 0 {
                continue;
            }
            rows.extend((cursor..before).map(records));
            rows.push(row.into_row());
            cursor = before;
        }
        rows.extend((cursor..end).map(records));
        RecordList {
            total: total as u64,
            rows,
        }
    }

    pub fn record_position(&self, filter: &RecordFilter, row_id: &str) -> Option<usize> {
        // A jump can use a different filter from the open page. Only count matches
        // before the target, leaving the existing page index intact.
        let records = &self.timeline.records;
        let descending = filter.sort_direction.unwrap_or_default() == SortDirection::Desc;
        let target = |record: &SharedRecord| record.record_id == row_id;
        let index = if descending {
            records.iter().rposition(target)
        } else {
            records.iter().position(target)
        };
        if let Some(index) = index {
            let mut matcher = RecordMatcher::new(filter);
            if !matcher.matches(&records[index]) {
                return None;
            }
            let before = if descending {
                &records[index + 1..]
            } else {
                &records[..index]
            };
            return Some(if matcher.includes_all() {
                before.len()
            } else {
                before
                    .iter()
                    .filter(|record| matcher.matches(record))
                    .count()
            });
        }
        self.selected_records(filter)
            .extras()
            .find(|(_, row)| row.id() == row_id)
            .map(|(before, _)| before.saturating_sub(1))
    }

    pub fn record_filter_options(&self) -> RecordFilterOptions {
        record_filter_options_from_display_records(&self.timeline.records, self.map)
    }
}

struct SelectedRecords<'a> {
    timeline: &'a Timeline,
    descending: bool,
    indices: Option<Arc<[usize]>>,
    matcher: RecordMatcher<'a>,
}

impl SelectedRecords<'_> {
    fn len(&self) -> usize {
        self.indices
            .as_ref()
            .map_or(self.timeline.records.len(), |indices| indices.len())
    }

    fn record(&self, position: usize) -> &SharedRecord {
        let index = if self.descending {
            self.len() - 1 - position
        } else {
            position
        };
        &self.timeline.records[self
            .indices
            .as_ref()
            .map_or(index, |indices| indices[index])]
    }

    // Locate gaps in the filtered timeline without walking all records on each page.
    fn extras(&self) -> impl Iterator<Item = (usize, ExtraRow<'_>)> {
        let filter = self.matcher.filter;
        let total = self.len();
        let mut gaps = self.timeline.gaps.iter().filter_map(move |gap| {
            if !self.matcher.matches_no_detail(&gap.row) {
                return None;
            }
            let before = self.indices.as_ref().map_or(gap.before, |indices| {
                indices.partition_point(|&index| index < gap.before)
            });
            Some((
                if self.descending {
                    total - before
                } else {
                    before
                },
                ExtraRow::NoDetail(&gap.row),
            ))
        });
        let mut current = self
            .timeline
            .pools
            .values()
            .filter(|pool| {
                pool.set.is_some()
                    && !self.matcher.has_item_conditions()
                    && filter.banner_occurrence_ids.is_empty()
                    && filter.pool_kind.is_none_or(|kind| kind == pool.pool_kind)
            })
            .map(move |pool| {
                (
                    if self.descending { 0 } else { total },
                    ExtraRow::CurrentPity(pool),
                )
            });
        std::iter::from_fn(move || {
            if self.descending {
                current.next().or_else(|| gaps.next_back())
            } else {
                gaps.next().or_else(|| current.next())
            }
        })
    }
}

enum ExtraRow<'a> {
    NoDetail(&'a NoDetailRow),
    CurrentPity(&'a PoolState),
}

impl ExtraRow<'_> {
    fn id(&self) -> Cow<'_, str> {
        match self {
            Self::NoDetail(row) => Cow::Borrowed(&row.id),
            Self::CurrentPity(pool) => Cow::Owned(current_row_id(pool.pool_kind)),
        }
    }

    fn into_row(self) -> RecordRow {
        match self {
            Self::NoDetail(row) => RecordRow::NoDetail(Box::new(row.clone())),
            Self::CurrentPity(pool) => RecordRow::CurrentPity(pool.current_row()),
        }
    }
}

struct RecordMatcher<'a> {
    filter: &'a RecordFilter,
    search: Option<String>,
    search_text: String,
    date_from: Option<Cow<'a, str>>,
    date_to: Option<String>,
}

impl<'a> RecordMatcher<'a> {
    fn new(filter: &'a RecordFilter) -> Self {
        Self {
            filter,
            search_text: String::new(),
            search: filter
                .search
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_ascii_lowercase),
            date_from: filter
                .date_from
                .as_deref()
                .map(date_start)
                .filter(|value| !value.is_empty()),
            date_to: filter
                .date_to
                .as_deref()
                .map(date_end)
                .filter(|value| !value.is_empty()),
        }
    }

    fn includes_all(&self) -> bool {
        self.filter.pool_kind.is_none()
            && self.filter.banner_occurrence_ids.is_empty()
            && self.date_from.is_none()
            && self.date_to.is_none()
            && !self.has_item_conditions()
    }

    fn matches_scope(
        &self,
        pool_kind: PoolKind,
        occurrence_id: Option<&str>,
        time: Option<&str>,
    ) -> bool {
        let filter = self.filter;
        if filter.pool_kind.is_some_and(|expected| expected != pool_kind) {
            return false;
        }
        if !filter.banner_occurrence_ids.is_empty()
            && !occurrence_id.is_some_and(|occurrence_id| {
                filter
                    .banner_occurrence_ids
                    .iter()
                    .any(|id| id == occurrence_id)
            })
        {
            return false;
        }
        if self.date_from.is_none() && self.date_to.is_none() {
            return true;
        }
        let Some(time) = time.map(date_start) else {
            return false;
        };
        self.date_from
            .as_deref()
            .is_none_or(|from| time.as_ref() >= from)
            && self.date_to.as_deref().is_none_or(|to| time.as_ref() <= to)
    }

    fn has_item_conditions(&self) -> bool {
        let filter = self.filter;
        !(filter.rarities.is_empty()
            && filter.focused_rarities.is_empty()
            && filter.rate_up_results.is_empty()
            && filter.roll_buckets.is_empty()
            && filter.item_kinds.is_empty()
            && filter.fork_result_marks.is_empty()
            && filter.fork_pity_badges.is_empty()
            && filter.origins.is_empty()
            && self.search.is_none())
    }

    fn matches_no_detail(&self, row: &NoDetailRow) -> bool {
        !self.has_item_conditions()
            && self.matches_scope(
                row.pool_kind,
                row.banner_occurrence.occurrence_id.as_deref(),
                row.time.as_deref(),
            )
    }

    fn matches(&mut self, display: &SharedRecord) -> bool {
        let filter = self.filter;
        self.matches_scope(
            display.pool_kind,
            display.derived.banner_occurrence_id.as_deref(),
            display.time.as_deref(),
        ) && (filter.rarities.is_empty()
            || filter
                .rarities
                .iter()
                .any(|rarity| display.reward.rarity == Some(*rarity)))
            && (filter.focused_rarities.is_empty()
                || filter
                    .focused_rarities
                    .iter()
                    .any(|rarity| matches_focused_rarity(display, *rarity)))
            && (filter.rate_up_results.is_empty()
                || filter
                    .rate_up_results
                    .contains(&display.derived.rate_up_result))
            && (filter.roll_buckets.is_empty()
                || filter.roll_buckets.contains(&display.reward.roll_bucket))
            && (filter.item_kinds.is_empty()
                || filter.item_kinds.contains(&display.reward.item_kind))
            && (filter.origins.is_empty() || filter.origins.contains(&display.origin))
            && (filter.fork_result_marks.is_empty()
                || display
                    .reward
                    .fork_result_mark
                    .as_ref()
                    .is_some_and(|mark| filter.fork_result_marks.contains(mark)))
            && (filter.fork_pity_badges.is_empty()
                || display
                    .derived
                    .pity_badge
                    .as_ref()
                    .is_some_and(|badge| filter.fork_pity_badges.contains(badge)))
            && self
                .search
                .as_deref()
                .is_none_or(|search| matches_search(display, search, &mut self.search_text))
    }
}

fn matches_search(display: &SharedRecord, query: &str, text: &mut String) -> bool {
    text.clear();
    text.push_str(&display.record_id);
    for field in [
        display.record_type.as_str(),
        &display.reward.item_id,
        &display.reward.item_name,
        &display.pool_id,
        &display.pool_label,
        display
            .derived
            .banner_source_id
            .as_deref()
            .unwrap_or_default(),
        display
            .derived
            .banner_occurrence_id
            .as_deref()
            .unwrap_or_default(),
        display.banner_source.title.as_deref().unwrap_or_default(),
        rate_up_result_key(display.derived.rate_up_result),
        display.derived.rule.rule_id.as_deref().unwrap_or_default(),
    ] {
        text.push(' ');
        text.push_str(field);
    }
    text.make_ascii_lowercase();
    text.contains(query)
}

fn matches_focused_rarity(display: &SharedRecord, rarity: u8) -> bool {
    match rarity {
        5 => is_focused_five_star_wall_record(display),
        3 | 4 => display.derived.hit_rarity == Some(rarity),
        _ => false,
    }
}

pub fn record_filter_options(
    data: ProfileData<'_>,
    map: &MapData,
) -> Result<RecordFilterOptions, GuiError> {
    Ok(AnalysisSnapshot::new(data, map)?.record_filter_options())
}

fn record_filter_options_from_display_records(
    records: &[SharedRecord],
    map: &MapData,
) -> RecordFilterOptions {
    struct BannerOptionAccumulator<'a> {
        option: RecordBannerOption,
        latest_item_time: Option<&'a str>,
    }

    let mut occurrences: BTreeMap<&str, BannerOptionAccumulator> = BTreeMap::new();
    let mut roll_buckets: HashMap<RollBucket, u64> = HashMap::new();
    let mut item_kinds: HashMap<ItemKind, u64> = HashMap::new();

    for record in records {
        *roll_buckets.entry(record.reward.roll_bucket).or_default() += 1;
        *item_kinds.entry(record.reward.item_kind).or_default() += 1;
        if let Some(occurrence_id) = record.derived.banner_occurrence_id.as_ref() {
            occurrences
                .entry(occurrence_id)
                .and_modify(|accumulator| {
                    accumulator.option.count += 1;
                    if accumulator.latest_item_time < record.time.as_deref() {
                        accumulator.latest_item_time = record.time.as_deref();
                    }
                })
                .or_insert_with(|| BannerOptionAccumulator {
                    latest_item_time: record.time.as_deref(),
                    option: RecordBannerOption {
                        occurrence_id: occurrence_id.to_string(),
                        source_id: record
                            .derived
                            .banner_source_id
                            .as_deref()
                            .unwrap_or_default()
                            .to_owned(),
                        resolution_source: record.banner_occurrence.resolution_source,
                        pool_kind: record.pool_kind,
                        resolution_issue: record.banner_source.resolution_issue,
                        title: banner_occurrence_title(record),
                        active_from: record.banner_occurrence.active_from.clone(),
                        active_until: record.banner_occurrence.active_until.clone(),
                        count: 1,
                    },
                });
        }
    }

    let mut occurrences = occurrences.into_values().collect::<Vec<_>>();
    occurrences.sort_by(|left, right| {
        compare_latest_item_time_desc(left.latest_item_time, right.latest_item_time)
    });
    let banner_occurrences = occurrences
        .into_iter()
        .map(|accumulator| accumulator.option)
        .collect();

    RecordFilterOptions {
        banner_occurrences,
        roll_buckets: roll_bucket_order()
            .iter()
            .map(|bucket| RecordRollBucketOption {
                bucket: *bucket,
                count: *roll_buckets.get(bucket).unwrap_or(&0),
            })
            .collect(),
        item_kinds: item_kind_order()
            .iter()
            .map(|item_kind| RecordItemKindOption {
                item_kind: *item_kind,
                label: map.item_kind_label(*item_kind),
                count: *item_kinds.get(item_kind).unwrap_or(&0),
            })
            .collect(),
    }
}

fn roll_bucket_order() -> &'static [RollBucket] {
    &[
        RollBucket::Gift,
        RollBucket::Sleep,
        RollBucket::One,
        RollBucket::Two,
        RollBucket::Three,
        RollBucket::Four,
        RollBucket::Five,
        RollBucket::Six,
        RollBucket::NotApplicable,
    ]
}

fn item_kind_order() -> &'static [ItemKind] {
    &[
        ItemKind::Character,
        ItemKind::Fork,
        ItemKind::Fashion,
        ItemKind::Glider,
        ItemKind::Inventory,
        ItemKind::VehicleModule,
        ItemKind::Unknown,
    ]
}

fn banner_occurrence_title(record: &SharedRecord) -> String {
    let base = record
        .banner_source
        .title
        .as_deref()
        .or(record.derived.banner_source_id.as_deref())
        .or(record.derived.banner_occurrence_id.as_deref())
        .unwrap_or_default();
    record
        .banner_occurrence
        .active_from
        .as_deref()
        .and_then(|value| value.get(..10))
        .map_or_else(|| base.to_owned(), |date| format!("{base} · {date}"))
}

fn rate_up_result_key(result: RateUpResult) -> &'static str {
    match result {
        RateUpResult::Up => "up",
        RateUpResult::OffRate => "off_rate",
        RateUpResult::NotApplicable => "not_applicable",
        RateUpResult::Unknown => "unknown",
    }
}

fn date_start(value: &str) -> Cow<'_, str> {
    let value = value.trim();
    if value.len() == 10 {
        Cow::Owned(format!("{value} 00:00:00"))
    } else {
        Cow::Borrowed(value)
    }
}

fn date_end(value: &str) -> String {
    let value = value.trim();
    if value.len() == 10 {
        format!("{value} 23:59:59")
    } else {
        value.to_string()
    }
}
