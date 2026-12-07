#![windows_subsystem = "windows"]
use conduit_runtime::*;

use actions::WindowAction::SetTitle;

async fn get_title() -> String {
    todo!()
}

fn main() -> eyre::Result<()> {
    runtime().run_with_tokio(async move |runtime| {
        let title = get_title().await;

        runtime.act(SetTitle(title));

        Ok(())
    })
}
