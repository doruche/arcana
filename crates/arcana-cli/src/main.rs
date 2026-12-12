mod diagnostic;
mod driver;

use std::process::ExitCode;

use clap::Parser;

#[derive(Parser)]
#[command(name = "arcana", version, about = "Inspect Arcana source code")]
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
