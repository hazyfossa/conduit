#![windows_subsystem = "windows"]

mod dsl;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use argh::FromArgs;
use conduit_common::Manifest;
use conduit_common::{RESOURCE_ID, bundle_project};
use eyre::{Context, Result, bail, ensure};
use native_windows_gui as nwg;
use nwg::NativeUi;
use winwin::resources::{ResourceUpdateTx, resource_kind};

// TODO: check runtime version (and separate 'encoding' version)

crate::options! {
    window: { title: "Conduit Builder", size: (540, 500), columns: 4 },
    about: "Package a web application into a single .exe",
    action: build,

    /// runtime executable
    file "Runtime" runtime: PathBuf = "conduit-runtime.exe" "Executable (*.exe)|Any (*.*)";

    /// directory holding the static assets to bundle.
    dir "Assets" assets: PathBuf = "assets";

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

    /// One line description of the run, used to echo what the command line asked
    /// for before the work starts.
    pub fn summary(&self) -> String {
        let mut flags = Vec::new();
        if self.release {
            flags.push("release");
        }
        if self.custom_cursor {
            flags.push("custom cursor");
        }
        if self.dark_theme {
            flags.push("dark theme");
        }
        if self.fullscreen {
            flags.push("fullscreen");
        }

        format!(
            "{} {} ({}x{}, {})",
            self.name,
            self.version,
            self.width,
            self.height,
            if flags.is_empty() {
                "debug".to_string()
            } else {
                flags.join(", ")
            },
        )
    }

    fn validate(&self) -> Result<()> {
        ensure!(
            self.runtime.is_file(),
            "{} is not a file",
            self.runtime.display()
        );
        ensure!(
            self.assets.is_dir(),
            "{} is not a directory",
            self.assets.display()
        );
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

        Ok(())
    }
}

/// Clones the runtime into the target and embeds the bundled assets in it.
pub fn build(options: &Options) -> Result<PathBuf> {
    options.validate()?;

    let project_bundle = bundle_project(&options.assets, options.manifest())
        .context("Failed to bundle the project")?;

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

    Ok(options.target.clone())
}

/// The binary is a windows subsystem application, so the loader never gives it the
/// console of the shell that started it. Until this returns, nothing printed here
/// would be visible.
fn attach_console() {
    use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

    // Safety: attaching rewires this process' own standard handles, and failing to
    // attach (started from Explorer, say) only means the output has nowhere to go.
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

pub fn cli() -> ExitCode {
    attach_console();

    let mut argv = std::env::args_os();
    let program = argv
        .next()
        .map(|arg| arg.to_string_lossy().into_owned())
        .unwrap_or_default();

    let program = Path::new(&program)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("conduit-builder");

    // Paths with invalid encoding still bundle: the asset format is UTF-8 only.
    let args: Vec<String> = argv.map(|arg| arg.to_string_lossy().into_owned()).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();

    let cli = match Cli::from_args(&[program], &args) {
        Ok(cli) => cli,
        Err(exit) => {
            return match exit.status {
                Ok(()) => {
                    println!("{}", exit.output);
                    ExitCode::SUCCESS
                }
                Err(()) => {
                    eprintln!(
                        "{}\nRun {program} --help for more information.",
                        exit.output
                    );
                    ExitCode::FAILURE
                }
            };
        }
    };

    let options = cli.options();
    println!("{} -> {}", options.summary(), options.target.display());
    println!("  runtime: {}", options.runtime.display());
    println!("  assets: {}", options.assets.display());

    match build(&options) {
        Ok(target) => {
            println!("Built {}", target.display());
            ExitCode::SUCCESS
        }
        Err(report) => {
            eprintln!("{report:?}");
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    if std::env::args_os().nth(1).is_none() {
        Gui::run();
        return ExitCode::SUCCESS;
    } else {
        cli()
    }
}
