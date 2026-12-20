fn rarity_distribution_from_display_refs<'a>(
    records: impl IntoIterator<Item = &'a SharedRecord>,
) -> Vec<RarityBucket> {
    let mut counts: BTreeMap<u8, u64> = BTreeMap::new();
    for record in records {
        if !record.derived.counts_as_pull {
            continue;
        }
        if let Some(rarity) = record.reward.rarity {
            *counts.entry(rarity).or_default() += 1;
        }
    }
    let known_total = counts.values().sum::<u64>();
    counts
        .into_iter()
        .rev()
        .map(|(rarity, count)| RarityBucket {
            rarity,
            count,
            percent: if known_total == 0 {
                0.0
            } else {
                count as f64 / known_total as f64
            },
        })
        .collect()
}

fn hit_rarity_distribution_from_display_refs<'a>(
    records: impl IntoIterator<Item = &'a SharedRecord>,
) -> Vec<RarityBucket> {
    let mut counts: BTreeMap<u8, u64> = BTreeMap::new();
    for record in records {
        if !record.derived.counts_as_pull {
            continue;
        }
        match record.derived.hit_rarity {
            Some(5) if record.derived.rate_up_result == RateUpResult::Up => {
                *counts.entry(5).or_default() += 1;
            }
            Some(rarity @ (3 | 4)) => {
                *counts.entry(rarity).or_default() += 1;
            }
            _ => {}
        }
    }
    let known_total = counts.values().sum::<u64>();
    counts
        .into_iter()
        .rev()
        .map(|(rarity, count)| RarityBucket {
            rarity,
            count,
            percent: if known_total == 0 {
                0.0
            } else {
                count as f64 / known_total as f64
            },
        })
        .collect()
}

fn pull_rarity_distribution_from_display_refs<'a>(
    records: impl IntoIterator<Item = &'a SharedRecord>,
    pool_kind: PoolKind,
    no_detail_pulls: u64,
) -> Vec<PullRarityBucket> {
    let mut counts: BTreeMap<PullRarityBucketKey, u64> = BTreeMap::new();
    counts.insert(PullRarityBucketKey::NoDetail, no_detail_pulls);
    let mut total = no_detail_pulls;
    for record in records {
        if !record.derived.counts_as_pull {
            continue;
        }
        total += 1;
        *counts
            .entry(pull_rarity_bucket_key(record, pool_kind))
            .or_default() += 1;
    }
    pull_rarity_bucket_order(pool_kind)
        .into_iter()
        .chain([PullRarityBucketKey::NoDetail])
        .filter_map(|key| {
            let count = counts.get(&key).copied().unwrap_or_default();
            (count > 0).then(|| PullRarityBucket {
                key,
                rarity: pull_rarity_bucket_rarity(key),
                count,
                percent: if total == 0 {
                    0.0
                } else {
                    count as f64 / total as f64
                },
            })
        })
        .collect()
}

fn pull_rarity_bucket_key(record: &SharedRecord, pool_kind: PoolKind) -> PullRarityBucketKey {
    match record.reward.rarity {
        Some(5) => match pool_kind {
            PoolKind::MonopolyLimited | PoolKind::MonopolyStandard => {
                if record.reward.item_kind == ItemKind::Character {
                    PullRarityBucketKey::FiveCharacter
                } else {
                    PullRarityBucketKey::FiveItem
                }
            }
            PoolKind::ForkLottery => {
                if record.derived.hit_rarity == Some(5) {
                    match record.derived.rate_up_result {
                        RateUpResult::Up => PullRarityBucketKey::FiveUp,
                        RateUpResult::OffRate => PullRarityBucketKey::FiveNonUp,
                        RateUpResult::NotApplicable | RateUpResult::Unknown => {
                            PullRarityBucketKey::FiveItem
                        }
                    }
                } else {
                    PullRarityBucketKey::FiveItem
                }
            }
        },
        Some(4) => match pool_kind {
            PoolKind::MonopolyLimited | PoolKind::MonopolyStandard => {
                if record.reward.item_kind == ItemKind::Character {
                    PullRarityBucketKey::FourCharacter
                } else {
                    PullRarityBucketKey::FourItem
                }
            }
            PoolKind::ForkLottery if record.derived.hit_rarity == Some(4) => {
                PullRarityBucketKey::FourHit
            }
            PoolKind::ForkLottery => PullRarityBucketKey::FourItem,
        },
        Some(3) => PullRarityBucketKey::Three,
        Some(_) | None => PullRarityBucketKey::Unknown,
    }
}

fn pull_rarity_bucket_order(pool_kind: PoolKind) -> Vec<PullRarityBucketKey> {
    match pool_kind {
        PoolKind::MonopolyLimited => vec![
            PullRarityBucketKey::FiveCharacter,
            PullRarityBucketKey::FiveItem,
            PullRarityBucketKey::FourCharacter,
            PullRarityBucketKey::FourItem,
            PullRarityBucketKey::Three,
            PullRarityBucketKey::Unknown,
        ],
        PoolKind::MonopolyStandard => vec![
            PullRarityBucketKey::FiveCharacter,
            PullRarityBucketKey::FiveItem,
            PullRarityBucketKey::FourCharacter,
            PullRarityBucketKey::FourItem,
            PullRarityBucketKey::Three,
            PullRarityBucketKey::Unknown,
        ],
        PoolKind::ForkLottery => vec![
            PullRarityBucketKey::FiveUp,
            PullRarityBucketKey::FiveNonUp,
            PullRarityBucketKey::FiveItem,
            PullRarityBucketKey::FourHit,
            PullRarityBucketKey::FourItem,
            PullRarityBucketKey::Three,
            PullRarityBucketKey::Unknown,
        ],
    }
}

fn pull_rarity_bucket_rarity(key: PullRarityBucketKey) -> Option<u8> {
    match key {
        PullRarityBucketKey::FiveUp
        | PullRarityBucketKey::FiveNonUp
        | PullRarityBucketKey::FiveCharacter
        | PullRarityBucketKey::FiveItem => Some(5),
        PullRarityBucketKey::FourCharacter
        | PullRarityBucketKey::FourHit
        | PullRarityBucketKey::FourItem => Some(4),
        PullRarityBucketKey::Three => Some(3),
        PullRarityBucketKey::Unknown | PullRarityBucketKey::NoDetail => None,
    }
}

fn item_ranking_from_display_refs<'a>(
    records: impl IntoIterator<Item = &'a SharedRecord>,
) -> Vec<ItemRank> {
    let mut counts = HashMap::new();
    for record in records {
        if record.derived.counts_as_pull {
            let reward = &record.reward;
            let key = (reward.item_id.as_str(), reward.count.unwrap_or(1));
            let (_, count) = counts.entry(key).or_insert((reward, 0));
            *count += 1;
        }
    }
    let mut ranking = counts
        .into_iter()
        .map(|((item_id, reward_count), (reward, count))| ItemRank {
            item_id: item_id.to_owned(),
            item_name: reward.item_name.to_string(),
            item_asset_refs: reward.item_asset_refs.clone(),
            rarity: reward.rarity,
            reward_count,
            count,
        })
        .collect::<Vec<_>>();
    ranking.sort_by(|left, right| {
        right
            .count
            .cmp(&left.count)
            .then_with(|| right.rarity.cmp(&left.rarity))
            .then_with(|| left.item_name.cmp(&right.item_name))
            .then_with(|| left.reward_count.cmp(&right.reward_count))
            .then_with(|| left.item_id.cmp(&right.item_id))
    });
    ranking
}
