use super::*;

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
