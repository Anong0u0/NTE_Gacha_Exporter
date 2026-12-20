use crate::live::{CaptureCounters, CaptureOptions, CaptureProgress, CaptureTarget};
use crate::protocol::{CaptureRows, ParsedRow};

pub(super) struct ProgressPayload<'a> {
    pub new_rows: &'a [ParsedRow],
    pub rows: CaptureRows<'a>,
    pub row_count: usize,
    pub warning_count: usize,
}

pub(super) fn emit_progress(
    options: &CaptureOptions,
    target: &CaptureTarget,
    counters: &CaptureCounters,
    payload: ProgressPayload<'_>,
) {
    let Some(callback) = options.on_progress.as_ref() else {
        return;
    };
    callback(CaptureProgress {
        target: target.clone(),
        counters: counters.clone(),
        new_rows: payload.new_rows,
        rows: payload.rows,
        row_count: payload.row_count,
        warning_count: payload.warning_count,
    });
}
