use super::*;
use crate::{RecordFilter, RecordRow, SortDirection, list_records, record_position};

fn data<'a>(records: &'a [InternalRecord], user: &'a UserData) -> ProfileData<'a> {
    ProfileData {
        records,
        user,
        today: TODAY,
    }
}

fn map() -> MapData {
    load_map("zh-Hant").expect("map should load")
}

#[test]
fn hidden_five_stars_leave_the_wall() {
    let records = [
        limited("k1", "1010", "2026-05-01 10:00:00"),
        limited("k2", "fork_dustbin", "2026-05-02 10:00:00"),
        limited("k3", "1052", "2026-05-03 10:00:00"),
        limited("k4", "fork_dustbin", "2026-05-04 10:00:00"),
        limited("k5", "1004", "2026-05-05 10:00:00"),
    ];
    let user = UserData {
        hidden: ["k3".to_string()].into(),
        ..UserData::default()
    };

    let detail = pool_kind_detail(data(&records, &user), &map(), PoolKind::MonopolyLimited)
        .expect("detail should build");

    let wall = detail
        .five_star_wall_history
        .iter()
        .map(|hit| {
            let id = hit.record.record_id.as_str();
            (id, hit.five_star_distance, hit.pity_distance)
        })
        .collect::<Vec<_>>();
    assert_eq!(wall, [("k5", 3, 3), ("k1", 1, 1)]);
    assert!(detail.five_star_wall.all.cost.is_none());
    assert_eq!(detail.five_star_wall.all.actual[0].distance, 3);
    let latest = detail
        .summary
        .latest_5star_any
        .expect("k5 is the latest 5★");
    assert_eq!(latest.record_id, "k5");
}

#[test]
fn focused_distance_carries_the_least_known_state_it_spans() {
    let records = [
        fork("f1", "fork_Arachne", "2026-06-01 10:00:00"),
        fork("f2", "fork_dustbin", "2026-06-02 10:00:00"),
        fork("f3", "fork_Rose", "2026-06-03 10:00:00"),
        fork("f4", "fork_dustbin", "2026-06-04 10:00:00"),
        fork("f5", "fork_Rose", "2026-06-05 10:00:00"),
    ];
    let user = UserData::default();

    let detail = pool_kind_detail(data(&records, &user), &map(), PoolKind::ForkLottery)
        .expect("detail should build");

    let focused = detail
        .five_star_wall_history
        .iter()
        .map(|hit| {
            let id = hit.record.record_id.as_str();
            (id, hit.focused_distance, hit.focused_state)
        })
        .collect::<Vec<_>>();
    assert_eq!(
        focused,
        [
            ("f5", Some(2), Some(PityState::Exact)),
            ("f3", Some(3), Some(PityState::AtLeast)),
            ("f1", None, None),
        ]
    );
    let cost = detail.five_star_wall.focused.cost.unwrap();
    assert_eq!(cost.len(), 1);
    assert_eq!(cost[0].hits, [0, 1]);
    assert_eq!(cost[0].state, PityState::AtLeast);
    assert_eq!(cost[0].distance, 10);
    assert_eq!(detail.five_star_wall.all.cost.unwrap()[0].hits, [0, 1, 2]);
}

#[test]
fn ten_pull_cost_splits_at_the_previous_banner_boundary_once() {
    let records = (1..=13)
        .map(|i| {
            let id = format!("f{i}");
            if i <= 10 {
                game(
                    &id,
                    "ForkLottery_Nanali",
                    "fork_dustbin",
                    &format!("2026-05-03 10:00:{i:02}"),
                )
            } else {
                fork(&id, "fork_Rose", &format!("2026-06-03 10:00:{i:02}"))
            }
        })
        .collect::<Vec<_>>();
    let user = UserData::default();
    let map = map();
    let occurrence_id = build(&records, &user).records[10]
        .derived
        .banner_occurrence_id
        .clone()
        .unwrap();
    let detail = crate::dashboard_selection_detail(
        data(&records, &user),
        &map,
        &crate::DashboardSelection::BannerOccurrence {
            pool_kind: PoolKind::ForkLottery,
            occurrence_id: occurrence_id.to_string(),
        },
    )
    .unwrap();
    let wall = detail.five_star_wall.all;
    assert_eq!(
        wall.actual[2].split,
        Some(crate::BannerPullSplit {
            current: 1,
            other: 10
        })
    );
    let cost = wall.cost.unwrap();
    assert_eq!(cost.len(), 1);
    assert_eq!(cost[0].hits, [0, 1, 2]);
    assert_eq!(cost[0].distance, 20);
    assert_eq!(
        cost[0].split,
        Some(crate::BannerPullSplit {
            current: 10,
            other: 10
        })
    );
}

#[test]
fn a_date_filter_keeps_date_only_records_of_that_day() {
    let records = [
        limited("g1", "1010", "2026-05-01 10:00:00"),
        limited("g2", "fork_dustbin", "2026-05-09 10:00:00"),
    ];
    let pool = PoolKind::MonopolyLimited;
    let user = user_with(vec![
        manual("m1", pool, "fork_dustbin", Some("2026-05-08")),
        with_pulls(manual("m2", pool, "1003", Some("2026-05-08")), 10),
    ]);
    let filter = RecordFilter {
        date_from: Some("2026-05-08".to_string()),
        date_to: Some("2026-05-08".to_string()),
        ..RecordFilter::default()
    };

    let list = list_records(data(&records, &user), &map(), &filter).expect("list should build");

    let rows = list
        .rows
        .iter()
        .map(|row| match row {
            RecordRow::Record { record } => record.record_id.to_string(),
            RecordRow::NoDetail(row) => row.id.clone(),
            RecordRow::CurrentPity(row) => row.id.clone(),
        })
        .collect::<Vec<_>>();
    assert_eq!(rows, ["m2", "m1", "gap:m2"]);
}

#[test]
fn current_pity_rows_appear_only_where_the_user_set_one() {
    let records = [
        limited("g1", "1010", "2026-05-01 10:00:00"),
        fork("f1", "fork_dustbin", "2026-06-01 10:00:00"),
    ];
    let current = |user: &UserData| {
        list_records(data(&records, user), &map(), &RecordFilter::default())
            .expect("list should build")
            .rows
            .into_iter()
            .filter_map(|row| match row {
                RecordRow::CurrentPity(row) => Some(row.id),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let set = UserData {
        current_pity: [(
            PoolKind::ForkLottery,
            CurrentPity {
                five: 5,
                four: None,
            },
        )]
        .into(),
        ..UserData::default()
    };

    assert!(current(&UserData::default()).is_empty());
    assert_eq!(current(&set), ["current:fork_lottery"]);
}

#[test]
fn record_position_counts_record_rows_of_the_filtered_list() {
    let records = [
        limited("g1", "1010", "2026-05-01 10:00:00"),
        limited("g2", "fork_dustbin", "2026-05-02 10:00:00"),
        limited("g3", "fork_dustbin", "2026-05-03 10:00:00"),
        fork("f1", "fork_dustbin", "2026-06-01 10:00:00"),
    ];
    let user = UserData::default();
    let position = |filter: RecordFilter, id: &str| {
        let filter = RecordFilter {
            offset: Some(2),
            limit: Some(1),
            ..filter
        };
        record_position(data(&records, &user), &map(), &filter, id).expect("position")
    };
    let limited_only = RecordFilter {
        pool_kind: Some(PoolKind::MonopolyLimited),
        ..RecordFilter::default()
    };

    assert_eq!(position(RecordFilter::default(), "g2"), Some(2));
    assert_eq!(position(limited_only.clone(), "g2"), Some(1));
    let ascending = RecordFilter {
        sort_direction: Some(SortDirection::Asc),
        ..limited_only.clone()
    };
    assert_eq!(position(ascending, "g3"), Some(2));
    assert_eq!(position(limited_only, "f1"), None);
}

#[test]
fn filtered_pages_follow_direction_and_changed_membership_in_one_snapshot() {
    let records = [
        limited("g1", "1010", "2026-05-01 10:00:00"),
        limited("g2", "fork_dustbin", "2026-05-02 10:00:00"),
        limited("g3", "fork_dustbin", "2026-05-03 10:00:00"),
    ];
    let map = map();
    let snapshot =
        crate::AnalysisSnapshot::new(data(&records, &UserData::default()), &map).unwrap();
    let page = |query: &str, offset, direction| {
        let result = snapshot.list_records(&RecordFilter {
            search: Some(query.into()),
            sort_direction: Some(direction),
            limit: Some(1),
            offset: Some(offset),
            ..RecordFilter::default()
        });
        let [RecordRow::Record { record }] = result.rows.as_slice() else {
            panic!("expected one record");
        };
        (result.total, record.record_id.to_string())
    };
    assert_eq!(page("DUSTBIN", 0, SortDirection::Desc), (2, "g3".into()));
    assert_eq!(page("DUSTBIN", 1, SortDirection::Desc), (2, "g2".into()));
    assert_eq!(page("DUSTBIN", 0, SortDirection::Asc), (2, "g2".into()));
    assert_eq!(page("1010", 0, SortDirection::Asc), (1, "g1".into()));
}

#[test]
fn date_only_five_stars_of_an_import_batch_keep_their_day_order() {
    let records = [limited("g1", "fork_dustbin", "2026-05-02 10:00:00")];
    let pool = PoolKind::MonopolyLimited;
    let order = |batch: Option<&str>| {
        let record = ManualRecord {
            batch: batch.map(str::to_string),
            ..manual("m1", pool, "1010", Some("2026-05-02"))
        };
        ids(&build(&records, &user_with(vec![record])), pool)
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()
    };

    assert_eq!(order(None), ["g1", "m1"]);
    assert_eq!(order(Some("b1")), ["m1", "g1"]);
}

#[test]
fn record_position_places_no_detail_and_current_rows_on_their_page() {
    let records = [
        limited("g1", "1010", "2026-05-01 10:00:00"),
        limited("g2", "fork_dustbin", "2026-05-09 10:00:00"),
    ];
    let pool = PoolKind::MonopolyLimited;
    let user = UserData {
        current_pity: [(
            pool,
            CurrentPity {
                five: 5,
                four: None,
            },
        )]
        .into(),
        ..user_with(vec![
            manual("m1", pool, "fork_dustbin", Some("2026-05-08")),
            with_pulls(manual("m2", pool, "1003", Some("2026-05-08")), 10),
        ])
    };
    let position = |sort_direction, pool_kind, id: &str| {
        let filter = RecordFilter {
            sort_direction: Some(sort_direction),
            pool_kind,
            ..RecordFilter::default()
        };
        record_position(data(&records, &user), &map(), &filter, id).expect("position")
    };
    let rows = list_records(data(&records, &user), &map(), &RecordFilter::default())
        .expect("list should build")
        .rows
        .iter()
        .map(|row| match row {
            RecordRow::Record { record } => record.record_id.to_string(),
            RecordRow::NoDetail(row) => row.id.clone(),
            RecordRow::CurrentPity(row) => row.id.clone(),
        })
        .collect::<Vec<_>>();
    assert_eq!(
        rows,
        ["current:monopoly_limited", "g2", "m2", "m1", "gap:m2", "g1"]
    );

    for direction in [SortDirection::Desc, SortDirection::Asc] {
        let mut pages = Vec::new();
        for offset in 0..4 {
            let filter = RecordFilter {
                sort_direction: Some(direction),
                offset: Some(offset),
                limit: Some(1),
                ..RecordFilter::default()
            };
            let page = list_records(data(&records, &user), &map(), &filter).unwrap();
            assert_eq!(page.total, 4);
            for row in page.rows {
                let id = match row {
                    RecordRow::Record { record } => record.record_id.to_string(),
                    RecordRow::NoDetail(row) => row.id,
                    RecordRow::CurrentPity(row) => row.id,
                };
                assert_eq!(position(direction, None, &id), Some(offset as usize));
                pages.push(id);
            }
        }
        let mut expected = rows.clone();
        if direction == SortDirection::Asc {
            expected.reverse();
        }
        assert_eq!(pages, expected);
    }

    // Removing the first record moves the gap to the head of the first page.
    let map = map();
    let snapshot = crate::AnalysisSnapshot::new(data(&records, &user), &map).unwrap();
    let mut filter = RecordFilter {
        date_from: Some("2026-05-08".into()),
        sort_direction: Some(SortDirection::Asc),
        limit: Some(1),
        ..RecordFilter::default()
    };
    let first = snapshot.list_records(&filter);
    assert_eq!(first.total, 3);
    assert!(
        matches!(&first.rows[..], [RecordRow::NoDetail(gap), RecordRow::Record { .. }] if gap.id == "gap:m2")
    );
    assert_eq!(snapshot.record_position(&filter, "gap:m2"), Some(0));
    filter.sort_direction = Some(SortDirection::Desc);
    filter.offset = Some(2);
    let last = snapshot.list_records(&filter);
    assert!(
        matches!(&last.rows[..], [RecordRow::Record { .. }, RecordRow::NoDetail(gap)] if gap.id == "gap:m2")
    );
    assert_eq!(snapshot.record_position(&filter, "gap:m2"), Some(2));

    let desc = SortDirection::Desc;
    assert_eq!(position(desc, None, "current:monopoly_limited"), Some(0));
    assert_eq!(position(desc, None, "gap:m2"), Some(2));
    assert_eq!(
        position(SortDirection::Asc, None, "current:monopoly_limited"),
        Some(3)
    );
    let fork = Some(PoolKind::ForkLottery);
    assert_eq!(position(desc, fork, "current:monopoly_limited"), None);
}

#[test]
fn record_search_matches_across_fields_and_resets_between_records() {
    let records = [
        limited("g1", "1010", "2026-05-01 10:00:00"),
        limited("g2", "1003", "2026-05-02 10:00:00"),
    ];
    let filter = RecordFilter {
        search: Some("  G1 MoNoPoLy 1010 ".to_string()),
        ..RecordFilter::default()
    };
    let user = UserData::default();
    let map = map();
    let analysis = crate::AnalysisSnapshot::new(data(&records, &user), &map).unwrap();
    assert_eq!(analysis.list_records(&filter).total, 1);
    assert_eq!(analysis.record_position(&filter, "g1"), Some(0));
    assert_eq!(analysis.record_position(&filter, "g2"), None);
}
