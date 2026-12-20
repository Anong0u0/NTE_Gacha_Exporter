use super::*;
use crate::{
    ManualRecord, PityState, RateUpResult, RecordEdit, RecordOrigin, load_map, pool_kind_detail,
};

mod analysis;

const TODAY: &str = "2026-12-01";

fn game(id: &str, pool_id: &str, item_id: &str, time: &str) -> InternalRecord {
    InternalRecord {
        record_id: id.to_string(),
        source_order: 0,
        record_type: if pool_id.starts_with("ForkLottery_") {
            "fork".to_string()
        } else {
            "monopoly".to_string()
        },
        time: Some(time.to_string()),
        pool_id: pool_id.to_string(),
        lottery_id: (pool_id == "CardPool_Character").then(|| "Lottery_Nanali".to_string()),
        item_id: item_id.to_string(),
        count: Some(1),
        roll_points: Some(1),
        roll_label_id: None,
        secondary_item_id: None,
        secondary_count: None,
    }
}

fn limited(id: &str, item_id: &str, time: &str) -> InternalRecord {
    game(id, "CardPool_Character", item_id, time)
}

fn fork(id: &str, item_id: &str, time: &str) -> InternalRecord {
    game(id, "ForkLottery_AnHunQu", item_id, time)
}

fn manual(id: &str, pool_kind: PoolKind, item_id: &str, time: Option<&str>) -> ManualRecord {
    ManualRecord {
        id: id.to_string(),
        pool_kind,
        occurrence_id: None,
        item_id: item_id.to_string(),
        time: time.map(str::to_string),
        pulls: None,
        roll_points: None,
        count: None,
        detail: false,
        batch: None,
    }
}

fn in_period(mut record: ManualRecord, occurrence_id: &str) -> ManualRecord {
    record.occurrence_id = Some(occurrence_id.to_string());
    record
}

fn with_pulls(mut record: ManualRecord, pulls: u64) -> ManualRecord {
    record.pulls = Some(pulls);
    record
}

fn detail(mut record: ManualRecord) -> ManualRecord {
    record.detail = true;
    record
}

fn build(records: &[InternalRecord], user: &UserData) -> Timeline {
    let map = load_map("zh-Hant").expect("map should load");
    build_timeline(
        ProfileData {
            records,
            user,
            today: TODAY,
        },
        &map,
    )
    .expect("timeline should build")
}

fn user_with(manual: Vec<ManualRecord>) -> UserData {
    UserData {
        manual,
        ..UserData::default()
    }
}

fn ids(timeline: &Timeline, kind: PoolKind) -> Vec<&str> {
    timeline
        .records
        .iter()
        .filter(|record| record.pool_kind == kind)
        .map(|record| record.record_id.as_str())
        .collect()
}

fn find<'a>(timeline: &'a Timeline, id: &str) -> &'a crate::DisplayRecord {
    timeline
        .records
        .iter()
        .find(|record| record.record_id == id)
        .unwrap_or_else(|| panic!("record {id} should be on the timeline"))
}

fn pity(timeline: &Timeline, id: &str) -> (u64, PityState) {
    let record = find(timeline, id);
    (
        record.derived.pity_5_before + 1,
        record.derived.pity_5_state,
    )
}

#[test]
fn paired_five_pulls_only_fill_missing_history_and_never_override_user_edits() {
    let time = "2026-05-02 10:00:20";
    let kind = PoolKind::MonopolyLimited;
    let mut user = user_with(vec![with_pulls(manual("m", kind, "1010", Some(time)), 40)]);
    let game = limited("g", "1010", time);
    let single = std::slice::from_ref(&game);
    let paired = build(single, &user);
    assert_eq!(ids(&paired, kind), ["g"]);
    assert_eq!(pity(&paired, "g"), (40, PityState::Exact));
    let earlier = limited("first", "1003", "2026-05-01 10:00:20");
    let full = build(&[earlier, game.clone()], &user);
    assert_eq!(pity(&full, "g"), (1, PityState::Exact));
    user.five_pulls.insert("g".into(), 50);
    assert_eq!(pity(&build(single, &user), "g"), (50, PityState::Exact));
    assert_eq!(user.manual[0].pulls, Some(40));
}

#[test]
fn hiding_or_editing_a_paired_game_row_exposes_the_manual_row() {
    let time = "2026-05-02 10:00:20";
    let kind = PoolKind::MonopolyLimited;
    let mut user = user_with(vec![manual("m", kind, "1010", Some(time))]);
    let games = [limited("g", "1010", time)];
    user.hidden.insert("g".into());
    let hidden = build(&games, &user);
    assert_eq!(find(&hidden, "m").origin, RecordOrigin::Manual);
    assert!(!find(&hidden, "g").derived.counts_as_pull);
    user.hidden.clear();
    user.edits.insert(
        "g".into(),
        RecordEdit {
            item_id: Some("1003".into()),
            time: None,
        },
    );
    let edited = build(&games, &user);
    assert_eq!(find(&edited, "m").origin, RecordOrigin::Manual);
    assert_eq!(find(&edited, "g").origin, RecordOrigin::Edited);
    user.edits.clear();
    assert_eq!(ids(&build(&games, &user), kind), ["g"]);
}

#[test]
fn manual_records_sort_by_time_date_and_period() {
    let records = [
        limited("g1", "1019", "2026-05-02 10:00:00"),
        limited("g2", "fork_dustbin", "2026-05-02 12:00:00"),
        limited("g3", "fork_dustbin", "2026-05-02 23:00:00"),
    ];
    let limited_pool = PoolKind::MonopolyLimited;
    let user = user_with(vec![
        manual("m1", limited_pool, "fork_dustbin", Some("2026-05-02 11:00")),
        manual("m2", limited_pool, "fork_dustbin", Some("2026-05-02")),
        manual("m3", limited_pool, "1003", Some("2026-05-02")),
        in_period(
            manual("m4", limited_pool, "1010", None),
            "Lottery_Nanali@2026-04",
        ),
        in_period(
            manual("m5", limited_pool, "1052", None),
            "Lottery_Xun@2026-05",
        ),
        in_period(
            manual("m6", limited_pool, "1052", None),
            "Lottery_Xun@2026-05",
        ),
        in_period(
            manual("m7", limited_pool, "1074", None),
            "Lottery_Exe@2026-11",
        ),
        manual(
            "m8",
            limited_pool,
            "fork_dustbin",
            Some("2026-05-02 12:00:00"),
        ),
    ]);

    let timeline = build(&records, &user);

    assert_eq!(
        ids(&timeline, limited_pool),
        vec![
            "m2", "m4", "g1", "m1", "m8", "g2", "g3", "m3", "m6", "m5", "m7"
        ]
    );
}

#[test]
fn a_manual_fork_record_between_two_pools_has_no_pool_name() {
    let fork = |id, time| manual(id, PoolKind::ForkLottery, "fork_dustbin", Some(time));
    let user = user_with(vec![
        fork("m1", "2026-05-06 10:00:00"),
        fork("m2", "2026-05-10 10:00:00"),
    ]);

    let timeline = build(&[], &user);

    let title = |id| find(&timeline, id).banner_source.title.is_some();
    assert_eq!((title("m1"), title("m2")), (true, false));
}

#[test]
fn manual_records_on_one_second_keep_their_order_in_any_storage_order() {
    let records = [limited("g1", "fork_dustbin", "2026-05-10 10:00:01")];
    let mut manual = vec![
        manual(
            "m1",
            PoolKind::MonopolyLimited,
            "1010",
            Some("2026-05-10 10:00:00"),
        ),
        in_period(
            manual("m2", PoolKind::MonopolyLimited, "1019", None),
            "Lottery_Nanali@2026-04",
        ),
    ];
    manual[0].batch = Some("b1".to_string());

    for _ in 0..2 {
        let timeline = build(&records, &user_with(manual.clone()));
        assert_eq!(
            ids(&timeline, PoolKind::MonopolyLimited),
            ["m2", "m1", "g1"]
        );
        manual.reverse();
    }
}

#[test]
fn filled_total_pulls_put_pulls_without_detail_in_front_of_the_segment() {
    let records = [
        limited("g1", "1010", "2026-05-01 10:00:00"),
        limited("g2", "fork_dustbin", "2026-05-02 10:00:00"),
        limited("g3", "fork_dustbin", "2026-05-03 10:00:00"),
        limited("g4", "1003", "2026-05-04 10:00:00"),
    ];
    let user = UserData {
        five_pulls: [("g4".to_string(), 10)].into(),
        ..UserData::default()
    };

    let timeline = build(&records, &user);

    assert_eq!(timeline.gaps.len(), 1);
    let gap = &timeline.gaps[0];
    assert_eq!(timeline.records[gap.before].record_id, "g2");
    assert_eq!(gap.row.id, "gap:g4");
    assert_eq!(
        (gap.row.pulls, gap.row.pull_no_from, gap.row.pull_no_to),
        (7, 2, 8)
    );
    assert_eq!(
        gap.row.banner_occurrence.occurrence_id.as_deref(),
        Some("Lottery_Nanali@2026-04")
    );
    let g2 = find(&timeline, "g2");
    assert_eq!(g2.derived.pull_no_in_pool_kind, Some(9));
    assert_eq!(g2.derived.pull_no_in_banner_occurrence, Some(9));
    assert_eq!(g2.derived.pity_5_before, 7);
    assert_eq!(pity(&timeline, "g1"), (1, PityState::AtLeast));
    assert_eq!(pity(&timeline, "g4"), (10, PityState::Exact));
    let g4 = find(&timeline, "g4");
    assert_eq!(g4.origin, RecordOrigin::Edited);
    assert!(g4.pulls_set_by_user);
    assert_eq!(g4.original, None);
    let pool = timeline.pool(PoolKind::MonopolyLimited);
    assert_eq!((pool.total_pulls, pool.no_detail_pulls), (11, 7));
}

#[test]
fn records_before_the_first_game_record_are_complete_only_when_detail_rows_chain_up() {
    let records = [limited("g1", "1010", "2026-05-01 10:00:00")];
    let pool = PoolKind::MonopolyLimited;
    let chained = user_with(vec![
        detail(manual("m1", pool, "fork_dustbin", Some("2026-04-30 10:00"))),
        detail(manual("m2", pool, "fork_dustbin", Some("2026-04-30 11:00"))),
    ]);
    let broken = user_with(vec![
        detail(manual("m1", pool, "fork_dustbin", Some("2026-04-30 10:00"))),
        manual("m2", pool, "fork_dustbin", Some("2026-04-30 11:00")),
    ]);

    assert_eq!(
        pity(&build(&records, &chained), "g1"),
        (3, PityState::Exact)
    );
    assert_eq!(
        pity(&build(&records, &broken), "g1"),
        (3, PityState::AtLeast)
    );
}

#[test]
fn manual_five_star_without_total_pulls_is_unknown_and_left_out_of_the_average() {
    let map = load_map("zh-Hant").expect("map should load");
    let records = [
        limited("g1", "1010", "2026-05-01 10:00:00"),
        limited("g2", "fork_dustbin", "2026-05-02 10:00:00"),
        limited("g3", "fork_dustbin", "2026-05-05 10:00:00"),
        limited("g4", "1010", "2026-05-06 10:00:00"),
    ];
    let pool = PoolKind::MonopolyLimited;
    let user = user_with(vec![
        manual("m1", pool, "1003", Some("2026-05-03 10:00")),
        with_pulls(manual("m2", pool, "1010", Some("2026-05-04")), 20),
    ]);

    let timeline = build(&records, &user);

    assert_eq!(pity(&timeline, "g1"), (1, PityState::AtLeast));
    assert_eq!(pity(&timeline, "m1"), (2, PityState::Unknown));
    assert_eq!(pity(&timeline, "m2"), (20, PityState::Exact));
    assert_eq!(pity(&timeline, "g4"), (2, PityState::Exact));
    let m2_gap = timeline
        .gaps
        .iter()
        .find(|gap| gap.row.id == "gap:m2")
        .expect("m2 should have pulls without detail");
    assert_eq!(m2_gap.row.pulls, 19);
    assert_eq!(timeline.records[m2_gap.before].record_id, "m2");
    let detail = pool_kind_detail(
        ProfileData {
            records: &records,
            user: &user,
            today: TODAY,
        },
        &map,
        pool,
    )
    .expect("detail should build");
    assert_eq!(detail.summary.average_5star_pity, Some(11.0));
    assert_eq!(detail.summary.min_5star_pity, Some(2));
    assert_eq!(detail.summary.max_5star_pity, Some(20));
    assert_eq!(detail.summary.total_pulls, 1 + 2 + 20 + 2);
}

#[test]
fn hidden_records_are_listed_without_counting() {
    let records = [
        limited("g1", "fork_dustbin", "2026-05-01 10:00:00"),
        limited("g2", "1010", "2026-05-02 10:00:00"),
        limited("g3", "fork_dustbin", "2026-05-03 10:00:00"),
        limited("g4", "1003", "2026-05-04 10:00:00"),
    ];
    let user = UserData {
        hidden: ["g2".to_string()].into(),
        ..UserData::default()
    };

    let timeline = build(&records, &user);

    let hidden = find(&timeline, "g2");
    assert_eq!(hidden.origin, RecordOrigin::Hidden);
    assert!(!hidden.derived.counts_as_pull);
    assert_eq!(
        (
            hidden.derived.global_pull_no,
            hidden.derived.pull_no_in_pool_kind,
            hidden.derived.pull_no_in_banner_source,
            hidden.derived.pull_no_in_banner_occurrence,
            hidden.derived.hit_rarity,
        ),
        (None, None, None, None, None)
    );
    assert_eq!(find(&timeline, "g3").derived.pull_no_in_pool_kind, Some(2));
    assert_eq!(pity(&timeline, "g4").0, 3);
    assert_eq!(timeline.pool(PoolKind::MonopolyLimited).total_pulls, 3);
}

#[test]
fn edits_apply_the_new_item_and_time_and_keep_the_original() {
    let records = [
        limited("g1", "fork_dustbin", "2026-05-01 10:00:00"),
        limited("g2", "fork_dustbin", "2026-05-02 10:00:00"),
        limited("g3", "fork_dustbin", "2026-05-03 10:00:00"),
    ];
    let user = UserData {
        edits: [(
            "g3".to_string(),
            RecordEdit {
                item_id: Some("1010".to_string()),
                time: Some("2026-05-01 12:00:00".to_string()),
            },
        )]
        .into(),
        ..UserData::default()
    };

    let timeline = build(&records, &user);

    assert_eq!(
        ids(&timeline, PoolKind::MonopolyLimited),
        vec!["g1", "g3", "g2"]
    );
    let edited = find(&timeline, "g3");
    assert_eq!(edited.origin, RecordOrigin::Edited);
    assert_eq!(edited.reward.item_id, "1010");
    assert_eq!(edited.derived.hit_rarity, Some(5));
    let original = edited.original.as_ref().expect("original values are kept");
    assert_eq!(original.item_id, "fork_dustbin");
    assert_eq!(original.time.as_deref(), Some("2026-05-03 10:00:00"));
    assert_eq!(find(&timeline, "g2").derived.pity_5_before, 0);
}

#[test]
fn current_pity_counts_the_difference_toward_total_and_collect_points_progress() {
    let mut gift = limited("gift", "1019", "2026-05-02 09:00:00");
    gift.roll_label_id = Some(crate::NonPullRoll::Gift.label_id().to_string());
    let records = [
        limited("g1", "1010", "2026-05-01 10:00:00"),
        gift,
        limited("g2", "fork_dustbin", "2026-05-03 10:00:00"),
        limited("g3", "fork_dustbin", "2026-05-04 10:00:00"),
        limited("g4", "fork_dustbin", "2026-05-05 10:00:00"),
    ];
    let pool = PoolKind::MonopolyLimited;
    let set = |five, four| UserData {
        current_pity: [(pool, CurrentPity { five, four })].into(),
        ..UserData::default()
    };

    let auto = build(&records, &UserData::default());
    let raised = build(&records, &set(8, None));
    let below = build(&records, &set(1, None));
    let filled = build(&records, &set(8, Some(5)));

    assert_eq!(
        (
            auto.pool(pool).five,
            auto.pool(pool).four,
            auto.pool(pool).total_pulls
        ),
        (3, Some(3), 4)
    );
    let row = raised.pool(pool).current_row();
    assert_eq!(
        (row.five, row.four, row.id.as_str()),
        (8, Some(8), "current:monopoly_limited")
    );
    assert_eq!(raised.pool(pool).total_pulls, 9);
    assert!(raised.gaps.is_empty());
    assert_eq!(below.pool(pool).five, 3);
    assert_eq!(filled.pool(pool).four, Some(5));
    let without_gift = build(&records[2..], &UserData::default());
    assert_eq!(without_gift.pool(pool).four, None);
}

#[test]
fn fork_four_star_pity_restarts_after_records_without_detail() {
    let records = [
        fork("f1", "fork_dustbin", "2026-06-01 10:00:00"),
        fork("f2", "fork_dustbin", "2026-06-02 10:00:00"),
        fork("f3", "fork_dustbin", "2026-06-03 10:00:00"),
    ];
    let pool = PoolKind::ForkLottery;
    let user = user_with(vec![manual(
        "m1",
        pool,
        "fork_dustbin",
        Some("2026-06-02 12:00"),
    )]);

    let timeline = build(&records, &user);

    let progress = |id| {
        let record = find(&timeline, id);
        (
            record.derived.ten_pull_progress_before,
            record.derived.ten_pull_progress_after,
        )
    };
    assert_eq!(progress("f2"), (Some(2), Some(2)));
    assert_eq!(progress("m1"), (None, None));
    assert_eq!(progress("f3"), (Some(1), Some(1)));
    assert_eq!(timeline.pool(pool).four, Some(1));
}

#[test]
fn guarantee_rate_up_and_banner_counts_run_on_the_merged_timeline() {
    let records = [
        limited("g1", "1010", "2026-05-02 10:00:00"),
        fork("f1", "fork_dustbin", "2026-06-11 10:00:00"),
        fork("f2", "fork_Rose", "2026-06-12 10:00:00"),
    ];
    let user = UserData {
        manual: vec![
            manual(
                "m1",
                PoolKind::MonopolyLimited,
                "1003",
                Some("2026-05-01 10:00"),
            ),
            manual(
                "m2",
                PoolKind::ForkLottery,
                "fork_Arachne",
                Some("2026-06-10 10:00"),
            ),
        ],
        five_pulls: [("f2".to_string(), 10)].into(),
        ..UserData::default()
    };

    let timeline = build(&records, &user);

    let off_rate = find(&timeline, "m1");
    assert_eq!(
        off_rate.derived.banner_occurrence_id.as_deref(),
        Some("Lottery_Nanali@2026-04")
    );
    assert_eq!(off_rate.derived.rate_up_result, RateUpResult::OffRate);
    let up = find(&timeline, "g1");
    assert_eq!(up.derived.rate_up_result, RateUpResult::Up);
    assert_eq!(up.derived.pull_no_in_banner_occurrence, Some(2));
    let fork_off_rate = find(&timeline, "m2");
    assert_eq!(fork_off_rate.derived.rate_up_result, RateUpResult::OffRate);
    assert_eq!(fork_off_rate.derived.guarantee_5_after, Some(true));
    assert_eq!(find(&timeline, "f1").derived.fork_up_pity_before, Some(9));
    let fork_up = find(&timeline, "f2");
    assert_eq!(fork_up.derived.fork_up_pity_before, Some(10));
    assert_eq!(fork_up.derived.guarantee_5_before, Some(true));
    assert_eq!(fork_up.derived.rate_up_result, RateUpResult::Up);
    assert_eq!(fork_up.derived.pull_no_in_banner_occurrence, Some(11));
}

#[test]
fn manual_fork_records_use_the_fork_banner_paired_with_a_limited_period() {
    let pool = PoolKind::ForkLottery;
    let user = user_with(vec![
        manual("m1", pool, "fork_Rose", Some("2026-06-10 10:00")),
        manual("m2", pool, "fork_Rose", Some("2026-05-30 10:00")),
        in_period(
            manual("m3", pool, "fork_LunarPhase", None),
            "ForkLottery_Zhenhong@2026-07",
        ),
    ]);

    let timeline = build(&[], &user);

    let paired = find(&timeline, "m1");
    assert_eq!(
        paired.derived.banner_occurrence_id.as_deref(),
        Some("ForkLottery_AnHunQu@2026-05")
    );
    assert_eq!(
        paired.derived.banner_source_id.as_deref(),
        Some("ForkLottery_AnHunQu")
    );
    assert_eq!(paired.derived.rate_up_result, RateUpResult::Up);
    assert_eq!(find(&timeline, "m2").derived.banner_occurrence_id, None);
    assert_eq!(
        find(&timeline, "m3").derived.banner_source_id.as_deref(),
        Some("ForkLottery_Zhenhong")
    );
}
