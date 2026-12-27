use eyre::{Context, Result, ensure};
use rkyv::{Archive, Serialize};
use url::Url;

/// The base url a remote project is served from. Always https, always
/// directory-shaped (trailing slash), so asset paths join below it.
#[derive(Debug, Clone, Archive, Serialize)]
pub struct RemoteUrl(String);

impl RemoteUrl {
    pub fn new(text: &str) -> Result<Self> {
        let mut url = Url::parse(text).context("Invalid remote url")?;

        ensure!(url.scheme() == "https", "Remote url must use https");
        ensure!(url.host_str().is_some(), "Remote url must name a host");
        ensure!(
            url.username().is_empty() && url.password().is_none(),
            "Remote url must not carry credentials"
        );
        ensure!(
            url.query().is_none() && url.fragment().is_none(),
            "Remote url must not carry a query or a fragment"
        );

        if !url.path().ends_with('/') {
            let dir = format!("{}/", url.path());
            url.set_path(&dir);
        }

        Ok(Self(url.into()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn manifest_url(&self) -> String {
        format!("{}manifest", self.0)
    }

    /// Resolves an asset path against the base, refusing anything that would
    /// escape the project root or downgrade the scheme.
    pub fn resolve(&self, path: &str) -> Result<Url> {
        let base = self.base();
        let url = base.join(path).context("Invalid asset path")?;

        ensure!(
            url.as_str().starts_with(base.as_str()),
            "Asset path {path} escapes the remote root"
        );

        Ok(url)
    }

    fn base(&self) -> Url {
        Url::parse(&self.0).expect("RemoteUrl is validated on construction")
    }
}

impl ArchivedRemoteUrl {
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    pub fn to_owned(&self) -> Result<RemoteUrl> {
        RemoteUrl::new(self.as_str())
    }
}
