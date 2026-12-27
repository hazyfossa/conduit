use std::cell::Cell;
use std::path::PathBuf;

use eyre::Result;
use native_windows_derive::NwgPartial;
use native_windows_gui as nwg;

use crate::assets::AssetSource;
use crate::dsl::{Component, GridFlow, helpers, read};

#[derive(Default, NwgPartial)]
pub struct AssetSourcePicker {
    // A partial never sees the parent form; init stores the window handle so
    // the file dialogs can be owned by it.
    window: Cell<nwg::ControlHandle>,

    #[nwg_control]
    label: nwg::Label,

    // GROUP on the first radio only: BS_AUTORADIOBUTTON keeps the two radios
    // mutually exclusive, and no other control in the form is a radio.
    #[nwg_control(text: "Folder", flags: "VISIBLE|TAB_STOP|GROUP", check_state: nwg::RadioButtonState::Checked)]
    folder: nwg::RadioButton,

    #[nwg_control(text: "Zip archive", flags: "VISIBLE|TAB_STOP")]
    archive: nwg::RadioButton,

    #[nwg_control]
    input: nwg::TextInput,

    #[nwg_control(text: "...")]
    #[nwg_events(OnButtonClick: [AssetSourcePicker::pick])]
    browse: nwg::Button,

    #[nwg_resource(
        title: "Pick assets folder",
        action: nwg::FileDialogAction::OpenDirectory,
        filters: "Folder (*)",
    )]
    folder_dialog: nwg::FileDialog,

    #[nwg_resource(
        title: "Pick assets archive",
        action: nwg::FileDialogAction::Open,
        filters: "Zip archive (*.zip)|Any (*.*)",
    )]
    archive_dialog: nwg::FileDialog,
}

impl AssetSourcePicker {
    fn archive_selected(&self) -> bool {
        self.archive.check_state() == nwg::RadioButtonState::Checked
    }

    fn pick(&self) {
        let dialog = if self.archive_selected() {
            &self.archive_dialog
        } else {
            &self.folder_dialog
        };
        helpers::gui::pick(self.window.get(), dialog, &self.input);
    }
}

impl Component for AssetSourcePicker {
    type Value = AssetSource;

    fn init(&self, window: &nwg::Window, label: &str, default: &AssetSource) {
        self.window.set(window.handle);
        self.label.set_text(label);
        self.input.set_text(&default.path().display().to_string());

        let folder = matches!(default, AssetSource::Folder(_));
        self.folder.set_check_state(check_state(folder));
        self.archive.set_check_state(check_state(!folder));
    }

    fn layout(&self, flow: &mut GridFlow) {
        flow.group(4)
            .cell(1, &self.label)
            .cell(1, &self.folder)
            .cell(2, &self.archive)
            .end();
        flow.group(4)
            .cell(3, &self.input)
            .cell(1, &self.browse)
            .end();
    }

    fn read(&self, label: &str) -> Result<AssetSource> {
        let path = read::<PathBuf>(&self.input, label)?;
        Ok(if self.archive_selected() {
            AssetSource::Zip(path)
        } else {
            AssetSource::Folder(path)
        })
    }

    fn tips(&self, tooltip: &nwg::Tooltip, text: &str) {
        for handle in [
            self.label.handle,
            self.folder.handle,
            self.archive.handle,
            self.input.handle,
            self.browse.handle,
        ] {
            tooltip.register(handle, text);
        }
    }
}

fn check_state(checked: bool) -> nwg::RadioButtonState {
    if checked {
        nwg::RadioButtonState::Checked
    } else {
        nwg::RadioButtonState::Unchecked
    }
}
