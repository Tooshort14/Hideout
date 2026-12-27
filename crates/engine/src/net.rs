//! The few times Hideout goes online: the shared price list, build links and the Friends page.

use serde_json::Value;
use std::time::Duration;

const MOST: u64 = 12 << 20;

/// Why something online didn't work.
#[derive(Debug)]
pub struct Trouble {
    /// In words, for the one who tried it.
    pub say: String,
    /// The board couldn't be reached at all, so what you see may be old.
    pub offline: bool,
    /// The board knows nobody with this key anymore.
    pub gone: bool,
}

impl Trouble {
    pub fn new(say: impl Into<String>) -> Trouble {
        Trouble { say: say.into(), offline: false, gone: false }
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        // Answers that say no have their reason inside.
        .http_status_as_error(false)
        .tls_config(ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
        .user_agent(concat!("Hideout/", env!("CARGO_PKG_VERSION")))
        .build()
        .new_agent()
}

fn plain(e: ureq::Error) -> String {
    match e {
        ureq::Error::Timeout(_) => "It took too long to answer.".into(),
        _ => "Couldn't get online.".into(),
    }
}

fn status(code: u16) -> String {
    match code {
        404 => "It isn't there anymore.".into(),
        429 => "Asked too often. It works again in a minute.".into(),
        c => format!("The site answered with an error ({c})."),
    }
}

pub fn get(url: &str) -> Result<String, String> {
    find(url)?.ok_or_else(|| status(404))
}

/// The same for something that may well not be there: then it's None.
pub fn find(url: &str) -> Result<Option<String>, String> {
    let mut r = agent().get(url).call().map_err(plain)?;
    match r.status().as_u16() {
        404 => Ok(None),
        c if !r.status().is_success() => Err(status(c)),
        _ => r.body_mut().with_config().limit(MOST).read_to_string().map(Some).map_err(plain),
    }
}

/// Asks the friends board.
pub fn ask(method: &str, url: &str, key: Option<&str>, body: Option<&Value>) -> Result<Value, Trouble> {
    let offline = |e| Trouble { say: plain(e), offline: true, gone: false };
    let mut b = ureq::http::Request::builder().method(method).uri(url).header("content-type", "application/json");
    if let Some(key) = key {
        b = b.header("authorization", format!("Bearer {key}"));
    }
    let request = b.body(body.map(Value::to_string).unwrap_or_default()).map_err(|_| Trouble::new("The friends board's address doesn't work."))?;
    let mut r = agent().run(request).map_err(offline)?;
    let code = r.status().as_u16();
    let text = r.body_mut().with_config().limit(MOST).read_to_string().map_err(offline)?;
    let answer = serde_json::from_str::<Value>(&text).ok();
    if r.status().is_success() {
        return answer.ok_or_else(|| Trouble::new("The friends board gave an answer that makes no sense."));
    }
    let answer = answer.unwrap_or_default();
    match answer["error"].as_str() {
        Some(say) => Err(Trouble { say: say.into(), offline: code >= 500, gone: answer["gone"] == true }),
        None => Err(Trouble { say: status(code), offline: true, gone: false }),
    }
}
