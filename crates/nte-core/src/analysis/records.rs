pub fn list_records(
    data: ProfileData<'_>,
    map: &MapData,
    filter: &RecordFilter,
) -> Result<RecordList, GuiError> {
    Ok(record_page_from_timeline(&build_timeline(data, map)?, filter))
}

pub fn record_position(
    data: ProfileData<'_>,
    map: &MapData,
    filter: &RecordFilter,
    row_id: &str,
) -> Result<Option<usize>, GuiError> {
    let timeline = build_timeline(data, map)?;
    let page = PageItems::new(&timeline, filter);
    if page.head.iter().any(|row| row.id() == row_id) {
        return Ok(Some(0));
    }
    Ok(page.items.iter().position(|(record, attached)| {
        std::iter::once(record)
            .chain(attached)
            .any(|row| row.id() == row_id)
    }))
}

enum PageRow<'a> {
    Record(&'a DisplayRecord),
    NoDetail(&'a NoDetailRow),
    CurrentPity(&'a PoolState),
}

impl PageRow<'_> {
    fn id(&self) -> Cow<'_, str> {
        match self {
            Self::Record(record) => Cow::Borrowed(&record.record_id),
            Self::NoDetail(row) => Cow::Borrowed(&row.id),
            Self::CurrentPity(pool) => Cow::Owned(current_row_id(pool.pool_kind)),
        }
    }
}

struct PageItems<'a> {
    head: Vec<PageRow<'a>>,
    items: Vec<(PageRow<'a>, Vec<PageRow<'a>>)>,
}

impl<'a> PageItems<'a> {
    fn new(timeline: &'a Timeline, filter: &RecordFilter) -> Self {
        let matcher = RecordMatcher::new(filter);
        let mut body = Vec::new();
        let mut gaps = timeline.gaps.iter().peekable();
        for (index, record) in timeline.records.iter().enumerate() {
            while let Some(gap) = gaps.next_if(|gap| gap.before == index) {
                if matcher.matches_no_detail(&gap.row) {
                    body.push(PageRow::NoDetail(&gap.row));
                }
            }
            if matcher.matches(record) {
                body.push(PageRow::Record(record));
            }
        }
        let current = timeline
            .pools
            .values()
            .filter(|pool| {
                !matcher.has_item_conditions()
                    && filter.banner_occurrence_ids.is_empty()
                    && pool.set.is_some()
                    && filter.pool_kind.is_none_or(|kind| kind == pool.pool_kind)
            })
            .map(PageRow::CurrentPity);
        let ordered = match filter.sort_direction.unwrap_or_default() {
            SortDirection::Asc => body.into_iter().chain(current).collect::<Vec<_>>(),
            SortDirection::Desc => current.chain(body.into_iter().rev()).collect(),
        };
        let mut page = Self {
            head: Vec::new(),
            items: Vec::new(),
        };
        for row in ordered {
            match (row, page.items.last_mut()) {
                (row @ PageRow::Record(_), _) => page.items.push((row, Vec::new())),
                (row, Some((_, attached))) => attached.push(row),
                (row, None) => page.head.push(row),
            }
        }
        page
    }
}

fn record_page_from_timeline(timeline: &Timeline, filter: &RecordFilter) -> RecordList {
    let PageItems { head, items } = PageItems::new(timeline, filter);
    let limit = filter.limit.unwrap_or(200).min(1000) as usize;
    let offset = filter.offset.unwrap_or(0) as usize;
    let total = items.len() as u64;
    let page = items
        .into_iter()
        .skip(offset)
        .take(limit)
        .flat_map(|(record, attached)| std::iter::once(record).chain(attached));
    RecordList {
        total,
        rows: (offset == 0)
            .then_some(head)
            .into_iter()
            .flatten()
            .chain(page)
            .map(|row| match row {
                PageRow::Record(record) => RecordRow::Record {
                    record: Box::new(record.clone()),
                },
                PageRow::NoDetail(row) => RecordRow::NoDetail(Box::new((*row).clone())),
                PageRow::CurrentPity(pool) => RecordRow::CurrentPity(pool.current_row()),
            })
            .collect(),
    }
}

struct RecordMatcher<'a> {
    filter: &'a RecordFilter,
    search: Option<String>,
    date_from: Option<String>,
    date_to: Option<String>,
}

impl<'a> RecordMatcher<'a> {
    fn new(filter: &'a RecordFilter) -> Self {
        Self {
            filter,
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
        self.date_from.as_deref().is_none_or(|from| time.as_str() >= from)
            && self.date_to.as_deref().is_none_or(|to| time.as_str() <= to)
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

    fn matches(&self, display: &DisplayRecord) -> bool {
        let filter = self.filter;
        self.matches_scope(
            display.pool_kind,
            display.derived.banner_occurrence_id.as_deref(),
            display.time.as_deref(),
        ) && (filter.rarities.is_empty()
            || filter
                .rarities
                .iter()
                .any(|rarity| display.rarity == Some(*rarity)))
            && (filter.focused_rarities.is_empty()
                || filter
                    .focused_rarities
                    .iter()
                    .any(|rarity| matches_focused_rarity(display, *rarity)))
            && (filter.rate_up_results.is_empty()
                || filter
                    .rate_up_results
                    .contains(&display.derived.rate_up_result))
            && (filter.roll_buckets.is_empty() || filter.roll_buckets.contains(&display.roll_bucket))
            && (filter.item_kinds.is_empty() || filter.item_kinds.contains(&display.item_kind))
            && (filter.origins.is_empty() || filter.origins.contains(&display.origin))
            && (filter.fork_result_marks.is_empty()
                || display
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
                .is_none_or(|search| record_search_text(display).contains(search))
    }
}

fn record_search_text(display: &DisplayRecord) -> String {
    let lower = |value: Option<&str>| value.unwrap_or_default().to_ascii_lowercase();
    format!(
        "{} {} {} {} {} {} {} {} {} {} {}",
        display.record_id.to_ascii_lowercase(),
        display.record_type.to_ascii_lowercase(),
        display.item_id.to_ascii_lowercase(),
        display.item_name.to_ascii_lowercase(),
        display.pool_id.to_ascii_lowercase(),
        display.pool_label.to_ascii_lowercase(),
        lower(display.derived.banner_source_id.as_deref()),
        lower(display.derived.banner_occurrence_id.as_deref()),
        lower(display.banner_source.title.as_deref()),
        rate_up_result_key(display.derived.rate_up_result),
        lower(display.derived.rule.rule_id.as_deref())
    )
}

fn matches_focused_rarity(display: &DisplayRecord, rarity: u8) -> bool {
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
    Ok(record_filter_options_from_display_records(
        &build_timeline(data, map)?.records,
        map,
    ))
}

fn record_filter_options_from_display_records(
    records: &[DisplayRecord],
    map: &MapData,
) -> RecordFilterOptions {
    struct BannerOptionAccumulator {
        option: RecordBannerOption,
        latest_item_time: Option<String>,
    }

    let mut occurrences: BTreeMap<String, BannerOptionAccumulator> = BTreeMap::new();
    let mut roll_buckets: HashMap<RollBucket, u64> = HashMap::new();
    let mut item_kinds: HashMap<ItemKind, u64> = HashMap::new();

    for record in records {
        *roll_buckets.entry(record.roll_bucket).or_default() += 1;
        *item_kinds.entry(record.item_kind).or_default() += 1;
        if let Some(occurrence_id) = record.derived.banner_occurrence_id.as_ref() {
            occurrences
                .entry(occurrence_id.clone())
                .and_modify(|accumulator| {
                    accumulator.option.count += 1;
                    if accumulator.latest_item_time.as_deref() < record.time.as_deref() {
                        accumulator.latest_item_time = record.time.clone();
                    }
                })
                .or_insert_with(|| BannerOptionAccumulator {
                    latest_item_time: record.time.clone(),
                    option: RecordBannerOption {
                        occurrence_id: occurrence_id.clone(),
                        source_id: record
                            .derived
                            .banner_source_id
                            .clone()
                            .unwrap_or_default(),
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
        compare_latest_item_time_desc(
            left.latest_item_time.as_deref(),
            right.latest_item_time.as_deref(),
        )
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

fn banner_occurrence_title(record: &DisplayRecord) -> String {
    let base = record
        .banner_source
        .title
        .clone()
        .or_else(|| record.derived.banner_source_id.clone())
        .or_else(|| record.derived.banner_occurrence_id.clone())
        .unwrap_or_default();
    record
        .banner_occurrence
        .active_from
        .as_deref()
        .and_then(|value| value.get(..10))
        .map_or(base.clone(), |date| format!("{base} · {date}"))
}

fn rate_up_result_key(result: RateUpResult) -> &'static str {
    match result {
        RateUpResult::Up => "up",
        RateUpResult::OffRate => "off_rate",
        RateUpResult::NotApplicable => "not_applicable",
        RateUpResult::Unknown => "unknown",
    }
}

fn date_start(value: &str) -> String {
    let value = value.trim();
    if value.len() == 10 {
        format!("{value} 00:00:00")
    } else {
        value.to_string()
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
