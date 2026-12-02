use eyre::{Context, Result};
use serde::Deserialize;
use wry::{dpi::PhysicalSize, http::Request};

use crate::{
    runtime::{App, RUNTIME_HANDLE, Runtime},
    utils::{warn::WarnExt, window::maybe_fullscreen},
};

pub(crate) type ActionEvent = Box<dyn Action>;

pub(crate) fn create_ipc_host() -> impl Fn(Request<String>) {
    let runtime = RUNTIME_HANDLE.get().unwrap();

    move |message: Request<String>| {
        let action: Option<Box<dyn Action>> = serde_json::from_str(message.body())
            .context("Invalid action message")
            .warn();

        if let Some(action) = action {
            let _ = runtime.act_boxed(action);
        }
    }
}

#[typetag::deserialize(tag = "action")]
pub trait Action: Send + Sync + 'static {
    fn handle(&self) -> Result<()> {
        panic!(
            "implement one of three handling modes: `handle`, `handle_with_app`, `handle_with_runtime`"
        )
    }

    fn handle_with_app(&self, app: &mut App) -> Result<()> {
        let _ = app;
        self.handle()
    }

    fn handle_with_runtime(&self, runtime: &Runtime, app: &mut App) -> Result<()> {
        let _ = runtime;
        self.handle_with_app(app)
    }
}

#[derive(Deserialize)]
pub enum WindowAction {
    Resize { width: u16, height: u16 },
    SetFullscreen(bool),
    SetMinimized(bool),
    SetTitle(String),
}

#[typetag::deserialize]
impl Action for WindowAction {
    fn handle_with_app(&self, app: &mut App) -> Result<()> {
        let window = app.current_window()?;

        match self {
            WindowAction::Resize { width, height } => {
                // best-effort
                let _ = window.request_inner_size(PhysicalSize::new(*width, *height));
            }
            WindowAction::SetFullscreen(value) => {
                window.set_fullscreen(maybe_fullscreen(*value));
            }
            WindowAction::SetMinimized(value) => window.set_minimized(*value),
            WindowAction::SetTitle(title) => window.set_title(title),
        }

        Ok(())
    }
}
