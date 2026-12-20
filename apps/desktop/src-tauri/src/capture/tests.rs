#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    include!("tests/common.rs");
    include!("tests/paths.rs");
    include!("tests/sessions.rs");
    include!("tests/support.rs");
    include!("tests/auto_page.rs");
    include!("tests/progress.rs");
    include!("tests/finish.rs");
    include!("tests/backend.rs");
}
