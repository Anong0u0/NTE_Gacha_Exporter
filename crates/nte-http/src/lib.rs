use std::time::Duration;

#[cfg(windows)]
mod windows;

pub fn agent() -> ureq::Agent {
    let builder = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(30))
        .timeout_write(Duration::from_secs(30));
    #[cfg(windows)]
    let builder = builder.tls_connector(std::sync::Arc::new(windows::Connector));
    builder.build()
}
