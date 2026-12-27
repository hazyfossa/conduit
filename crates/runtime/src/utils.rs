#[allow(unused)]
pub mod warn {
    use std::fmt::Debug;

    pub trait WarnExt<T> {
        fn warn(self) -> Option<T>;
    }

    impl<T, E: Debug> WarnExt<T> for std::result::Result<T, E> {
        fn warn(self) -> Option<T> {
            match self {
                Ok(value) => Some(value),
                Err(e) => {
                    tracing::warn!("{e:?}");
                    None
                }
            }
        }
    }
}

pub mod http {
    use std::borrow::Cow;

    use wry::http::{Request, Response, StatusCode};

    pub type RequestData = Request<Vec<u8>>;
    pub type ResponseData = Response<Cow<'static, [u8]>>;

    pub fn http_err(status: StatusCode) -> ResponseData {
        let empty = Cow::Owned(Vec::new());
        Response::builder().status(status).body(empty).unwrap()
    }
}

pub mod window {
    use eyre::Result;
    use winit::window::{Fullscreen, Window};

    pub fn maybe_fullscreen(value: bool) -> Option<Fullscreen> {
        value.then_some(Fullscreen::Borderless(None))
    }

    pub fn lock_aspect_ratio(window: &Window) -> Result<()> {
        let size = window.inner_size();
        let aspect_ratio = size.width as f64 / size.height as f64;

        winwin::aspect_ratio::lock_aspect_ratio(window, aspect_ratio)?;
        Ok(())
    }
}

pub mod tracing {
    use tracing_subscriber::{Layer, layer::SubscriberExt, util::SubscriberInitExt};
    use winwin::{
        messagebox::{Icon, Message, Okay},
        tracing_layer::WinDebug,
    };

    pub fn init_tracing() {
        let layer = tracing_subscriber::fmt::layer()
            .with_ansi(false)
            .without_time()
            .with_writer(WinDebug)
            .with_filter(WinDebug);

        tracing_subscriber::registry().with(layer).init();

        std::panic::set_hook(Box::new(|info| {
            let text = info
                .payload_as_str()
                .unwrap_or("[Not even a message could be recovered]");

            let _ = Message::builder()
                .icon(Icon::Error)
                .title("Critical error")
                .text(text)
                .display::<Okay>();
        }));
    }
}

pub mod resources {
    use conduit_common::{ArchivedProjectSource, ProjectDefinition, RESOURCE_ID};
    use eyre::{Context, OptionExt, Result};
    use winwin::resources::{current_resources, resource_kind};

    pub fn load_project_definition() -> Result<ProjectDefinition> {
        let project_resource = current_resources()
            .open_id::<resource_kind::Data>(RESOURCE_ID)?
            .ok_or_eyre("Primary resource not found")?;

        let source = ArchivedProjectSource::load_from_bytes(project_resource)
            .context("Primary resource is corrupted")?;

        ProjectDefinition::from_source(source)
    }
}
