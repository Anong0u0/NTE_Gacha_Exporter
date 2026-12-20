use crate::timeline::build_timeline;
use crate::{GuiError, InternalRecord, MapData, ProfileData, RecordDerived, UserData};

pub fn derive_records(
    records: &[InternalRecord],
    map: &MapData,
) -> Result<Vec<RecordDerived>, GuiError> {
    let user = UserData::default();
    let data = ProfileData {
        records,
        user: &user,
        today: "",
    };
    Ok(build_timeline(data, map)?
        .records
        .into_iter()
        .map(|record| std::sync::Arc::unwrap_or_clone(record).derived)
        .collect())
}

#[cfg(test)]
mod tests;
