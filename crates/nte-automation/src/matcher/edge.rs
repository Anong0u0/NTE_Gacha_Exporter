use super::ncc::Plane;

pub(super) fn gradient_row(up: &[f32], row: &[f32], down: &[f32], output: &mut [f32]) {
    for x in 1..row.len().saturating_sub(1) {
        output[x] = (row[x + 1] - row[x - 1]).abs() + (down[x] - up[x]).abs();
    }
}

pub fn gradient_magnitude(source: &Plane) -> Plane {
    let mut data = vec![0.0; source.data.len()];
    let width = source.width;
    for y in 1..source.height.saturating_sub(1) {
        let start = y * width;
        gradient_row(
            &source.data[start - width..start],
            &source.data[start..start + width],
            &source.data[start + width..start + 2 * width],
            &mut data[start..start + width],
        );
    }
    Plane {
        width,
        height: source.height,
        data,
    }
}
