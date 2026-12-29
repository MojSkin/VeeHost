use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, thiserror::Error)]
pub enum SmsError {
    #[error("http error: {0}")]
    Http(String),
    #[error("config error: {0}")]
    Config(String),
}

pub trait SmsDriver: Send + Sync {
    fn send(&self, to: &str, body: &str) -> Result<(), SmsError>;
}

/// Mock driver for tests and local development.
pub struct MockSmsDriver;

impl SmsDriver for MockSmsDriver {
    fn send(&self, _to: &str, _body: &str) -> Result<(), SmsError> {
        Ok(())
    }
}

/// IPPanel driver. Uses simple HTTP API.
pub struct IpPanelDriver {
    pub api_key: String,
    pub from: String,
}

impl SmsDriver for IpPanelDriver {
    fn send(&self, to: &str, body: &str) -> Result<(), SmsError> {
        let url = format!(
            "https://api.ippanel.com/api/select?apikey={}&from={}&to={}&text={}",
            urlencoding::encode(&self.api_key),
            urlencoding::encode(&self.from),
            urlencoding::encode(to),
            urlencoding::encode(body)
        );
        let resp = ureq::get(&url)
            .call()
            .map_err(|e| SmsError::Http(e.to_string()))?;
        if resp.status() != 200 {
            return Err(SmsError::Http(format!("status {}", resp.status())));
        }
        Ok(())
    }
}

pub fn generate_otp() -> String {
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("{:06}", (t % 1_000_000) as u32)
}
