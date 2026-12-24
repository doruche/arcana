//! Terminal presentation lives here. Keep file paths and inspection data
//! on their original streams, outside the diagnostic renderer.

mod diagnostic;

use std::env;

use clap::ColorChoice;
use clap::builder::styling::{AnsiColor, Style, Styles};

pub(crate) use diagnostic::Diagnostics;

pub(crate) const ERROR: Style = AnsiColor::Red.on_default().bold();
pub(crate) const WARNING: Style = AnsiColor::Yellow.on_default().bold();
pub(crate) const SUCCESS: Style = AnsiColor::Green.on_default().bold();
pub(crate) const ACCENT: Style = AnsiColor::Cyan.on_default();
pub(crate) const BOLD: Style = Style::new().bold();
pub(crate) const DIM: Style = Style::new().dimmed();

pub(crate) const fn help_styles() -> Styles {
    Styles::styled()
        .header(ACCENT.bold())
        .usage(ACCENT.bold())
        .literal(BOLD)
        .placeholder(ACCENT)
        .error(ERROR)
        .invalid(WARNING)
        .valid(SUCCESS)
}

// Clap exits early for help, version and usage errors. Only in that case
// do we need to read the color override before getting parsed arguments.
pub(crate) fn early_color() -> ColorChoice {
    let mut args = env::args_os().skip(1).take_while(|arg| arg != "--");
    let mut color = ColorChoice::Auto;
    while let Some(arg) = args.next() {
        let value = if arg == "--color" {
            args.next().and_then(|s| s.into_string().ok())
        } else {
            arg.to_str()
                .and_then(|s| s.strip_prefix("--color="))
                .map(str::to_owned)
        };
        if let Some(choice) = value.and_then(|s| s.parse().ok()) {
            // Clap lets a subcommand override a value set on its parent.
            color = choice;
        }
    }
    color
}

pub(crate) fn set_color(color: ColorChoice) {
    let choice = match color {
        ColorChoice::Always => anstream::ColorChoice::Always,
        ColorChoice::Never => anstream::ColorChoice::Never,
        ColorChoice::Auto => anstream::ColorChoice::Auto,
    };
    choice.write_global();
}

pub(crate) fn rich<S: anstream::stream::RawStream>(stream: &anstream::AutoStream<S>) -> bool {
    stream.is_terminal() || stream.current_choice() != anstream::ColorChoice::Never
}
