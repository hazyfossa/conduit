use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use conduit_common::{Project, ProjectData, RemoteUrl};
use eyre::{Context, OptionExt, Result, bail};
use rkyv::util::AlignedVec;
use serde::{Deserialize, Serialize};
use ureq::{Agent, http::StatusCode};

pub fn agent() -> Agent {
    Agent::config_builder()
        .https_only(true)
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .into()
}

pub fn load_manifest(agent: &Agent, url: &RemoteUrl) -> Result<Project> {
    let bytes = fetch_manifest(agent, url)?;

    // rkyv access demands an aligned buffer, which a plain download is not.
    let mut aligned = AlignedVec::<16>::new();
    aligned.extend_from_slice(&bytes);

    ProjectData::load_from_bytes(aligned.leak()).context("Remote manifest is corrupted")
}

fn fetch_manifest(agent: &Agent, url: &RemoteUrl) -> Result<Vec<u8>> {
    let cache = Cache::open(url)?;
    let cached = cache.read();

    if let Some((bytes, meta)) = &cached
        && meta.is_fresh()
    {
        return Ok(bytes.clone());
    }

    let mut request = agent.get(url.manifest_url());
    if let Some((_, meta)) = &cached {
        if let Some(etag) = &meta.etag {
            request = request.header("If-None-Match", etag);
        }
        if let Some(last_modified) = &meta.last_modified {
            request = request.header("If-Modified-Since", last_modified);
        }
    }

    let mut response = match request.call() {
        Ok(response) => response,
        Err(err) => return stale_or_fail(cached, &format!("{err}")),
    };

    let status = response.status();
    if status == StatusCode::NOT_MODIFIED {
        let (bytes, mut meta) =
            cached.ok_or_eyre("Server answered 304 but no manifest is cached")?;
        meta.refresh(response.headers());
        cache.write_meta(&meta);
        return Ok(bytes);
    }

    if !status.is_success() {
        return stale_or_fail(cached, &format!("HTTP {status}"));
    }

    let meta = CacheMeta::from_headers(response.headers());
    let bytes = response
        .body_mut()
        .read_to_vec()
        .context("Failed to download the manifest")?;

    if meta.storable {
        cache.write(&bytes, &meta);
    } else {
        cache.clear();
    }

    Ok(bytes)
}

fn stale_or_fail(cached: Option<(Vec<u8>, CacheMeta)>, reason: &str) -> Result<Vec<u8>> {
    match cached {
        Some((bytes, _)) => {
            tracing::warn!("Manifest request failed ({reason}), serving the cached copy");
            Ok(bytes)
        }
        None => bail!("Manifest request failed: {reason}"),
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

struct Cache {
    dir: PathBuf,
}

#[derive(Default, Serialize, Deserialize)]
struct CacheMeta {
    etag: Option<String>,
    last_modified: Option<String>,
    fetched_at: u64,
    max_age: Option<u64>,
    #[serde(skip)]
    storable: bool,
}

impl CacheMeta {
    fn from_headers(headers: &ureq::http::HeaderMap) -> Self {
        let header = |name: &str| {
            headers
                .get(name)
                .and_then(|v| v.to_str().ok())
                .map(str::to_string)
        };

        let mut meta = Self {
            etag: header("etag"),
            last_modified: header("last-modified"),
            fetched_at: now(),
            max_age: None,
            storable: true,
        };

        if let Some(directives) = header("cache-control") {
            for directive in directives.split(',').map(str::trim) {
                if directive.eq_ignore_ascii_case("no-store") {
                    meta.storable = false;
                } else if directive.eq_ignore_ascii_case("no-cache") {
                    meta.max_age = Some(0);
                } else if let Some(age) = directive.strip_prefix("max-age=") {
                    meta.max_age = age.trim_matches('"').parse().ok();
                }
            }
        }

        meta
    }

    fn refresh(&mut self, headers: &ureq::http::HeaderMap) {
        let fresh = Self::from_headers(headers);
        self.fetched_at = fresh.fetched_at;
        self.max_age = fresh.max_age;
        if fresh.etag.is_some() {
            self.etag = fresh.etag;
        }
    }

    fn is_fresh(&self) -> bool {
        self.max_age
            .is_some_and(|age| now() < self.fetched_at.saturating_add(age))
    }
}

impl Cache {
    fn open(url: &RemoteUrl) -> Result<Self> {
        let mut hasher = DefaultHasher::new();
        url.as_str().hash(&mut hasher);
        let key = hasher.finish();

        let appdata = std::env::var_os("APPDATA").ok_or_eyre("APPDATA is not found")?;
        let dir = PathBuf::from(appdata)
            .join("conduit")
            .join("cache")
            .join(format!("{key:016x}"));

        Ok(Self { dir })
    }

    fn read(&self) -> Option<(Vec<u8>, CacheMeta)> {
        let bytes = fs::read(self.dir.join("manifest")).ok()?;
        // A missing or corrupted meta only costs a revalidation, not the copy.
        let meta = fs::read(self.dir.join("meta.json"))
            .ok()
            .and_then(|raw| serde_json::from_slice(&raw).ok())
            .unwrap_or_default();
        Some((bytes, meta))
    }

    fn write(&self, bytes: &[u8], meta: &CacheMeta) {
        let write = || -> std::io::Result<()> {
            fs::create_dir_all(&self.dir)?;
            fs::write(self.dir.join("manifest"), bytes)?;
            fs::write(self.dir.join("meta.json"), serde_json::to_vec(meta)?)
        };
        if let Err(err) = write() {
            tracing::warn!("Failed to cache the manifest: {err}");
        }
    }

    fn write_meta(&self, meta: &CacheMeta) {
        if let Ok(raw) = serde_json::to_vec(meta)
            && let Err(err) = fs::write(self.dir.join("meta.json"), raw)
        {
            tracing::warn!("Failed to update the manifest cache meta: {err}");
        }
    }

    fn clear(&self) {
        for name in ["manifest", "meta.json"] {
            let _ = fs::remove_file(self.dir.join(name));
        }
    }
}
