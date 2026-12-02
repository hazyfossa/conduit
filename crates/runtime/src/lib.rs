mod actions;
mod assets;
mod runtime;
mod utils;

use bon::builder;
use conduit_common::Project;
use eyre::Result;

pub use actions::Action;

#[builder(finish_fn = run)]
pub fn runtime(#[builder(default)] tracing: bool, project: Option<Project>) -> Result<()> {
    if tracing {
        utils::tracing::init_tracing();
    }

    let project = project.unwrap_or(utils::resources::load_project_blob()?);
    runtime::run(project)
}
