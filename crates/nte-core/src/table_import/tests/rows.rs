use super::*;
use crate::{OriginalRecord, UserProblem, UserProblemBound, UserProblemCode, UserProblemField};

#[test]
fn an_empty_fix_skips_the_row() {
    let ctx = context(game_records());
    let skipped = preview(SAMPLE, &ctx, 0, false, &[(52, "1020"), (62, "")]);
    assert_eq!(counts(&skipped), [271, 226, 44, 0, 0, 1]);
    let row = skipped
        .rows
        .iter()
        .find(|row| row.line == 62)
        .expect("line 62");
    assert_eq!(
        (row.status, row.record.as_ref()),
        (TableImportStatus::Skip, None)
    );
    assert_eq!(puts(&skipped).len(), 226);
}

#[test]
fn app_csv_rows_are_read_by_their_source_and_gift_kind() {
    let csv = "Acquisition Time,Pool Type,Pool,Item Name,Quantity,Roll Result,pull_no,Source\n\
2026-11-11 12:24:55,Limited Board,Android Dreams,Arc·Clear Skies,1,Points Gift,,game\n\
2026-11-11 12:15:23,Limited Board,Android Dreams,Item·Warp Piece,30,Slumberland,,game\n\
2026-11-11 12:10:00,Limited Board,Android Dreams,Arc·Clear Skies,1,3,,hidden\n\
2026-11-11 12:05:00,Limited Board,Android Dreams,Arc·Clear Skies,1,,,game";

    let result = preview(csv, &empty_context(), 0, false, &[]);

    let rows = result
        .rows
        .iter()
        .map(|row| (row.status, row.note))
        .collect::<Vec<_>>();
    use TableImportStatus::{New, Skip};
    assert_eq!(
        rows,
        [
            (New, Some(TableImportNote::Gift)),
            (New, Some(TableImportNote::Sleep)),
            (Skip, Some(TableImportNote::Hidden)),
            (New, Some(TableImportNote::Gift)),
        ]
    );
    assert_eq!(puts(&result).len(), 3);
}

#[test]
fn a_five_star_with_several_periods_is_added_without_one() {
    let list = preview(
        "道具\t抽數\n安魂曲\t64\n浔\t71",
        &empty_context(),
        0,
        false,
        &[],
    );

    assert_eq!(counts(&list), [2, 2, 0, 0, 0, 0]);
    assert!(
        puts(&list)
            .iter()
            .all(|record| record.time.is_none() && record.occurrence_id.is_none())
    );
}

#[test]
fn new_rows_that_user_apply_would_refuse_need_a_check() {
    let list = preview(
        "道具\t抽數\n安魂曲\t64\n浔\t710",
        &context(game_records()),
        0,
        false,
        &[],
    );

    assert_eq!(counts(&list), [2, 1, 0, 1, 0, 0]);
    assert_eq!(
        list.rows[1].problem,
        Some(UserProblem {
            field: UserProblemField::Pulls,
            code: UserProblemCode::Range,
            min: Some(UserProblemBound::Number(1)),
            max: Some(UserProblemBound::Number(90)),
            occurrences: None,
        })
    );
    assert_eq!(puts(&list).len(), 1);
}

#[test]
fn rows_matching_an_edited_game_record_before_the_edit_are_had() {
    let time = "2026-06-20 12:42:33";
    let name = &load_map("zh-Hant").expect("map should load").items["1071"].name;
    let text = format!("獲得時間\t道具名稱\n{time}\t{name}");
    let edited = |original| TableImportExisting {
        original,
        ..existing("g1", false, "1004", Some(time))
    };
    let before = Some(OriginalRecord {
        item_id: "1071".to_string(),
        item_name: name.clone(),
        time: Some(time.to_string()),
    });

    let status =
        |original| preview(&text, &context(vec![edited(original)]), 0, false, &[]).rows[0].status;

    assert_eq!(status(before), TableImportStatus::Have);
    assert_eq!(status(None), TableImportStatus::Odd);
}

#[test]
fn one_import_adds_its_records_in_one_batch() {
    let fixed = preview(SAMPLE, &empty_context(), 0, false, &FIXES);

    let batches = puts(&fixed)
        .iter()
        .map(|record| record.batch.clone())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(batches.len(), 1);
    assert!(
        batches
            .first()
            .cloned()
            .flatten()
            .is_some_and(|batch| batch.starts_with('b'))
    );
}
