use chrono::{Duration, NaiveDateTime};
use nte_pattern::lazy_regex;

use super::table::stamp;
use super::*;
use crate::load_map;
use crate::timeline::user_occurrences;

mod rows;

const SAMPLE: &str = include_str!("../../tests/fixtures/table-import-sample.tsv");
const GAME_FROM: &str = "2026-06-20 12:41:00";
const GAME_UNTIL: &str = "2026-10-16 20:27:15";
const FIXES: [(u64, &str); 2] = [(52, "1020"), (62, "fork_Kite")];
const FIVE_LIST: &str = "道具\t抽數\n明音凜\t69\n卡厄斯\t70\n安魂曲\t64\n浔\t71\nNanally\t38";

fn context(records: Vec<TableImportExisting>) -> TableImportContext<'static> {
    let maps = ["zh-Hant", "zh-CN", "en", "ja"]
        .map(|locale| crate::bundled_map(locale).expect("map should load"))
        .to_vec();
    let occurrences = user_occurrences(maps[0])
        .into_iter()
        .filter_map(|o| {
            Some(TableImportOccurrence {
                occurrence_id: o.occurrence_id,
                pool_kind: o.pool_kind,
                source_id: o.source_id,
                active_from: o.active_from?,
                active_until: o.active_until?,
            })
        })
        .collect();
    TableImportContext {
        importer: TableImporter(Arc::new(Lexicon::new(&maps))),
        occurrences,
        pools: vec![TableImportPool {
            pool_kind: PoolKind::MonopolyLimited,
            game_from: Some(GAME_FROM.to_string()),
            game_until: Some(GAME_UNTIL.to_string()),
            records,
        }],
        today: "2026-12-19".to_string(),
    }
}

fn empty_context() -> TableImportContext<'static> {
    let mut ctx = context(Vec::new());
    ctx.pools.clear();
    ctx
}

fn existing(id: &str, manual: bool, item_id: &str, time: Option<&str>) -> TableImportExisting {
    TableImportExisting {
        id: id.into(),
        manual,
        item_id: item_id.into(),
        time: time.map(Into::into),
        occurrence_id: None,
        gift: false,
        five: None,
        edit: None,
        original: None,
    }
}

fn item_id(name: &str) -> String {
    let map = load_map("zh-Hant").expect("map should load");
    map.items
        .iter()
        .find(|(_, item)| item.name == name)
        .map(|(id, _)| id.clone())
        .unwrap_or_else(|| panic!("unknown item name: {name}"))
}

fn game_records() -> Vec<TableImportExisting> {
    let mut records = SAMPLE
        .lines()
        .skip(1)
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .filter(|cells| cells[0] >= GAME_FROM)
        .enumerate()
        .map(|(index, cells)| TableImportExisting {
            gift: cells[5] == "集點贈禮",
            ..existing(
                &format!("g{index}"),
                false,
                &item_id(cells[3]),
                Some(cells[0]),
            )
        })
        .collect::<Vec<_>>();
    records.reverse();
    records
}

fn preview(
    text: &str,
    ctx: &TableImportContext,
    shift: i64,
    odd_as_new: bool,
    fixes: &[(u64, &str)],
) -> TableImportPreview {
    let request = TableImportRequest {
        text: text.to_string(),
        path: None,
        time_shift_hours: shift,
        odd_as_new,
        fixes: fixes
            .iter()
            .map(|(line, id)| (*line, id.to_string()))
            .collect(),
    };
    parse_table_import(&request, ctx).expect("preview should succeed")
}

fn counts(preview: &TableImportPreview) -> [u64; 6] {
    let c = &preview.counts;
    [c.all, c.new, c.have, c.check, c.odd, c.skip]
}

fn changes(preview: &TableImportPreview) -> &[UserChange] {
    match &preview.changes {
        UserChange::Batch { changes } => changes,
        other => panic!("changes should be a batch: {other:?}"),
    }
}

fn unbatched(preview: &TableImportPreview) -> Vec<UserChange> {
    changes(preview)
        .iter()
        .cloned()
        .map(|change| match change {
            UserChange::PutManual { record } => UserChange::PutManual {
                record: ManualRecordInput {
                    batch: None,
                    ..record
                },
            },
            other => other,
        })
        .collect()
}

fn puts(preview: &TableImportPreview) -> Vec<&ManualRecordInput> {
    changes(preview)
        .iter()
        .filter_map(|change| match change {
            UserChange::PutManual { record } => Some(record),
            _ => None,
        })
        .collect()
}

fn utc(text: &str) -> String {
    text.lines()
        .map(|line| {
            match NaiveDateTime::parse_from_str(&line[..19.min(line.len())], "%Y-%m-%d %H:%M:%S") {
                Ok(time) => format!(
                    "{}{}",
                    (time - Duration::hours(8)).format("%Y-%m-%d %H:%M:%S"),
                    &line[19..]
                ),
                Err(_) => line.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn sample_sheet_marks_have_and_suggests_typo_fixes() {
    let ctx = context(game_records());
    let first = preview(SAMPLE, &ctx, 0, false, &[]);
    assert_eq!(counts(&first), [271, 225, 44, 2, 0, 0]);
    let typos = first
        .rows
        .iter()
        .filter(|row| row.status == TableImportStatus::Check)
        .map(|row| (row.line, row.suggestions.clone()))
        .collect::<Vec<_>>();
    assert_eq!(
        typos,
        [
            (52, vec!["1020".to_string()]),
            (62, vec!["fork_Kite".to_string()])
        ]
    );
    assert_eq!(first.suggested_shift_hours, None);
    let rows_only = SAMPLE.split_once('\n').expect("header").1;
    let headerless = preview(rows_only, &ctx, 0, false, &[]);
    assert_eq!(counts(&headerless), [271, 225, 44, 2, 0, 0]);
    let notes = |p: &TableImportPreview| p.rows.iter().map(|row| row.note).collect::<Vec<_>>();
    assert_eq!(notes(&headerless), notes(&first)[..]);

    let fixed = preview(SAMPLE, &ctx, 0, false, &FIXES);
    assert_eq!(counts(&fixed), [271, 227, 44, 0, 0, 0]);
    let added = puts(&fixed);
    assert_eq!(added.len(), 227);
    assert_eq!(
        added[0].time.as_deref(),
        Some("2026-04-30 17:01:00"),
        "由舊到新加入"
    );
    assert!(
        added
            .iter()
            .all(|record| record.detail && record.occurrence_id.is_some())
    );
    let nanali = added
        .iter()
        .find(|record| record.time.as_deref() == Some("2026-05-08 21:14:00"));
    assert_eq!(
        nanali.and_then(|record| record.occurrence_id.as_deref()),
        Some("Lottery_Nanali@2026-04")
    );
    let gifts = fixed
        .rows
        .iter()
        .filter(|row| {
            row.status == TableImportStatus::New && row.note == Some(TableImportNote::Gift)
        })
        .count();
    assert_eq!(gifts, 20);
    assert_eq!(
        added
            .iter()
            .filter(|record| record.roll_points == Some(0))
            .count(),
        gifts
    );

    let mut records = game_records();
    records.extend(
        added
            .iter()
            .enumerate()
            .map(|(index, record)| TableImportExisting {
                gift: record.roll_points == Some(0),
                ..existing(
                    &format!("m{index}"),
                    true,
                    &record.item_id,
                    record.time.as_deref(),
                )
            }),
    );
    let again = preview(SAMPLE, &context(records), 0, false, &FIXES);
    assert_eq!(counts(&again), [271, 0, 271, 0, 0, 0]);
    assert!(changes(&again).is_empty());
}

#[test]
fn minute_only_times_still_match_game_records() {
    let text = lazy_regex!(r"(\d\d:\d\d):\d\d\t").replace_all(SAMPLE, "$1\t");
    let ctx = context(game_records());
    let fixed = preview(&text, &ctx, 0, false, &FIXES);
    assert_eq!(counts(&fixed), [271, 227, 44, 0, 0, 0]);
    assert_eq!(puts(&fixed)[0].time.as_deref(), Some("2026-04-30 17:01:00"));
}

#[test]
fn rows_take_the_closest_of_two_same_records() {
    let five = |id, time, pulls, exact| TableImportExisting {
        five: Some(TableImportFive { pulls, exact }),
        ..existing(id, false, "1010", Some(time))
    };
    let ctx = context(vec![
        existing("m1", true, "fork_dustbin", Some("2026-10-01")),
        existing("g1", false, "fork_dustbin", Some("2026-10-01 10:00:00")),
        five("g2", "2026-10-02 10:00:10", 57, false),
        five("g3", "2026-10-02 10:00:30", 8, true),
    ]);
    let name = |id: &str| ctx.importer.map().item_name(id);

    let text = format!(
        "時間\t道具\t抽數\n2026-10-02 10:00\t{five}\t8\n2026-10-02 10:00\t{five}\t60\n2026-10-01 10:00:00\t{three}\t\n2026-10-01\t{three}\t",
        five = name("1010"),
        three = name("fork_dustbin"),
    );
    let result = preview(&text, &ctx, 0, false, &[]);

    assert_eq!(counts(&result), [4, 1, 3, 0, 0, 0]);
    assert_eq!(
        unbatched(&result),
        [UserChange::EditGame {
            record_id: "g2".to_string(),
            item_id: None,
            time: None,
            five_pulls: Some(60),
        }]
    );
}

#[test]
fn whole_sheet_eight_hours_early_is_detected_and_shifted() {
    let ctx = context(game_records());
    let early = utc(SAMPLE);
    let plain = preview(&early, &ctx, 0, false, &FIXES);
    assert_eq!(counts(&plain), [271, 227, 0, 0, 44, 0]);
    assert_eq!(plain.suggested_shift_hours, Some(8));

    let accepted = preview(&early, &ctx, 0, true, &FIXES);
    assert_eq!(counts(&accepted), [271, 271, 0, 0, 0, 0]);
    assert_eq!(accepted.suggested_shift_hours, Some(8));

    let shifted = preview(&early, &ctx, 8, false, &FIXES);
    assert_eq!(counts(&shifted), [271, 227, 44, 0, 0, 0]);
    assert_eq!(shifted.suggested_shift_hours, Some(8));
    let times = |p: &TableImportPreview| puts(p).iter().map(|r| r.time.clone()).collect::<Vec<_>>();
    assert_eq!(
        times(&shifted),
        times(&preview(SAMPLE, &ctx, 0, false, &FIXES))
    );

    let day = |text: &str| {
        text.lines()
            .filter(|line| line.starts_with("2026-06-20"))
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    let header = SAMPLE.lines().next().expect("header").to_string();
    let mixed = [vec![header], day(SAMPLE), day(&early)].concat().join("\n");
    let half = preview(&mixed, &ctx, 0, false, &[]);
    assert_eq!(counts(&half), [88, 0, 44, 0, 44, 0]);
    assert_eq!(half.suggested_shift_hours, None);
    assert_eq!(
        counts(&preview(&mixed, &ctx, 0, true, &[])),
        [88, 44, 44, 0, 0, 0]
    );
}

#[test]
fn five_star_list_fills_open_pulls_and_skips_known() {
    let five = |pulls, exact| Some(TableImportFive { pulls, exact });
    let ctx = context(vec![
        TableImportExisting {
            five: five(36, false),
            ..existing("kaesi", false, "1071", Some("2026-06-20 12:42:33"))
        },
        TableImportExisting {
            five: five(69, true),
            ..existing("mingyin", false, "1057", Some("2026-10-16 20:26:48"))
        },
    ]);
    let list = preview(FIVE_LIST, &ctx, 0, false, &[]);
    assert_eq!(counts(&list), [5, 4, 1, 0, 0, 0]);
    let no_header = FIVE_LIST.split_once('\n').expect("header").1;
    assert_eq!(
        counts(&preview(no_header, &ctx, 0, false, &[])),
        [5, 4, 1, 0, 0, 0]
    );
    let notes = list
        .rows
        .iter()
        .map(|row| (row.status, row.note))
        .collect::<Vec<_>>();
    use TableImportStatus::{Have, New};
    assert_eq!(
        notes,
        [
            (Have, None),
            (New, Some(TableImportNote::Pulls)),
            (New, None),
            (New, None),
            (New, None)
        ]
    );
    let manual = |item_id: &str, occurrence: &str, pulls| UserChange::PutManual {
        record: ManualRecordInput {
            id: None,
            pool_kind: PoolKind::MonopolyLimited,
            occurrence_id: Some(occurrence.to_string()),
            item_id: item_id.to_string(),
            time: None,
            pulls: Some(pulls),
            roll_points: None,
            count: None,
            detail: false,
            batch: None,
        },
    };
    let fill = UserChange::EditGame {
        record_id: "kaesi".to_string(),
        item_id: None,
        time: None,
        five_pulls: Some(70),
    };
    assert_eq!(
        unbatched(&list),
        [
            fill,
            manual("1004", "Lottery_AnHunQu@2026-05", 64),
            manual("1052", "Lottery_Xun@2026-05", 71),
            manual("1010", "Lottery_Nanali@2026-04", 38),
        ]
    );
}

#[test]
fn rows_replace_coarser_manual_records() {
    let mut records = game_records();
    records.push(TableImportExisting {
        occurrence_id: Some("Lottery_AnHunQu@2026-05".into()),
        five: Some(TableImportFive {
            pulls: 64,
            exact: true,
        }),
        ..existing("m1", true, "1004", None)
    });
    records.push(existing(
        "m2",
        true,
        &item_id("角色·海月"),
        Some("2026-04-30"),
    ));
    let fixed = preview(SAMPLE, &context(records), 0, false, &FIXES);
    assert_eq!(counts(&fixed), [271, 227, 44, 0, 0, 0]);
    let replaced = fixed
        .rows
        .iter()
        .filter(|row| row.note == Some(TableImportNote::Replaces))
        .filter_map(|row| row.record.as_ref())
        .map(|record| (record.item_id.clone(), record.pulls))
        .collect::<Vec<_>>();
    assert_eq!(replaced.len(), 2);
    assert_eq!(
        replaced[0],
        ("1004".to_string(), Some(64)),
        "keeps the pulls the user entered"
    );
    assert_eq!(replaced[1].0, item_id("角色·海月"));
    assert_eq!(
        &changes(&fixed)[..2],
        [
            UserChange::DeleteManual {
                id: "m1".to_string()
            },
            UserChange::DeleteManual {
                id: "m2".to_string()
            },
        ]
    );
}

#[test]
fn stamp_reads_game_sheet_and_english_dates() {
    let cases = [
        ("2026-06-05 23:02:15", Some("2026-06-05 23:02:15")),
        ("2026-02-29 12:00:00", None),
        ("2026-06-05 23:59:60", None),
        ("2026年6月5日 23:02:15", Some("2026-06-05 23:02:15")),
        ("2026/6/5 下午 11:02:15", Some("2026-06-05 23:02:15")),
        ("2026　年　6月5日 下午　1：05", Some("2026-06-05 13:05")),
        ("2026/6/5 上午 12:05", Some("2026-06-05 00:05")),
        ("Jun 5, 2026 23:02:15", Some("2026-06-05 23:02:15")),
        ("2026/6/5", Some("2026-06-05")),
        ("2026/6/5 11:02 PM", Some("2026-06-05 23:02")),
        ("2026/2/30", None),
        ("5 月", None),
    ];
    for (text, want) in cases {
        assert_eq!(stamp(text).as_deref(), want, "{text}");
    }
}

#[test]
fn names_get_typo_and_ambiguity_suggestions() {
    let ctx = empty_context();
    let first_row = |text: &str| preview(text, &ctx, 0, false, &[]).rows.remove(0);
    for (name, want) in [
        ("哈尼亞", vec!["1020"]),
        ("白臧", vec!["1023"]),
        ("安魂", vec!["1004"]),
        ("Lacrimossa", vec!["1004"]),
        ("完全不對", vec![]),
        (
            "Clear Skies",
            vec!["Fashion_character_1071_01", "fork_PaperPlane"],
        ),
    ] {
        let row = first_row(&format!("道具\t抽數\n{name}\t50"));
        assert_eq!(row.status, TableImportStatus::Check, "{name}");
        assert_eq!(row.suggestions, want, "{name}");
    }
    for text in ["道具\nArc·Clear Skies", "道具\t稀有度\nClear Skies\t4"] {
        assert_eq!(
            first_row(text).item_id.as_deref(),
            Some("fork_PaperPlane"),
            "{text}"
        );
    }
}

#[test]
fn rows_without_header_infer_columns_and_flag_bad_dates() {
    let text = "2026年6月5日 23:02:15\t限定池\t危險遊戲\r\n2026/5/32 23:02\t限定池\t拔刀\r\n";
    let result = preview(text, &empty_context(), 0, false, &[]);
    assert_eq!(
        (
            result.rows[0].time_text.as_str(),
            result.rows[0].item_text.as_str()
        ),
        ("2026年6月5日 23:02:15", "危險遊戲")
    );
    let lines = result.rows.iter().map(|row| row.line).collect::<Vec<_>>();
    assert_eq!(lines, [1, 2]);
    assert_eq!(counts(&result), [2, 1, 0, 1, 0, 0]);
    let bad = &result.rows[1];
    assert_eq!((bad.status, bad.note), (TableImportStatus::Check, None));
    assert!(bad.item_id.is_some());
    assert_eq!(
        puts(&result)[0].time.as_deref(),
        Some("2026-06-05 23:02:15")
    );
}

#[test]
fn app_csv_export_is_read_in_any_language() {
    let csv = "Acquisition Time,global_pull_no,Pool Type,Pool,Item Name,Quantity,Roll Result,Extra Reward,Extra Reward Quantity,lottery_id,banner_id,banner_name,pull_no\n\
2026-12-01 05:14:07,1359,Standard Board,Strange Encounters,\"Arc·\"\"Real Music\"\"\",1,5,Item·Warp Piece,2,Lottery_Permanent,Lottery_Permanent,Strange Encounters,389\n\
2026-11-11 12:24:55,,Limited Board,Android Dreams,Arc·Clear Skies,1,Points Gift,,,Lottery_YeErMu,Lottery_YeErMu,Android Dreams,\n\
2026-11-11 12:15:23,,Limited Board,Android Dreams,Item·Warp Piece,30,Slumberland,,,Lottery_YeErMu,Lottery_YeErMu,Android Dreams,\n\
2026-11-11 12:20:41,1327,Arc Research,Echo Special,Arc·Echoes on Hold,1,,,,,ForkLottery_YeErMu,Echo Special,30";
    let csv = format!("\u{feff}{}\r\n", csv.replace('\n', "\r\n"));
    let result = preview(&csv, &empty_context(), 0, false, &[]);
    assert_eq!(counts(&result), [4, 4, 0, 0, 0, 0]);
    let lines = result.rows.iter().map(|row| row.line).collect::<Vec<_>>();
    assert_eq!(lines, [2, 3, 4, 5]);
    let summary = puts(&result)
        .iter()
        .map(|r| (r.pool_kind, r.item_id.as_str(), r.roll_points, r.count))
        .collect::<Vec<_>>();
    assert_eq!(
        summary,
        [
            (PoolKind::ForkLottery, "fork_elyms", None, Some(1)),
            (
                PoolKind::MonopolyLimited,
                "Dice_ticket_01",
                Some(4_294_967_295),
                Some(30)
            ),
            (
                PoolKind::MonopolyLimited,
                "fork_PaperPlane",
                Some(0),
                Some(1)
            ),
            (
                PoolKind::MonopolyStandard,
                "fork_appliance",
                Some(5),
                Some(1)
            ),
        ]
    );
}

#[test]
fn request_and_preview_use_frontend_json_shape() {
    let request: TableImportRequest = serde_json::from_str(
        r#"{"text":"道具\t抽數\n哈尼亞\t50","time_shift_hours":0,"odd_as_new":false,"fixes":{"2":"1020"}}"#,
    )
    .expect("request should parse");
    assert_eq!(request.fixes.get(&2).map(String::as_str), Some("1020"));
    let json = serde_json::to_value(
        parse_table_import(&request, &empty_context()).expect("preview should succeed"),
    )
    .expect("preview should serialize");
    assert_eq!(json["rows"][0]["status"], "check");
    assert_eq!(json["rows"][0]["item_id"], "1020");
    assert_eq!(json["changes"]["kind"], "batch");
}
