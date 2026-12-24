mod driver;

use std::process::ExitCode;

use clap::Parser;

#[derive(Parser)]
#[command(
    name = "arcana",
    version,
    about = "Check or inspect an Arcana source unit"
)]
struct Cli {
    #[command(flatten)]
    driver: driver::DriverArgs,
}

fn main() -> ExitCode {
    match driver::run(Cli::parse().driver) {
        Ok(status) => status,
        Err(error) => {
            eprintln!("arcana: {error}");
            ExitCode::FAILURE
        },
    }
}
