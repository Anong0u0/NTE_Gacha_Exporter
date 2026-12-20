use super::*;
use crate::{
    CurrentPity, InternalRecord, ManualRecord, ManualRecordInput, MapData, PityState, PoolKind,
    ProfileData, RecordEdit, UserChange, UserData, UserProblem, UserProblemBound, UserProblemCode,
    UserProblemField, load_map,
};

mod carry;
mod focus;
mod preview;

const TODAY: &str = "2026-12-01";
const LIMITED: PoolKind = PoolKind::MonopolyLimited;

fn map() -> MapData {
    load_map("zh-Hant").expect("map should load")
}

fn limited(id: &str, item_id: &str, time: &str) -> InternalRecord {
    InternalRecord {
        record_id: id.to_string(),
        source_order: 0,
        record_type: "monopoly".to_string(),
        time: Some(time.to_string()),
        pool_id: "CardPool_Character".to_string(),
        lottery_id: Some("Lottery_Nanali".to_string()),
        item_id: item_id.to_string(),
        count: Some(1),
        roll_points: Some(1),
        roll_label_id: None,
        secondary_item_id: None,
        secondary_count: None,
    }
}

fn records() -> Vec<InternalRecord> {
    vec![
        limited("g1", "1010", "2026-05-01 10:00:00"),
        limited("g2", "fork_dustbin", "2026-05-02 10:00:00"),
        limited("g3", "fork_dustbin", "2026-05-03 10:00:00"),
        limited("g4", "1003", "2026-05-04 10:00:00"),
    ]
}

fn input(item_id: &str, time: Option<&str>) -> ManualRecordInput {
    ManualRecordInput {
        id: None,
        pool_kind: LIMITED,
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

fn manual(id: &str, item_id: &str, time: Option<&str>) -> ManualRecord {
    ManualRecord {
        id: id.to_string(),
        pool_kind: LIMITED,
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

fn data<'a>(records: &'a [InternalRecord], user: &'a UserData) -> ProfileData<'a> {
    ProfileData {
        records,
        user,
        today: TODAY,
    }
}

fn apply(records: &[InternalRecord], user: &UserData, change: UserChange) -> UserApplied {
    apply_user_change(data(records, user), &map(), &change).expect("change should apply")
}

fn problems(records: &[InternalRecord], user: &UserData, change: UserChange) -> Vec<UserProblem> {
    let preview =
        user_preview(data(records, user), &map(), &change, None).expect("preview should run");
    assert!(!preview.ready);
    assert!(apply_user_change(data(records, user), &map(), &change).is_err());
    preview.problems
}

fn edit(
    record_id: &str,
    item_id: Option<&str>,
    time: Option<&str>,
    pulls: Option<u64>,
) -> UserChange {
    UserChange::EditGame {
        record_id: record_id.to_string(),
        item_id: item_id.map(str::to_string),
        time: time.map(str::to_string),
        five_pulls: pulls,
    }
}

fn set_pity(five: u64, four: Option<u64>) -> UserChange {
    UserChange::SetCurrentPity {
        pool_kind: LIMITED,
        value: Some(CurrentPity { five, four }),
    }
}

fn range(field: UserProblemField, min: UserProblemBound, max: UserProblemBound) -> UserProblem {
    UserProblem {
        field,
        code: UserProblemCode::Range,
        min: Some(min),
        max: Some(max),
        occurrences: None,
    }
}

#[test]
fn put_manual_adds_the_next_id_and_its_undo_deletes_it() {
    let records = records();
    let user = UserData {
        manual: vec![manual("m3", "fork_dustbin", Some("2026-05-02"))],
        ..UserData::default()
    };

    let added = apply(
        &records,
        &user,
        UserChange::PutManual {
            record: input("fork_dustbin", Some("2026-05-02 11:00")),
        },
    );

    let record = &added.user.manual[1];
    assert_eq!(added.focus.as_ref(), Some(&record.id));
    assert_eq!(record.time.as_deref(), Some("2026-05-02 11:00:00"));
    assert_eq!(
        added.undo,
        UserChange::DeleteManual {
            id: record.id.clone()
        }
    );
    assert_eq!(apply(&records, &added.user, added.undo).user, user);
}

#[test]
fn manual_ids_are_never_reused() {
    let records = records();
    let put = |user: &UserData| {
        apply(
            &records,
            user,
            UserChange::PutManual {
                record: input("fork_dustbin", Some("2026-05-02 11:00")),
            },
        )
    };
    let first = put(&UserData::default());
    let second = put(&first.user);
    let removed = apply(&records, &second.user, second.undo.clone());

    let third = put(&removed.user);

    let id = |applied: &UserApplied| applied.focus.clone().expect("the new record is focused");
    assert_ne!(id(&third), id(&second));
    let number = |id: String| id[1..].parse::<u64>().expect("m + number");
    assert!(number(id(&first)) < number(id(&second)));
    assert!(number(id(&second)) < number(id(&third)));
    let mut restored = third.user.clone();
    restore_user_data(&mut restored, second.user);
    assert_eq!(restored.manual.len(), 3);
}

#[test]
fn put_manual_with_problems_changes_nothing() {
    let records = records();
    let user = UserData::default();
    let date = |value: &str| UserProblemBound::Text(value.to_string());

    assert_eq!(
        problems(
            &records,
            &user,
            UserChange::PutManual {
                record: ManualRecordInput {
                    roll_points: Some(7),
                    ..input("fork_dustbin", None)
                },
            },
        ),
        vec![
            range(
                UserProblemField::RollPoints,
                UserProblemBound::Number(1),
                UserProblemBound::Number(6)
            ),
            UserProblem {
                field: UserProblemField::Time,
                code: UserProblemCode::Required,
                min: None,
                max: None,
                occurrences: None,
            },
        ]
    );
    assert_eq!(
        problems(
            &records,
            &user,
            UserChange::PutManual {
                record: input("1010", Some("2026-04-01"))
            },
        ),
        vec![range(
            UserProblemField::Time,
            date("2026-04-23"),
            date(TODAY)
        )]
    );
    let outside = problems(
        &records,
        &user,
        UserChange::PutManual {
            record: ManualRecordInput {
                occurrence_id: Some("Lottery_Nanali@2026-04".to_string()),
                ..input("1010", Some("2026-06-01"))
            },
        },
    );
    assert_eq!(
        (outside[0].field, outside[0].code),
        (UserProblemField::Time, UserProblemCode::Occurrence)
    );
    assert_eq!(
        outside[0].occurrences,
        Some(vec![
            "Lottery_Nanali@2026-04".to_string(),
            "Lottery_Nanali@2026-08".to_string()
        ])
    );
    let fork_pool = problems(
        &records,
        &user,
        UserChange::PutManual {
            record: ManualRecordInput {
                pool_kind: PoolKind::ForkLottery,
                ..input("1010", Some("2026-06-10"))
            },
        },
    );
    assert_eq!(
        (fork_pool[0].field, fork_pool[0].code),
        (UserProblemField::Item, UserProblemCode::Format)
    );
}

#[test]
fn a_new_latest_five_star_clears_the_current_pity_until_undone() {
    let records = records();
    let user = UserData {
        current_pity: [(
            LIMITED,
            CurrentPity {
                five: 10,
                four: None,
            },
        )]
        .into(),
        ..UserData::default()
    };

    let added = apply(
        &records,
        &user,
        UserChange::PutManual {
            record: input("1010", Some("2026-05-05 10:00")),
        },
    );

    assert!(added.user.current_pity.is_empty());
    assert_eq!(
        added.undo,
        UserChange::Batch {
            changes: vec![
                UserChange::DeleteManual {
                    id: added.focus.clone().expect("the new record is focused")
                },
                UserChange::SetCurrentPity {
                    pool_kind: LIMITED,
                    value: Some(CurrentPity {
                        five: 10,
                        four: None
                    }),
                },
            ],
        }
    );
    assert_eq!(apply(&records, &added.user, added.undo).user, user);
}

#[test]
fn edit_game_keeps_changed_values_and_total_pulls_beyond_the_records() {
    let records = records();
    let user = UserData::default();

    let filled = apply(&records, &user, edit("g4", None, None, Some(10)));
    assert_eq!(filled.user.five_pulls, [("g4".to_string(), 10)].into());
    assert_eq!(filled.undo, edit("g4", None, None, None));
    assert_eq!(filled.focus.as_deref(), Some("g4"));
    let counted = apply(&records, &user, edit("g4", None, None, Some(3)));
    assert!(counted.user.five_pulls.is_empty());
    let edge = apply(&records, &user, edit("g1", None, None, Some(1)));
    assert_eq!(edge.user.five_pulls, [("g1".to_string(), 1)].into());
    assert_eq!(
        problems(&records, &user, edit("g4", None, None, Some(2))),
        vec![range(
            UserProblemField::Pulls,
            UserProblemBound::Number(3),
            UserProblemBound::Number(90)
        )]
    );

    let same = apply(
        &records,
        &user,
        edit("g2", Some("fork_dustbin"), None, None),
    );
    assert!(same.user.edits.is_empty());
    let moved = apply(
        &records,
        &user,
        edit("g2", Some("1010"), Some("2026-05-02 12:30"), None),
    );
    assert_eq!(
        moved.user.edits["g2"],
        RecordEdit {
            item_id: Some("1010".to_string()),
            time: Some("2026-05-02 12:30:00".to_string()),
        }
    );
    let restored = apply(&records, &moved.user, edit("g2", None, None, None));
    assert_eq!(restored.user, user);
    assert_eq!(
        restored.undo,
        edit("g2", Some("1010"), Some("2026-05-02 12:30:00"), None)
    );
    let needs_time = problems(&records, &user, edit("g2", None, Some("2026-05-02"), None));
    assert_eq!(needs_time[0].code, UserProblemCode::NeedsTime);
}

#[test]
fn set_hidden_and_current_pity_return_their_undo() {
    let records = records();
    let user = UserData::default();

    let hidden = apply(
        &records,
        &user,
        UserChange::SetHidden {
            record_id: "g2".to_string(),
            hidden: true,
        },
    );
    assert!(hidden.user.hidden.contains("g2"));
    assert_eq!(apply(&records, &hidden.user, hidden.undo).user, user);

    let raised = apply(&records, &user, set_pity(5, None));
    assert_eq!(
        raised.user.current_pity[&LIMITED],
        CurrentPity {
            five: 5,
            four: None
        }
    );
    assert_eq!(apply(&records, &raised.user, raised.undo).user, user);
    let auto = apply(&records, &user, set_pity(0, None));
    assert!(auto.user.current_pity.is_empty());
    assert_eq!(
        problems(&records, &user, set_pity(90, Some(10))),
        vec![
            range(
                UserProblemField::Five,
                UserProblemBound::Number(0),
                UserProblemBound::Number(89)
            ),
            range(
                UserProblemField::Four,
                UserProblemBound::Number(0),
                UserProblemBound::Number(9)
            ),
        ]
    );
}

#[test]
fn imported_user_data_keeps_local_values_and_skips_identical_records() {
    let kept = manual("m1", "fork_dustbin", Some("2026-05-02"));
    let mut local = UserData {
        manual: vec![kept.clone()],
        edits: [("g1".to_string(), RecordEdit::default())].into(),
        hidden: ["g3".to_string()].into(),
        five_pulls: [("g2".to_string(), 10)].into(),
        ..UserData::default()
    };
    let incoming = UserData {
        manual: vec![kept.clone(), manual("m1", "1010", Some("2026-05-03"))],
        edits: [
            (
                "g1".to_string(),
                RecordEdit {
                    item_id: Some("1010".to_string()),
                    time: None,
                },
            ),
            ("g4".to_string(), RecordEdit::default()),
        ]
        .into(),
        hidden: ["g3".to_string(), "g5".to_string()].into(),
        five_pulls: [("g2".to_string(), 20)].into(),
        current_pity: [(
            LIMITED,
            CurrentPity {
                five: 3,
                four: None,
            },
        )]
        .into(),
    };

    let counts = merge_imported_user_data(&mut local, incoming);

    assert_eq!(
        counts,
        UserMergeCounts {
            manual_added: 1,
            entries_added: 3,
        }
    );
    let renamed = local.manual[1].id.clone();
    assert_ne!(renamed, "m1");
    assert_eq!(
        local.manual,
        vec![kept, manual(&renamed, "1010", Some("2026-05-03"))]
    );
    assert_eq!(local.edits["g1"], RecordEdit::default());
    assert!(local.edits.contains_key("g4"));
    assert_eq!(local.five_pulls["g2"], 10);
    assert_eq!(local.hidden.len(), 2);
    assert!(local.current_pity.contains_key(&LIMITED));
}

#[test]
fn identical_manual_records_are_all_imported_once() {
    let twice = UserData {
        manual: vec![
            manual("m1", "fork_dustbin", Some("2026-05-02 10:00:00")),
            manual("m2", "fork_dustbin", Some("2026-05-02 10:00:00")),
        ],
        ..UserData::default()
    };

    for have in 0..=2 {
        let mut local = twice.clone();
        local.manual.truncate(have);
        let counts = merge_imported_user_data(&mut local, twice.clone());
        assert_eq!(counts.manual_added, 2 - have as u64);
        assert_eq!(local, twice);
    }
}

#[test]
fn restored_user_data_prefers_the_backup() {
    let mut local = UserData {
        manual: vec![
            manual("m1", "fork_dustbin", Some("2026-05-02")),
            manual("m2", "fork_dustbin", Some("2026-05-03")),
        ],
        five_pulls: [("g2".to_string(), 10)].into(),
        hidden: ["g3".to_string()].into(),
        ..UserData::default()
    };
    let backup = UserData {
        manual: vec![
            manual("m1", "1010", Some("2026-05-02")),
            manual("m3", "1003", Some("2026-05-04")),
        ],
        five_pulls: [("g2".to_string(), 20)].into(),
        hidden: ["g5".to_string()].into(),
        ..UserData::default()
    };

    assert_eq!(
        restore_user_data(&mut local, backup),
        UserMergeCounts {
            manual_added: 1,
            entries_added: 3,
        }
    );

    assert_eq!(
        local
            .manual
            .iter()
            .map(|record| (record.id.as_str(), record.item_id.as_str()))
            .collect::<Vec<_>>(),
        vec![("m1", "1010"), ("m2", "fork_dustbin"), ("m3", "1003")]
    );
    assert_eq!(local.five_pulls["g2"], 20);
    assert_eq!(local.hidden.len(), 2);
}

#[test]
fn only_precise_one_to_one_matches_are_combined() {
    let map = map();
    let time = "2026-05-02 10:00:20";
    let game = limited("g1", "1010", time);
    let manual = manual("m1", "1010", Some(time));
    let user = UserData {
        manual: vec![manual],
        ..UserData::default()
    };
    let matched = manual_matches(data(std::slice::from_ref(&game), &user), &map);
    assert_eq!(matched.by_game["g1"].id, "m1");
    assert_eq!(matched.ambiguous, 0);

    for time in [
        None,
        Some("2026-05-02"),
        Some("2026-05-02 10:00"),
        Some("2026-05-02 10:00:00"),
    ] {
        let mut user = user.clone();
        user.manual[0].time = time.map(str::to_owned);
        let mut game = game.clone();
        game.time.clone_from(&user.manual[0].time);
        assert!(
            manual_matches(data(&[game], &user), &map)
                .by_game
                .is_empty()
        );
    }
}

#[test]
fn catalog_lists_pools_periods_and_normalized_names() {
    let records = records();

    let user = UserData {
        hidden: ["g2".to_string()].into(),
        ..UserData::default()
    };
    let catalog = user_catalog(data(&records, &user), &map()).expect("catalog should build");
    assert_eq!(catalog.user, user);

    assert_eq!(
        (catalog.today.as_str(), catalog.opened.as_str()),
        (TODAY, "2026-04-23")
    );
    let pool = &catalog.pools[0];
    assert_eq!(
        (pool.pool_kind, pool.hard_pity, pool.game_from.as_deref()),
        (LIMITED, 90, Some("2026-05-01 10:00:00"))
    );
    assert!(pool.standard_five.contains(&"1003".to_string()));
    assert!(!pool.standard_five.contains(&"1010".to_string()));
    let fork = catalog
        .occurrences
        .iter()
        .find(|occurrence| occurrence.occurrence_id == "ForkLottery_AnHunQu@2026-05")
        .expect("fork periods follow the paired limited periods");
    assert_eq!(fork.pool_kind, PoolKind::ForkLottery);
    assert_eq!(fork.rate_up_5, vec!["fork_Rose".to_string()]);
    assert!(
        catalog
            .occurrences
            .iter()
            .all(|occurrence| occurrence.pool_kind != PoolKind::MonopolyStandard)
    );
    let item = catalog
        .items
        .iter()
        .find(|item| item.item_id == "1010")
        .expect("items come from the map");
    assert!(item.search.contains(&"娜娜莉".to_string()));
    assert!(item.search.contains(&"nanally".to_string()));
    assert_eq!(
        normalize_item_name("弧盤·「最後一朵玫瑰」！"),
        "最後一朵玫瑰"
    );
    assert_eq!(normalize_item_name("Arc·The Last Rose"), "thelastrose");
}

#[test]
fn ambiguous_pairs_and_different_periods_or_rolls_are_not_combined() {
    let map = map();
    let g = limited("g1", "1010", "2026-05-02 10:00:20");
    let m = manual("m1", "1010", Some("2026-05-02 10:00:20"));
    let other = limited("g2", "1010", "2026-05-02 10:00:20");
    let duplicate = ManualRecord {
        id: "m2".into(),
        ..m.clone()
    };
    let wrong_period = ManualRecord {
        occurrence_id: Some("Lottery_Canhong@2026-05".into()),
        ..m.clone()
    };
    let wrong_roll = ManualRecord {
        roll_points: Some(5),
        ..m.clone()
    };
    for (manual, games, ambiguous) in [
        (vec![m.clone()], vec![g.clone(), other], 1),
        (vec![m.clone(), duplicate], vec![g.clone()], 2),
        (vec![wrong_period], vec![g.clone()], 0),
        (vec![wrong_roll], vec![g.clone()], 0),
        (
            vec![m],
            vec![limited("g3", "1010", "2026-05-02 10:00:21")],
            0,
        ),
    ] {
        let user = UserData {
            manual,
            ..UserData::default()
        };
        let matches = manual_matches(data(&games, &user), &map);
        assert!(matches.by_game.is_empty());
        assert_eq!(matches.ambiguous, ambiguous);
    }
}
