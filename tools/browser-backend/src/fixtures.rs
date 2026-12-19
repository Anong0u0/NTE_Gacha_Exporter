use chrono::Local;
use nte_core::{
    GuiError, InternalRecord, ManualRecord, MapBannerOccurrence, MapData, PoolKind, load_map,
};

use super::Dataset;

const LIMITED: &str = "Lottery_Sigrid";
const FORK: &str = "ForkLottery_AnHunQu";

pub fn today(scenario: Option<&str>) -> String {
    match scenario {
        None => Local::now().format("%Y-%m-%d").to_string(),
        Some("unknown-banners") => "2026-08-01".into(),
        Some(_) => "2026-03-20".into(),
    }
}

pub fn map(locale: &str, scenario: &str) -> Result<MapData, GuiError> {
    let mut map = load_map(locale)?;

    // Keep the UAT calendar fixed across releases, including overlapping periods and reruns.
    map.banner_occurrences
        .retain(|o| o.source_id == "Lottery_Permanent");
    for (id, base, name) in [
        ("rare_1", "1004", "Sigrid"),
        ("mock_five_2", "1010", "角色·Nanally"),
        ("rare_item_1", "Dice_ticket_01", "Golden Upgrade Core"),
        ("common_2", "Dice_ticket_02", "道具·Training Log"),
    ] {
        let mut item = map.items[base].clone();
        item.name = name.into();
        map.items.insert(id.into(), item);
    }
    map.items.get_mut("common_2").unwrap().rarity = 3;
    for (id, item) in [(LIMITED, "rare_1"), ("Lottery_Mock", "mock_five_2")] {
        let mut source = map.banner_sources["Lottery_Nanali"].clone();
        source.source_id = id.into();
        source.title = map.items[item].name.clone();
        source.short_title = None;
        source.rate_up_5 = vec![item.into()];
        map.banner_sources.insert(id.into(), source);
    }
    let periods: Vec<[&str; 4]> =
        serde_json::from_str(include_str!("periods.json")).expect("UAT periods");
    for [id, source, from, until] in periods {
        period(&mut map, id, source, from, until);
    }

    if scenario == "latest-five-cross-banner" {
        for (source, title) in [(FORK, "Fork Banner"), (LIMITED, "Character Banner")] {
            map.banner_sources.get_mut(source).unwrap().title = title.into();
            period(
                &mut map,
                &format!("{source}@2026-02"),
                source,
                "2026-02-02",
                "2026-02-28",
            );
            for occurrence in map
                .banner_occurrences
                .iter_mut()
                .filter(|o| o.source_id == source)
            {
                occurrence.version = Some(
                    if occurrence.occurrence_id.ends_with("2026-02") {
                        "1.1"
                    } else {
                        "1.0"
                    }
                    .into(),
                );
            }
        }
    }
    Ok(map)
}

fn period(map: &mut MapData, id: &str, source: &str, from: &str, until: &str) {
    map.banner_occurrences.push(MapBannerOccurrence {
        occurrence_id: id.into(),
        source_id: source.into(),
        active_from: Some(format!("{from} 06:00:00")),
        active_until: Some(format!("{until} 06:00:00")),
        version: None,
    });
}

fn game(id: &str, order: u64, time: &str, source: &str, item: &str, points: i64) -> InternalRecord {
    let fork = source.starts_with("ForkLottery_");
    InternalRecord {
        record_id: id.into(),
        source_order: order,
        record_type: if fork { "fork" } else { "monopoly" }.into(),
        time: Some(time.into()),
        pool_id: if fork { source } else { "CardPool_Character" }.into(),
        lottery_id: (!fork).then(|| source.into()),
        item_id: item.into(),
        count: Some(1),
        roll_points: Some(points),
        roll_label_id: None,
        secondary_item_id: None,
        secondary_count: None,
    }
}

pub fn dataset(scenario: Option<&str>, profile: &str) -> Dataset {
    let mut data = Dataset::default();
    if profile != "default" && scenario != Some("latest-five-cost-distance") {
        return data;
    }
    let Some(scenario) = scenario else {
        data.records = vec![
            game(
                "demo-1",
                1,
                "2026-05-04 18:00:00",
                "Lottery_Nanali",
                "1019",
                2,
            ),
            game(
                "demo-2",
                2,
                "2026-05-04 18:01:00",
                "Lottery_Nanali",
                "1010",
                3,
            ),
            game(
                "demo-3",
                3,
                "2026-05-04 18:02:00",
                "ForkLottery_Nanali",
                "fork_TigerTally",
                1,
            ),
        ];
        return data;
    };
    match scenario {
        "empty" => return data,
        "latest-five-cross-banner" => return cross_banner(),
        "latest-five-cost-distance" => cost_history(&mut data),
        _ => data.records.push(game(
            "mock-2",
            1,
            "2026-01-07 20:11:00",
            FORK,
            "fork_Rose",
            1,
        )),
    }
    data.records.extend([
        game("mock-3", 2, "2026-01-08 19:22:00", LIMITED, "common_2", 2),
        game("mock-4", 3, "2026-01-09 21:40:00", LIMITED, "rare_1", 3),
        game(
            "mock-5",
            4,
            "2026-01-10 18:05:00",
            LIMITED,
            "rare_item_1",
            4,
        ),
    ]);
    if scenario == "manual-records" {
        data.records.push(game(
            "mock-fork-off",
            0,
            "2026-01-06 20:00:00",
            FORK,
            "fork_Arachne",
            1,
        ));
        data.user = serde_json::from_str(include_str!("manual.json")).expect("manual fixture");
    }
    if scenario == "unknown-banners" {
        data.records.extend([
            game(
                "mock-unknown-limited",
                5,
                "2026-08-01 10:00:00",
                "Lottery_Unknown",
                "unknown_limited_item",
                1,
            ),
            game(
                "mock-unknown-fork",
                6,
                "2026-08-01 10:01:00",
                "ForkLottery_KaesiNew",
                "unknown_fork_item",
                1,
            ),
        ]);
    }
    data
}

// A detailed opening pull makes the start of each history known to the planner.
fn first_pull(id: &str, pool_kind: PoolKind, item: &str, time: &str) -> ManualRecord {
    ManualRecord {
        id: id.into(),
        pool_kind,
        occurrence_id: None,
        item_id: item.into(),
        time: Some(time.into()),
        pulls: None,
        roll_points: None,
        count: Some(1),
        detail: true,
        batch: None,
    }
}

fn cost_history(data: &mut Dataset) {
    data.user.manual.push(first_pull(
        "m1",
        PoolKind::ForkLottery,
        "fork_dustbin",
        "2026-01-12 20:00:01",
    ));
    for i in 2..=300 {
        let item = match i {
            80 | 156 | 160 | 192 | 208 | 288 => "fork_Rose",
            100 | 157..=159 | 267 | 268 => "fork_Arachne",
            _ => "fork_dustbin",
        };
        let time = format!("2026-01-12 20:{:02}:{:02}", i / 60, i % 60);
        data.records.push(game(
            &format!("mock-fork-cost-{i}"),
            i,
            &time,
            FORK,
            item,
            1,
        ));
    }
}

fn cross_banner() -> Dataset {
    let mut data = Dataset::default();
    data.user.manual = vec![
        first_pull(
            "m1",
            PoolKind::ForkLottery,
            "fork_dustbin",
            "2026-01-27 20:00:00",
        ),
        first_pull(
            "m2",
            PoolKind::MonopolyLimited,
            "common_2",
            "2026-01-27 20:00:00",
        ),
    ];
    for i in 2..=60 {
        let date = if i <= 40 { "2026-01-27" } else { "2026-02-02" };
        let time = format!("{date} 20:00:{:02}", i - 1);
        let (id, item) = match i {
            35 => ("mock-cross-fork-old-off-rate".into(), "fork_Arachne"),
            60 => ("mock-cross-fork-new-up".into(), "fork_Rose"),
            _ => (format!("fork-{i}"), "fork_dustbin"),
        };
        data.records.push(game(&id, i, &time, FORK, item, 1));
        let (id, item) = if i == 60 {
            ("mock-cross-character-new-up".into(), "rare_1")
        } else {
            (format!("limited-{i}"), "common_2")
        };
        data.records.push(game(&id, i, &time, LIMITED, item, 1));
    }
    data
}
