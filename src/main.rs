mod app;
mod config;
mod console;
mod db;
mod error;
mod handlers;
mod logging;
mod models;
mod mtproto;
mod render;
mod runtime;
mod services;
mod state;
mod telegram;
mod ui;
mod util;

use std::process::ExitCode;

const RUNTIME_STACK_SIZE: usize = 4 * 1024 * 1024;

fn build_runtime() -> std::io::Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_multi_thread()
        .thread_stack_size(RUNTIME_STACK_SIZE)
        .enable_all()
        .build()
}

fn main() -> ExitCode {
    if std::env::args_os().nth(1).is_some() {
        eprintln!("usage: iskrasaver");
        return ExitCode::FAILURE;
    }
    let root = match std::env::current_dir() {
        Ok(root) => root,
        Err(error) => {
            eprintln!("cannot open the working directory: {error}");
            return ExitCode::FAILURE;
        }
    };
    if let Err(error) = config::init(&root) {
        eprintln!("Configuration error: {error}");
        return ExitCode::FAILURE;
    }
    let paths = config::Paths::under(&root);
    if let Err(error) = logging::init(&paths.logs_dir) {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }
    console::enable_colors();
    let runtime = match build_runtime() {
        Ok(runtime) => runtime,
        Err(error) => {
            tracing::error!("Cannot start the async runtime: {error}");
            return ExitCode::FAILURE;
        }
    };
    match runtime.block_on(app::run::serve(paths)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!("Bot stopped with an error: {error}");
            ExitCode::FAILURE
        }
    }
}
