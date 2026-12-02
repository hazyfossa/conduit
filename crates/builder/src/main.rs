#![windows_subsystem = "windows"]
use std::path::PathBuf;

use conduit_common::{Manifest, RESOURCE_ID, bundle_project};
use eyre::{Context, Result, eyre};
use native_windows_derive as nwd;
use native_windows_gui as nwg;
use nwd::NwgUi;
use nwg::NativeUi;
use winwin::resources::{ResourceUpdateTx, resource_kind};

// TODO: check runtime version (and separate 'encoding' version)

/// Package a web application into a single .exe
#[derive(Default, NwgUi)]
pub struct Builder {
    #[nwg_control(size: (540, 500), position: (300, 200), title: "Conduit Builder", flags: "WINDOW|VISIBLE|RESIZABLE")]
    #[nwg_events( OnWindowClose: [nwg::stop_thread_dispatch()] )]
    window: nwg::Window,

    #[nwg_layout(parent: window, margin: [10, 10, 10, 10], spacing: 5)]
    grid: nwg::GridLayout,

    #[nwg_control(text: "Runtime")]
    #[nwg_layout_item(layout: grid, col: 0, row: 0)]
    runtime_label: nwg::Label,

    #[nwg_control(text: "conduit-runtime.exe", focus: true)]
    #[nwg_layout_item(layout: grid, col: 1, row: 0, col_span: 2)]
    runtime_input: nwg::TextInput,

    #[nwg_control(text: "...")]
    #[nwg_layout_item(layout: grid, col: 3, row: 0)]
    #[nwg_events( OnButtonClick: [Builder::pick_runtime] )]
    runtime_browse: nwg::Button,

    #[nwg_control(text: "Assets")]
    #[nwg_layout_item(layout: grid, col: 0, row: 1)]
    assets_label: nwg::Label,

    #[nwg_control(text: "assets")]
    #[nwg_layout_item(layout: grid, col: 1, row: 1, col_span: 2)]
    assets_input: nwg::TextInput,

    #[nwg_control(text: "...")]
    #[nwg_layout_item(layout: grid, col: 3, row: 1)]
    #[nwg_events( OnButtonClick: [Builder::pick_assets] )]
    assets_browse: nwg::Button,

    #[nwg_control(text: "Target")]
    #[nwg_layout_item(layout: grid, col: 0, row: 2)]
    target_label: nwg::Label,

    #[nwg_control(text: "app.exe")]
    #[nwg_layout_item(layout: grid, col: 1, row: 2, col_span: 2)]
    target_input: nwg::TextInput,

    #[nwg_control(text: "...")]
    #[nwg_layout_item(layout: grid, col: 3, row: 2)]
    #[nwg_events( OnButtonClick: [Builder::pick_target] )]
    target_browse: nwg::Button,

    #[nwg_control(text: "Name")]
    #[nwg_layout_item(layout: grid, col: 0, row: 3)]
    name_label: nwg::Label,

    #[nwg_control(text: "My app")]
    #[nwg_layout_item(layout: grid, col: 1, row: 3, col_span: 3)]
    name_input: nwg::TextInput,

    #[nwg_control(text: "Version")]
    #[nwg_layout_item(layout: grid, col: 0, row: 4)]
    version_label: nwg::Label,

    #[nwg_control(text: "0.1.0")]
    #[nwg_layout_item(layout: grid, col: 1, row: 4, col_span: 3)]
    version_input: nwg::TextInput,

    #[nwg_control(text: "Index")]
    #[nwg_layout_item(layout: grid, col: 0, row: 5)]
    index_label: nwg::Label,

    #[nwg_control(text: "index.html")]
    #[nwg_layout_item(layout: grid, col: 1, row: 5, col_span: 3)]
    index_input: nwg::TextInput,

    #[nwg_control(text: "Width")]
    #[nwg_layout_item(layout: grid, col: 0, row: 6)]
    width_label: nwg::Label,

    #[nwg_control(text: "1280")]
    #[nwg_layout_item(layout: grid, col: 1, row: 6)]
    width_input: nwg::TextInput,

    #[nwg_control(text: "Height")]
    #[nwg_layout_item(layout: grid, col: 2, row: 6)]
    height_label: nwg::Label,

    #[nwg_control(text: "720")]
    #[nwg_layout_item(layout: grid, col: 3, row: 6)]
    height_input: nwg::TextInput,

    #[nwg_control(text: "Release")]
    #[nwg_layout_item(layout: grid, col: 0, row: 7, col_span: 1)]
    release_check: nwg::CheckBox,

    #[nwg_control(text: "Custom cursor")]
    #[nwg_layout_item(layout: grid, col: 1, row: 7, col_span: 1)]
    cursor_check: nwg::CheckBox,

    #[nwg_control(text: "Dark theme")]
    #[nwg_layout_item(layout: grid, col: 2, row: 7, col_span: 1)]
    dark_theme_check: nwg::CheckBox,

    #[nwg_control(text: "Fullscreen")]
    #[nwg_layout_item(layout: grid, col: 3, row: 7, col_span: 1)]
    fullscreen_check: nwg::CheckBox,

    #[nwg_control(text: "Build")]
    #[nwg_layout_item(layout: grid, col: 0, row: 8, col_span: 4)]
    #[nwg_events( OnButtonClick: [Builder::build_package] )]
    build_button: nwg::Button,

    #[nwg_control(text: "Ready")]
    #[nwg_layout_item(layout: grid, col: 0, row: 9, col_span: 4)]
    status: nwg::Label,

    #[nwg_resource(title: "Pick conduit-runtime.exe", action: nwg::FileDialogAction::Open, filters: "Executable (*.exe)|Any (*.*)")]
    runtime_dialog: nwg::FileDialog,

    #[nwg_resource(title: "Pick the asset directory", action: nwg::FileDialogAction::OpenDirectory)]
    assets_dialog: nwg::FileDialog,

    #[nwg_resource(title: "Pick the target .exe", action: nwg::FileDialogAction::Save, filters: "Executable (*.exe)|Any (*.*)")]
    target_dialog: nwg::FileDialog,
}

impl Builder {
    fn pick_runtime(&self) {
        self.choose(&self.runtime_dialog, &self.runtime_input);
    }

    fn pick_assets(&self) {
        self.choose(&self.assets_dialog, &self.assets_input);
    }

    fn pick_target(&self) {
        self.choose(&self.target_dialog, &self.target_input);
    }

    fn choose(&self, dialog: &nwg::FileDialog, input: &nwg::TextInput) {
        if !dialog.run(Some(&self.window)) {
            return;
        }

        if let Ok(path) = dialog.get_selected_item() {
            input.set_text(&path.to_string_lossy());
        }
    }

    fn build_package(&self) {
        match self.package() {
            Ok(target) => {
                self.status.set_text(&format!("Built {}", target.display()));
                nwg::modal_info_message(&self.window, "Built", &target.display().to_string());
            }
            Err(report) => {
                self.status.set_text("Build failed");
                nwg::modal_error_message(&self.window, "Build failed", &format!("{report:?}"));
            }
        }
    }

    fn package(&self) -> Result<PathBuf> {
        let runtime = self.path(&self.runtime_input)?;
        let assets = self.path(&self.assets_input)?;
        let target = self.path(&self.target_input)?;

        let manifest = Manifest {
            name: self.field(&self.name_input)?,
            version: self.field(&self.version_input)?,
            index: self.field(&self.index_input)?,
            release: self.check(&self.release_check),
            width: self.dimension(&self.width_input)?,
            height: self.dimension(&self.height_input)?,
            custom_cursor: self.check(&self.cursor_check),
            dark_theme: self.check(&self.dark_theme_check),
            fullscreen: self.check(&self.fullscreen_check),
        };

        let project_bundle =
            bundle_project(&assets, manifest).context("Failed to bundle the project")?;

        std::fs::copy(&runtime, &target).context("Failed to write target.exe")?;

        let mut update = ResourceUpdateTx::open(&target, true)
            .context("Failed to open target.exe for resource update")?;
        update
            .write::<resource_kind::Data>(RESOURCE_ID, &project_bundle)
            .context("Failed to write the bundled resources")?;
        update
            .commit()
            .context("Failed to commit the bundled resources")?;

        Ok(target)
    }

    fn field(&self, input: &nwg::TextInput) -> Result<String> {
        let text = input.text().trim().to_string();
        if text.is_empty() {
            return Err(eyre!("A value is missing"));
        }
        Ok(text)
    }

    fn check(&self, input: &nwg::CheckBox) -> bool {
        input.check_state() == nwg::CheckBoxState::Checked
    }

    fn path(&self, input: &nwg::TextInput) -> Result<PathBuf> {
        Ok(PathBuf::from(self.field(input)?))
    }

    fn dimension(&self, input: &nwg::TextInput) -> Result<u16> {
        self.field(input)?
            .parse()
            .map_err(|err: std::num::ParseIntError| eyre!(err))
    }
}

fn main() {
    nwg::init().expect("Failed to init Native Windows GUI");
    nwg::Font::set_global_family("Segoe UI").expect("Failed to set the default font");

    let _builder = Builder::build_ui(Default::default()).expect("Failed to build the UI");

    nwg::dispatch_thread_events();
}
