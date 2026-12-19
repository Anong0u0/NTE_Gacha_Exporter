use std::cmp::Ordering;

use crate::InternalRecord;

pub fn compare_records_chronological(left: &InternalRecord, right: &InternalRecord) -> Ordering {
    compare_time_asc(left.time.as_deref(), right.time.as_deref())
        .then_with(|| left.source_order.cmp(&right.source_order))
        .then_with(|| left.record_id.cmp(&right.record_id))
}

pub fn compare_records_for_analysis(left: &InternalRecord, right: &InternalRecord) -> Ordering {
    compare_time_asc(left.time.as_deref(), right.time.as_deref())
        .then_with(|| left.source_order.cmp(&right.source_order))
        .then_with(|| left.record_id.cmp(&right.record_id))
}

pub fn compare_time_asc(left: Option<&str>, right: Option<&str>) -> Ordering {
    match (left, right) {
        (Some(left), Some(right)) => left.cmp(right),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

#[cfg(test)]
mod tests {
    use crate::InternalRecord;

    use super::{compare_records_chronological, compare_records_for_analysis};

    fn internal(record_id: &str, time: &str, source_order: u64) -> InternalRecord {
        InternalRecord {
            record_id: record_id.to_string(),
            source_order,
            record_type: "monopoly".to_string(),
            time: Some(time.to_string()),
            pool_id: "CardPool_Character".to_string(),
            lottery_id: Some("Lottery_Nanali".to_string()),
            item_id: "1004".to_string(),
            count: Some(1),
            roll_points: Some(1),
            roll_label_id: None,
            secondary_item_id: None,
            secondary_count: None,
        }
    }

    #[test]
    fn same_timestamp_source_order_is_chronological_low_to_high() {
        let mut records = [
            internal("newer", "2026-01-01 00:00:00", 2),
            internal("older", "2026-01-01 00:00:00", 1),
        ];
        records.sort_by(compare_records_chronological);
        assert_eq!(
            records
                .iter()
                .map(|record| record.record_id.as_str())
                .collect::<Vec<_>>(),
            vec!["older", "newer"]
        );

        records.sort_by(compare_records_for_analysis);
        assert_eq!(
            records
                .iter()
                .map(|record| record.record_id.as_str())
                .collect::<Vec<_>>(),
            vec!["older", "newer"]
        );
    }
}
