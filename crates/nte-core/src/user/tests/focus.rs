use super::*;

#[test]
fn generated_ids_follow_the_current_records_through_a_mixed_batch() {
    let records = records();
    let user = UserData {
        manual: vec![manual(
            "m9000000000000000",
            "fork_dustbin",
            Some("2026-05-02"),
        )],
        ..UserData::default()
    };
    let put = |id: Option<&str>| UserChange::PutManual {
        record: ManualRecordInput {
            id: id.map(str::to_owned),
            ..input("fork_dustbin", Some("2026-05-02 11:00"))
        },
    };
    let added = apply(
        &records,
        &user,
        UserChange::Batch {
            changes: vec![
                put(None),
                put(None),
                put(Some("m9100000000000000")),
                put(None),
                UserChange::DeleteManual {
                    id: "m9100000000000001".into(),
                },
                UserChange::DeleteManual {
                    id: "m9100000000000000".into(),
                },
                put(None),
            ],
        },
    );
    assert_eq!(added.focus.as_deref(), Some("m9000000000000003"));
    assert_eq!(apply(&records, &added.user, added.undo).user, user);
}

#[test]
fn a_batch_focuses_its_last_focused_change() {
    let records = records();
    let put = |time| UserChange::PutManual {
        record: input("fork_dustbin", Some(time)),
    };

    let added = apply(
        &records,
        &UserData::default(),
        UserChange::Batch {
            changes: vec![
                put("2026-05-02 11:00"),
                put("2026-05-02 12:00"),
                UserChange::SetCurrentPity {
                    pool_kind: LIMITED,
                    value: None,
                },
            ],
        },
    );

    let last = added
        .user
        .manual
        .iter()
        .find(|record| record.time.as_deref() == Some("2026-05-02 12:00:00"))
        .expect("the second record is added");
    assert_eq!(added.focus.as_ref(), Some(&last.id));
}

#[test]
fn current_pity_is_focused_only_while_a_user_value_is_kept() {
    let records = records();
    let user = UserData::default();

    let raised = apply(&records, &user, set_pity(5, None));
    let auto = apply(&records, &user, set_pity(0, None));
    let cleared = apply(
        &records,
        &raised.user,
        UserChange::SetCurrentPity {
            pool_kind: LIMITED,
            value: None,
        },
    );

    assert_eq!(raised.focus.as_deref(), Some("current:monopoly_limited"));
    assert_eq!((auto.focus, cleared.focus), (None, None));
}
