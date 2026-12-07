#![windows_subsystem = "windows"]
use conduit_runtime::*;

fn main() -> eyre::Result<()> {
    runtime().run()
}
