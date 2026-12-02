#![windows_subsystem = "windows"]
use eyre::Result;

fn main() -> Result<()> {
    conduit_runtime::runtime().run()
}
