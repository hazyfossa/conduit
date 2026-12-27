pub mod actions;
mod assets;
mod remote;
mod runtime;
mod utils;

use std::thread;

use bon::builder;
use eyre::Result;

pub use eyre;
pub use tracing;

pub use actions::Action;
pub use conduit_common::{Project, ProjectDefinition, RemoteUrl};
pub use runtime::{App, Runtime, RuntimeHandle};

#[builder(finish_fn(name = run))]
pub fn runtime(
    #[builder(default = true)] tracing: bool,
    project: Option<ProjectDefinition>,
) -> Result<()> {
    if tracing {
        utils::tracing::init_tracing();
    }
    let definition = match project {
        Some(definition) => definition,
        None => utils::resources::load_project_definition()?,
    };

    runtime::run(definition)?;

    Ok(())
}

mod builder_ext {
    use super::runtime_builder::*;
    use super::*;

    impl<S> RuntimeBuilder<S>
    where
        S: IsComplete,
    {
        pub fn run_with_thread(
            self,
            f: impl FnOnce(&RuntimeHandle) -> Result<()> + Send + 'static,
        ) -> Result<()> {
            let thread = thread::spawn(|| {
                let runtime_handle = runtime::RUNTIME_HANDLE.wait();
                f(runtime_handle)
            });

            self.run()?;

            thread.join().unwrap()?;

            Ok(())
        }

        #[cfg(feature = "tokio")]
        pub fn run_with_tokio(
            self,
            f: impl AsyncFnOnce(&RuntimeHandle) -> Result<()> + Send + 'static,
        ) -> Result<()> {
            self.run_with_thread(|handle| {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()?;

                rt.block_on(f(handle))
            })
        }
    }
}
