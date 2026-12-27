use std::ops::Deref;

use eyre::{Context, Result};
use rkyv::{Archive, Serialize};
use rkyv::{rancor, util::AlignedVec};

use crate::blob::Directory;

pub mod blob;
mod remote;

pub use remote::RemoteUrl;

pub const RESOURCE_ID: &str = "CONDUIT";

#[derive(Debug, Archive, Serialize)]
pub struct Manifest {
    pub name: String,
    pub version: String, // TODO: read from windows' native resource
    pub release: bool,
    pub index: String,
    pub width: u16,
    pub height: u16,
    pub custom_cursor: bool,
    pub fullscreen: bool,
    pub dark_theme: bool,
}

#[derive(Debug, Archive, Serialize)]
#[rkyv(archived = ProjectData)]
pub struct ProjectBuilder {
    pub assets: Directory,
    manifest: Manifest,
}

impl Deref for ProjectData {
    type Target = ArchivedManifest;
    fn deref(&self) -> &Self::Target {
        &self.manifest
    }
}

impl ProjectData {
    pub fn load_from_bytes(bytes: &[u8]) -> Result<&Self> {
        rkyv::access::<Self, rkyv::rancor::Error>(bytes).context("Data decoding error")
    }

    pub fn is_debug(&self) -> bool {
        !self.release
    }
}

pub type Project = &'static ProjectData;

/// What the runtime is pointed at: a project baked into the executable, or a
/// url the project is served from.
pub enum ProjectDefinition {
    Bundled(Project),
    Remote(RemoteUrl),
}

impl ProjectDefinition {
    pub fn from_source(source: &'static ArchivedProjectSource) -> Result<Self> {
        Ok(match source {
            ArchivedProjectSource::Bundled(project) => Self::Bundled(project),
            ArchivedProjectSource::Remote(url) => Self::Remote(url.to_owned()?),
        })
    }
}

/// The payload embedded as the executable's primary resource.
#[derive(Debug, Archive, Serialize)]
pub enum ProjectSource {
    Bundled(ProjectBuilder),
    Remote(RemoteUrl),
}

impl ArchivedProjectSource {
    pub fn load_from_bytes(bytes: &[u8]) -> Result<&Self> {
        rkyv::access::<Self, rkyv::rancor::Error>(bytes).context("Data decoding error")
    }
}

pub fn bundle_project(assets: Directory, manifest: Manifest) -> Result<AlignedVec> {
    let source = ProjectSource::Bundled(ProjectBuilder { manifest, assets });

    rkyv::to_bytes::<rancor::Error>(&source).context("Failed to serialize")
}

pub fn bundle_remote(url: RemoteUrl) -> Result<AlignedVec> {
    rkyv::to_bytes::<rancor::Error>(&ProjectSource::Remote(url)).context("Failed to serialize")
}

/// The payload a remote runtime downloads: a project blob whose asset
/// directory is empty, because the assets are served over http instead.
pub fn bundle_manifest(manifest: Manifest) -> Result<AlignedVec> {
    let builder = ProjectBuilder {
        manifest,
        assets: Directory::new(Vec::new()),
    };

    rkyv::to_bytes::<rancor::Error>(&builder).context("Failed to serialize")
}

#[derive(Debug, Archive, Serialize)]
pub struct RuntimeMeta {
    version: u32,
    encrypted: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blob::File;

    fn manifest() -> Manifest {
        Manifest {
            name: "Test".into(),
            version: "0.1.0".into(),
            release: false,
            index: "index.html".into(),
            width: 1280,
            height: 720,
            custom_cursor: false,
            fullscreen: false,
            dark_theme: false,
        }
    }

    #[test]
    fn remote_url_requires_https() {
        assert!(RemoteUrl::new("http://example.com/app").is_err());
        assert!(RemoteUrl::new("https://example.com/app").is_ok());
        assert!(RemoteUrl::new("https://user:pass@example.com/app").is_err());
        assert!(RemoteUrl::new("https://example.com/app?q=1").is_err());
    }

    #[test]
    fn remote_url_is_directory_shaped() {
        let url = RemoteUrl::new("https://example.com/app").unwrap();
        assert_eq!(url.as_str(), "https://example.com/app/");
        assert_eq!(url.manifest_url(), "https://example.com/app/manifest");
    }

    #[test]
    fn resolve_stays_below_the_root() {
        let url = RemoteUrl::new("https://example.com/app/").unwrap();
        assert_eq!(
            url.resolve("js/main.js").unwrap().as_str(),
            "https://example.com/app/js/main.js"
        );
        assert!(url.resolve("../secret").is_err());
        assert!(url.resolve("/absolute").is_err());
    }

    #[test]
    fn remote_source_roundtrip() {
        let url = RemoteUrl::new("https://example.com/app").unwrap();
        let bytes = bundle_remote(url).unwrap();
        let source = ArchivedProjectSource::load_from_bytes(&bytes).unwrap();
        let ArchivedProjectSource::Remote(url) = source else {
            panic!("expected a remote source");
        };
        assert_eq!(url.as_str(), "https://example.com/app/");
    }

    #[test]
    fn manifest_payload_roundtrip() {
        let bytes = bundle_manifest(manifest()).unwrap();
        let project = ProjectData::load_from_bytes(&bytes).unwrap();
        assert_eq!(project.name.as_str(), "Test");
        assert!(project.assets.iter_all().next().is_none());
    }

    #[test]
    fn bundled_source_roundtrip() {
        let assets = Directory::new(vec![File::new(
            "index.html".into(),
            Some("text/html".into()),
            b"<html></html>".to_vec(),
        )]);
        let bytes = bundle_project(assets, manifest()).unwrap();
        let source = ArchivedProjectSource::load_from_bytes(&bytes).unwrap();
        let ArchivedProjectSource::Bundled(project) = source else {
            panic!("expected a bundled source");
        };
        assert!(project.assets.get("index.html").is_some());
        assert_eq!(project.index.as_str(), "index.html");
    }
}
