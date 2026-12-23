//! Owner-only schema initializer. Never start the game with this login.
use std::{
    io::{self, Write},
    process::ExitCode,
};

fn main() -> ExitCode {
    // Owner-only migration failures can wrap connection details or row data.
    // Never send a panic payload to the deployment logs.
    std::panic::set_hook(Box::new(|_| {
        let _ = writeln!(io::stderr().lock(), "The database initializer panicked.");
    }));
    if std::env::args_os().len() != 1 {
        eprintln!("Usage: trace7-init (set DATABASE_URL and GAME_RUNTIME_ROLE)");
        return ExitCode::FAILURE;
    }
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        eprintln!("Cannot start the database initializer.");
        return ExitCode::FAILURE;
    };
    match runtime.block_on(trace7_database::native::initialize_owner()) {
        Ok(()) => {
            println!("Netrunner schema and runtime grants ready.");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
