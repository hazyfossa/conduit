use std::str::FromStr;

use conduit_common::RemoteUrl;
use eyre::{Result, bail};

use crate::dsl::Setting;

#[derive(Clone, Debug)]
pub enum OutputMode {
    Bundled,
    Remote(RemoteUrl),
}

impl FromStr for OutputMode {
    type Err = eyre::Report;

    fn from_str(text: &str) -> Result<Self> {
        if text == "bundled" {
            return Ok(Self::Bundled);
        }
        if let Some(url) = text.strip_prefix("remote:") {
            return Ok(Self::Remote(RemoteUrl::new(url)?));
        }
        bail!("Output must be `bundled` or `remote:<https url>`");
    }
}

impl Setting for OutputMode {
    type Source = &'static str;

    fn from_source(source: Self::Source) -> Self {
        source.parse().unwrap()
    }

    fn shown(&self) -> String {
        match self {
            Self::Bundled => "bundled".to_string(),
            Self::Remote(url) => format!("remote ({})", url.as_str()),
        }
    }
}
