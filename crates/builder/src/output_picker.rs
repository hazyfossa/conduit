use conduit_common::RemoteUrl;
use eyre::Result;
use native_windows_derive::NwgPartial;
use native_windows_gui as nwg;

use crate::dsl::{Component, GridFlow, read};
use crate::output::OutputMode;

#[derive(Default, NwgPartial)]
pub struct OutputModePicker {
    #[nwg_control]
    label: nwg::Label,

    // GROUP on the first radio only, same as the asset picker.
    #[nwg_control(text: "Bundled", flags: "VISIBLE|TAB_STOP|GROUP", check_state: nwg::RadioButtonState::Checked)]
    #[nwg_events(OnButtonClick: [OutputModePicker::mode_changed])]
    bundled: nwg::RadioButton,

    #[nwg_control(text: "Remote URL", flags: "VISIBLE|TAB_STOP")]
    #[nwg_events(OnButtonClick: [OutputModePicker::mode_changed])]
    remote: nwg::RadioButton,

    #[nwg_control]
    input: nwg::TextInput,
}

impl OutputModePicker {
    fn remote_selected(&self) -> bool {
        self.remote.check_state() == nwg::RadioButtonState::Checked
    }

    fn mode_changed(&self) {
        self.input.set_enabled(self.remote_selected());
    }
}

impl Component for OutputModePicker {
    type Value = OutputMode;

    fn init(&self, _window: &nwg::Window, label: &str, default: &OutputMode) {
        self.label.set_text(label);

        let remote = match default {
            OutputMode::Bundled => false,
            OutputMode::Remote(url) => {
                self.input.set_text(url.as_str());
                true
            }
        };
        self.bundled.set_check_state(check_state(!remote));
        self.remote.set_check_state(check_state(remote));
        self.input.set_enabled(remote);
    }

    fn layout(&self, flow: &mut GridFlow) {
        flow.group(4)
            .cell(1, &self.label)
            .cell(1, &self.bundled)
            .cell(2, &self.remote)
            .end();
        flow.group(4).cell(4, &self.input).end();
    }

    fn read(&self, label: &str) -> Result<OutputMode> {
        if self.remote_selected() {
            let url = read::<String>(&self.input, label)?;
            Ok(OutputMode::Remote(RemoteUrl::new(&url)?))
        } else {
            Ok(OutputMode::Bundled)
        }
    }

    fn tips(&self, tooltip: &nwg::Tooltip, text: &str) {
        for handle in [
            self.label.handle,
            self.bundled.handle,
            self.remote.handle,
            self.input.handle,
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
