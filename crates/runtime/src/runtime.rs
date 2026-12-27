use std::{env, path::PathBuf, sync::OnceLock};

use conduit_common::{Project, ProjectDefinition};
use eyre::{Context, OptionExt, Result};

use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy},
    window::{Theme, Window, WindowId},
};

use winwin::webview_env::WebviewEnv;
use wry::{
    NewWindowFeatures, NewWindowResponse, Rect, WebView, WebViewBuilder, WebViewBuilderExtWindows,
    dpi::{LogicalPosition, LogicalSize},
};

use crate::{
    Action,
    actions::{ActionEvent, create_ipc_host},
    assets::{Assets, create_asset_handler},
    remote,
    utils::{
        warn::WarnExt,
        window::{lock_aspect_ratio, maybe_fullscreen},
    },
};

pub type Runtime = winit::event_loop::ActiveEventLoop;

pub struct RuntimeHandle {
    event_proxy: EventLoopProxy<ActionEvent>,
}

impl RuntimeHandle {
    fn open(event_loop: &EventLoop<ActionEvent>) -> Self {
        let event_proxy = event_loop.create_proxy();
        Self { event_proxy }
    }

    pub fn act(&self, action: impl Action) {
        self.act_boxed(Box::new(action));
    }

    pub fn act_boxed(&self, action: Box<dyn Action>) {
        let ret = self.event_proxy.send_event(action);

        if ret.is_err() {
            tracing::warn!("Cannot process action: event loop exited")
        }
    }
}

fn handle_window_request(url: String, _features: NewWindowFeatures) -> NewWindowResponse {
    tracing::error!(
        "Unexpected new-window request for: {url}. Currently, conduit only supports one window."
    );
    NewWindowResponse::Deny
}

pub struct App {
    project: Project,
    assets: Option<Assets>,
    window: Option<Window>,
    webview: Option<WebView>,
}

impl App {
    fn load(project: Project, assets: Assets) -> Self {
        const CONDUIT_VERSION: &str = env!("CARGO_PKG_VERSION");
        const CONDUIT_BUILD_ID: u64 = const_random::const_random!(u64);

        let build_kind = if project.is_debug() {
            "debug"
        } else {
            "release"
        };

        let name = &project.name;
        let version = &project.version;

        tracing::info!(
            "Running [{name}-{version}-{build_kind}] using [conduit-{CONDUIT_VERSION}-{CONDUIT_BUILD_ID:x}]"
        );

        Self {
            project,
            assets: Some(assets),
            window: None,
            webview: None,
        }
    }

    pub fn data_dir(&self) -> PathBuf {
        let appdata = env::var_os("APPDATA").expect("APPDATA is not found");
        PathBuf::from(appdata).join(self.project.name.as_str())
    }

    fn create_webview(&mut self) -> Result<()> {
        let assets = self.assets.take().expect("The webview is created once");
        let window = &self.current_window()?;

        // TODO: switch domains (multi-bundle)
        let index_url = format!("bundled://conduit/{}", self.project.index);

        let ipc_host = create_ipc_host();
        let asset_handler = create_asset_handler(self.project, assets);

        let theme = match self.project.dark_theme {
            true => wry::Theme::Dark,
            false => wry::Theme::Auto,
        };

        let environment = WebviewEnv::builder()
            .user_data_folder(self.data_dir())
            .define_over_com()
            .context("Failed to define webview environment")?;

        let webview_settings = WebViewBuilder::new()
            .with_theme(theme)
            .with_url(index_url)
            .with_ipc_handler(ipc_host)
            .with_devtools(self.project.is_debug())
            .with_new_window_req_handler(handle_window_request)
            .with_default_context_menus(self.project.is_debug())
            .with_custom_protocol("bundled".to_string(), asset_handler)
            .with_environment(environment);

        let webview = webview_settings.build(window)?;
        self.webview.replace(webview);

        Ok(())
    }

    pub fn current_window(&self) -> Result<&Window> {
        self.window
            .as_ref()
            .ok_or_eyre("No window is currently open")
    }
}

impl ApplicationHandler<ActionEvent> for App {
    fn resumed(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        let title = self.project.name.to_string();
        let size = PhysicalSize::new(
            self.project.width.to_native(),
            self.project.height.to_native(),
        );

        let fullscreen = self.project.fullscreen;
        let dark_theme = self.project.dark_theme;

        let window_attributes = Window::default_attributes()
            .with_title(title)
            .with_inner_size(size)
            .with_theme(dark_theme.then_some(Theme::Dark))
            .with_fullscreen(maybe_fullscreen(fullscreen));

        let window = event_loop
            .create_window(window_attributes)
            .context("Failed to create window")
            .unwrap();

        lock_aspect_ratio(&window)
            .context("Failed to lock window aspect ratio")
            .unwrap();

        if self.project.custom_cursor {
            window.set_cursor_visible(false);
        }

        self.window.replace(window);

        self.create_webview()
            .context("Failed to create webview")
            .unwrap();
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::Resized(size) => {
                let window = self.window.as_ref().unwrap();
                let webview = self.webview.as_ref().unwrap();

                let size = size.to_logical::<u32>(window.scale_factor());

                webview
                    .set_bounds(Rect {
                        position: LogicalPosition::new(0, 0).into(),
                        size: LogicalSize::new(size.width, size.height).into(),
                    })
                    .unwrap();
            }
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }
            _ => {}
        }
    }

    fn user_event(&mut self, runtime: &Runtime, event: ActionEvent) {
        event.handle_with_runtime(runtime, self).warn();
    }
}

pub static RUNTIME_HANDLE: OnceLock<RuntimeHandle> = OnceLock::new();

fn init_event_loop() -> Result<EventLoop<ActionEvent>> {
    let event_loop = EventLoop::with_user_event()
        .build()
        .context("Failed to build event loop")?;

    let handle = RuntimeHandle::open(&event_loop);
    let _ = RUNTIME_HANDLE.set(handle);

    Ok(event_loop)
}

pub fn run(definition: ProjectDefinition) -> Result<()> {
    let (project, assets) = match definition {
        ProjectDefinition::Bundled(project) => (project, Assets::Bundled),
        ProjectDefinition::Remote(url) => {
            let agent = remote::agent();
            let project = remote::load_manifest(&agent, &url)
                .context("Failed to load the remote manifest")?;
            (project, Assets::Remote { agent, base: url })
        }
    };

    let mut app = App::load(project, assets);
    let event_loop = init_event_loop()?;
    event_loop.run_app(&mut app)?;

    Ok(())
}
