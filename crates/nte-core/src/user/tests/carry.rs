use super::*;

const FILLER: &str = "fork_dustbin";
const WEAPON: PoolKind = PoolKind::ForkLottery;

fn weapon(id: &str, item_id: &str, time: &str) -> InternalRecord {
    InternalRecord {
        record_type: "fork".to_string(),
        pool_id: "ForkLottery_AnHunQu".to_string(),
        lottery_id: None,
        ..limited(id, item_id, time)
    }
}

fn with_pity(five: u64) -> UserData {
    UserData {
        current_pity: [(LIMITED, CurrentPity { five, four: None })].into(),
        ..UserData::default()
    }
}

fn carry(
    before: (&[InternalRecord], &UserData),
    replaced: &[ManualRecord],
    after: (&[InternalRecord], &UserData),
) -> UserData {
    carry_user_pulls(
        data(before.0, before.1),
        replaced,
        data(after.0, after.1),
        &map(),
    )
    .expect("pulls should carry")
}

#[test]
fn a_set_current_pity_grows_with_newer_game_records() {
    let user = with_pity(30);
    let records = [
        limited("g1", FILLER, "2026-05-01 10:00:00"),
        limited("g2", FILLER, "2026-05-02 10:00:00"),
        limited("g3", FILLER, "2026-05-03 10:00:00"),
        limited("g4", "1010", "2026-05-04 10:00:00"),
        limited("g5", FILLER, "2026-05-05 10:00:00"),
    ];

    let longer = carry((&records[..2], &user), &[], (&records[..3], &user));
    assert_eq!(longer.current_pity, with_pity(31).current_pity);

    let hit = carry((&records[..2], &user), &[], (&records, &user));
    assert!(hit.current_pity.is_empty());
    assert_eq!(hit.five_pulls, [("g4".to_string(), 32)].into());

    let older = carry((&records[1..2], &user), &[], (&records[..2], &user));
    assert_eq!(older.current_pity, user.current_pity);
}

#[test]
fn a_replaced_manual_five_star_hands_over_its_pulls() {
    let mut five = manual("m1", "1010", Some("2026-05-02 10:00:00"));
    five.pulls = Some(40);
    let mut user = UserData {
        manual: vec![five],
        ..UserData::default()
    };
    let records = [
        limited("g1", "1010", "2026-05-02 10:00:20"),
        limited("g2", FILLER, "2026-05-03 10:00:00"),
    ];

    let replaced = replace_manual_in_game_range(&mut user, &records);

    assert!(user.manual.is_empty());
    let carried = carry((&[], &UserData::default()), &replaced, (&records, &user));
    assert_eq!(carried.five_pulls, [("g1".to_string(), 40)].into());
}

#[test]
fn pulls_are_not_handed_to_another_five_star_or_repeated() {
    let mut five = manual("m1", "1010", Some("2026-05-02 10:00"));
    let record = limited("g2", "1010", "2026-05-02 10:00:20");
    let earlier = limited("g1", "1010", "2026-05-01 10:00:00");
    let user = UserData::default();
    let carried = |five: &ManualRecord, records: &[InternalRecord]| {
        carry((&[], &user), std::slice::from_ref(five), (records, &user)).five_pulls
    };

    five.pulls = Some(40);
    assert_eq!(
        carried(&five, std::slice::from_ref(&record)),
        [("g2".to_string(), 40)].into()
    );
    assert!(carried(&five, &[earlier, record.clone()]).is_empty());

    five.pulls = Some(1);
    assert!(carried(&five, &[record]).is_empty());
}

#[test]
fn a_set_four_star_count_grows_with_newer_game_records() {
    let grown = |pool_kind, four, records: &[InternalRecord]| {
        let user = UserData {
            current_pity: [(
                pool_kind,
                CurrentPity {
                    five: 30,
                    four: Some(four),
                },
            )]
            .into(),
            ..UserData::default()
        };
        let carried = carry((&records[..1], &user), &[], (records, &user));
        let pity = &carried.current_pity[&pool_kind];
        (pity.five, pity.four)
    };
    let board = [
        limited("g1", FILLER, "2026-05-01 10:00:00"),
        limited("g2", FILLER, "2026-05-02 10:00:00"),
    ];
    let weapons = |item_id| {
        [
            weapon("w1", FILLER, "2026-05-01 10:00:00"),
            weapon("w2", item_id, "2026-05-02 10:00:00"),
        ]
    };

    assert_eq!(grown(LIMITED, 3, &board), (31, Some(4)));
    assert_eq!(grown(LIMITED, 9, &board), (31, Some(0)));
    assert_eq!(grown(WEAPON, 5, &weapons(FILLER)), (31, Some(6)));
    assert_eq!(grown(WEAPON, 9, &weapons(FILLER)), (31, Some(9)));
    assert_eq!(grown(WEAPON, 5, &weapons("fork_jiaojuan")), (31, Some(0)));
}

#[test]
fn newer_pulls_are_counted_from_the_last_record_of_the_same_pool() {
    let user = with_pity(30);
    let records = [
        limited("g1", FILLER, "2026-05-01 10:00:00"),
        weapon("w1", FILLER, "2026-05-10 10:00:00"),
        limited("g2", FILLER, "2026-05-05 10:00:00"),
    ];

    let carried = carry((&records[..2], &user), &[], (&records, &user));

    assert_eq!(carried.current_pity, with_pity(31).current_pity);
}

#[test]
fn a_five_star_the_records_fully_explain_gets_no_pulls() {
    let user = with_pity(2);
    let records = [
        limited("g1", FILLER, "2026-05-01 10:00:00"),
        limited("g2", FILLER, "2026-05-02 10:00:00"),
        limited("g3", "1010", "2026-05-03 10:00:00"),
    ];

    let carried = carry((&records[..2], &user), &[], (&records, &user));

    assert!(carried.five_pulls.is_empty());
}

#[test]
fn undo_restores_a_current_pity_the_records_have_passed() {
    let records = [
        limited("g1", FILLER, "2026-05-01 10:00:00"),
        limited("g2", FILLER, "2026-05-02 10:00:00"),
        limited("g3", FILLER, "2026-05-03 10:00:00"),
    ];
    let passed = UserData {
        current_pity: [(
            LIMITED,
            CurrentPity {
                five: 1,
                four: Some(7),
            },
        )]
        .into(),
        ..UserData::default()
    };
    let clear = UserChange::SetCurrentPity {
        pool_kind: LIMITED,
        value: None,
    };

    let cleared = apply(&records, &passed, clear);
    let undone = apply(&records, &cleared.user, cleared.undo);

    assert_eq!(
        undone.user.current_pity[&LIMITED],
        CurrentPity {
            five: 3,
            four: Some(7)
        }
    );
}

#[test]
fn undo_of_a_batch_restores_the_current_pity_after_the_records() {
    let records = [limited("g1", FILLER, "2026-05-01 10:00:00")];
    let user = with_pity(2);
    let put = |item_id, time| UserChange::PutManual {
        record: input(item_id, Some(time)),
    };

    let added = apply(
        &records,
        &user,
        UserChange::Batch {
            changes: vec![
                put(FILLER, "2026-05-02 10:00"),
                put("1010", "2026-05-03 10:00"),
            ],
        },
    );
    let undone = apply(&records, &added.user, added.undo);

    assert!(added.user.current_pity.is_empty());
    assert_eq!(undone.user, user);
}
