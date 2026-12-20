use super::*;
use crate::{PreviewRole, RecordRow, UserPreview};

fn preview_of(records: &[InternalRecord], change: UserChange) -> UserPreview {
    user_preview(data(records, &UserData::default()), &map(), &change, None)
        .expect("preview should run")
}

fn rows(preview: &UserPreview) -> Vec<(String, PreviewRole, Option<u64>)> {
    preview
        .timeline
        .iter()
        .map(|row| {
            let id = match &row.row {
                RecordRow::Record { record } => record.record_id.to_string(),
                RecordRow::NoDetail(row) => row.id.clone(),
                RecordRow::CurrentPity(row) => row.id.clone(),
            };
            (id, row.role, row.before.map(|view| view.value))
        })
        .collect()
}

fn row(id: &str, role: PreviewRole, before: Option<u64>) -> (String, PreviewRole, Option<u64>) {
    (id.to_string(), role, before)
}

const CURRENT: &str = "current:monopoly_limited";

#[test]
fn preview_lists_the_focus_and_the_five_stars_it_moves() {
    let records = records();
    let change = UserChange::PutManual {
        record: input("fork_dustbin", Some("2026-05-02")),
    };

    let preview = preview_of(&records, change);

    assert!(preview.ready && preview.warn);
    assert_eq!(
        (preview.total_pulls.before, preview.total_pulls.after),
        (4, 5)
    );
    assert_eq!(
        rows(&preview),
        [
            row(CURRENT, PreviewRole::Other, None),
            row("g4", PreviewRole::Five, Some(3)),
            row("g2", PreviewRole::Same, Some(1)),
            row("preview", PreviewRole::Focus, None),
            row("g1", PreviewRole::Five, None),
        ]
    );
    assert_eq!(preview.effects.len(), 1);
    let effect = &preview.effects[0];
    assert_eq!((effect.record_id.as_str(), effect.from_game), ("g4", true));
    assert_eq!(
        (effect.before.value, effect.after.value, effect.after.state),
        (3, 4, PityState::Exact)
    );

    let earlier = UserChange::PutManual {
        record: input("fork_dustbin", Some("2026-04-30 12:00")),
    };
    let preview = preview_of(&records, earlier);
    assert!(!preview.warn);
    assert_eq!(preview.effects[0].before.state, PityState::AtLeast);
}

#[test]
fn without_an_item_only_the_item_is_reported_and_the_pool_is_shown_as_it_is() {
    let preview = preview_of(
        &records(),
        UserChange::PutManual {
            record: input("", None),
        },
    );

    assert!(!preview.ready);
    assert_eq!(
        preview.problems,
        [UserProblem {
            field: UserProblemField::Item,
            code: UserProblemCode::Required,
            min: None,
            max: None,
            occurrences: None,
        }]
    );
    assert_eq!(
        rows(&preview),
        [
            row(CURRENT, PreviewRole::Other, None),
            row("g4", PreviewRole::Five, None),
            row("g1", PreviewRole::Five, None),
        ]
    );
}

#[test]
fn a_record_still_missing_its_time_is_placed_in_the_preview() {
    let preview = preview_of(
        &records(),
        UserChange::PutManual {
            record: input("fork_dustbin", None),
        },
    );

    assert!(!preview.ready);
    assert_eq!(preview.problems[0].code, UserProblemCode::Required);
    assert_eq!(preview.problems[0].field, UserProblemField::Time);
    assert_eq!(
        rows(&preview).last(),
        Some(&row("preview", PreviewRole::Focus, None))
    );
}

#[test]
fn a_game_edit_with_the_original_values_keeps_its_focus_row() {
    let unchanged = edit("g2", Some("fork_dustbin"), Some("2026-05-02 10:00"), None);

    let preview = preview_of(&records(), unchanged);

    assert!(preview.ready);
    assert!(rows(&preview).contains(&row("g2", PreviewRole::Focus, None)));
}

#[test]
fn the_record_saved_before_stays_in_the_timeline_as_last() {
    let records = records();
    let user = UserData::default();
    let change = UserChange::PutManual {
        record: input("1019", Some("2026-05-03 12:00")),
    };
    let rows_with = |last_id| {
        let preview = user_preview(data(&records, &user), &map(), &change, last_id)
            .expect("preview should run");
        rows(&preview)
            .into_iter()
            .map(|(id, role, _)| (id, role))
            .collect::<Vec<_>>()
    };

    assert!(rows_with(Some("g2")).contains(&("g2".to_string(), PreviewRole::Last)));
    assert!(!rows_with(None).iter().any(|(id, _)| id == "g2"));
}

#[test]
fn a_five_star_without_time_or_period_can_be_saved() {
    let records = records();
    let added = apply(
        &records,
        &UserData::default(),
        UserChange::PutManual {
            record: ManualRecordInput {
                pulls: Some(40),
                ..input("1004", None)
            },
        },
    );

    let record = &added.user.manual[0];
    assert_eq!(
        (record.time.as_deref(), record.occurrence_id.as_deref()),
        (None, None)
    );
}
