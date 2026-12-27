#![windows_subsystem = "windows"]

mod asset_picker;
mod assets;
mod dsl;
mod output;
mod output_picker;

use std::path::Path;
use std::path::PathBuf;
use std::process::ExitCode;

use asset_picker::AssetSourcePicker;
use assets::AssetSource;
use conduit_common::Manifest;
use conduit_common::{RESOURCE_ID, bundle_manifest, bundle_project, bundle_remote};
use eyre::{Context, OptionExt, Result, bail, ensure};
use native_windows_gui as nwg;
use nwg::NativeUi;
use output::OutputMode;
use output_picker::OutputModePicker;
use winwin::resources::resource_kind::VersionInfo;
use winwin::resources::{RemoteExe, ResourceUpdateTx, resource_kind};

crate::options! {
    window: { title: "Conduit Builder", size: (540, 500), columns: 4 },
    about: "Package a web application into a single .exe",
    action: build,

    /// runtime executable
    file "Runtime" runtime: PathBuf = "conduit-runtime.exe" "Executable (*.exe)|Any (*.*)";

    /// folder or .zip archive holding the static assets to bundle.
    /// on the command line, `zip:path` picks an archive; a bare path is a folder.
    /// ignored in remote output mode: upload the assets to the server instead.
    custom "Assets" assets: AssetSource = "assets" AssetSourcePicker;

    /// how the app ships: `bundled` embeds the assets into the executable,
    /// `remote:<https url>` serves them from the url and writes a `manifest`
    /// file next to the target to upload alongside the assets.
    custom "Output" output: OutputMode = "bundled" OutputModePicker;

    /// executable to write the packaged app into.
    save "Target" target: PathBuf = "app.exe" "Executable (*.exe)|Any (*.*)";

    /// application name, as it shows up in the packaged manifest.
    text "Name" name: String = "My app";

    /// application version, as it shows up in the packaged manifest.
    text "Version" version: String = "0.1.0";

    /// asset served for the root url.
    text "Index" index: String = "index.html";

    /// width of the application window, in pixels.
    number "Width" width: u16 = 1280;

    /// height of the application window, in pixels.
    number "Height" height: u16 = 720;

    /// ship without the debug tooling.
    check "Release" release: bool = false;

    /// keep the page cursor instead of the system one.
    check "Custom cursor" custom_cursor: bool = false;

    /// draw the window with the dark theme.
    check "Dark theme" dark_theme: bool = false;

    /// start the application full screen.
    check "Fullscreen" fullscreen: bool = false;
}

impl Options {
    /// The part of the settings that travels inside the packaged executable.
    pub fn manifest(&self) -> Manifest {
        Manifest {
            name: self.name.clone(),
            version: self.version.clone(),
            release: self.release,
            index: self.index.clone(),
            width: self.width,
            height: self.height,
            custom_cursor: self.custom_cursor,
            fullscreen: self.fullscreen,
            dark_theme: self.dark_theme,
        }
    }

    fn validate(&self) -> Result<()> {
        ensure!(
            self.runtime.is_file(),
            "{} is not a file",
            self.runtime.display()
        );
        if matches!(self.output, OutputMode::Bundled) {
            match &self.assets {
                AssetSource::Folder(path) => {
                    ensure!(path.is_dir(), "{} is not a folder", path.display());
                }
                AssetSource::Zip(path) => {
                    ensure!(path.is_file(), "{} is not a file", path.display());
                }
            }
        }
        ensure!(
            !self.target.exists() || self.target.is_file(),
            "{} is not a file",
            self.target.display()
        );

        if self.target == self.runtime {
            bail!("The target would overwrite the runtime itself");
        }

        for (label, value) in [
            ("Name", &self.name),
            ("Version", &self.version),
            ("Index", &self.index),
        ] {
            ensure!(!value.trim().is_empty(), "{label} is missing");
        }

        ensure!(
            self.width != 0 && self.height != 0,
            "The window size must not be zero"
        );

        let runtime = RemoteExe::open(&self.runtime)?;
        let version_info = runtime.resources().open::<VersionInfo>()?;

        if let Some(version_info) = version_info {
            let runtime_version = version_info
                .product_version()
                .ok_or_eyre("Runtime is malformed: no product version")?;

            ensure!(
                runtime_version.0 == 0 && runtime_version.1 == 1,
                "Runtime version mismatch. Update either the builder, or the runtime"
            );
        }

        Ok(())
    }
}

/// Clones the runtime into the target and embeds the project in it: either the
/// bundled assets, or the remote url plus a `manifest` file written next to it.
pub fn build(options: &Options) -> Result<PathBuf> {
    options.validate()?;

    let project_bundle = match &options.output {
        OutputMode::Bundled => {
            let encoded_assets =
                assets::encode_assets(&options.assets).context("Failed to read the assets")?;
            bundle_project(encoded_assets, options.manifest())
                .context("Failed to bundle the project")?
        }
        OutputMode::Remote(url) => {
            bundle_remote(url.clone()).context("Failed to bundle the remote url")?
        }
    };

    std::fs::copy(&options.runtime, &options.target)
        .context("Failed to write the target executable")?;

    let mut update = ResourceUpdateTx::open(&options.target, true)
        .context("Failed to open the target executable for a resource update")?;
    update
        .write::<resource_kind::Data>(RESOURCE_ID, &project_bundle)
        .context("Failed to write the bundled resources")?;
    update
        .commit()
        .context("Failed to commit the bundled resources")?;

    if matches!(options.output, OutputMode::Remote(_)) {
        let manifest =
            bundle_manifest(options.manifest()).context("Failed to bundle the manifest")?;
        let manifest_path = options
            .target
            .parent()
            .unwrap_or(Path::new("."))
            .join("manifest");
        std::fs::write(&manifest_path, &manifest).context("Failed to write the manifest file")?;
    }

    Ok(options.target.clone())
}

fn main() -> ExitCode {
    Options::run_app()
}
