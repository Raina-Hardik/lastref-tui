use clap::Parser;
use crossterm::event::{self, Event, KeyEventKind};
use lastref_core::xdg::XdgDirs;
use lastref_tui::app::{Action, AppState};
use lastref_tui::source::{self, IndexSource};
use lastref_tui::views;

/// Terminal UI for lastref, a read-only Btrfs snapshot space explorer.
#[derive(Debug, Parser)]
#[command(name = "lastref-tui", version)]
struct Cli {
    /// Path to a lastref JSONL index file, or '-' to read from stdin
    #[arg(value_name = "INDEX")]
    index: Option<String>,
}

/// Restores the terminal on normal return, error, or panic unwinding.
struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        ratatui::restore();
    }
}

fn main() {
    let cli = Cli::parse();
    if let Err(error) = run(cli) {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

fn run(cli: Cli) -> Result<(), Box<dyn std::error::Error>> {
    let xdg = XdgDirs::from_env().ok();
    let recents_file = xdg.as_ref().map(source::recents_path);
    let recents = recents_file
        .as_deref()
        .map(source::load_recents)
        .unwrap_or_default();

    let state = match cli.index {
        Some(arg) => {
            let index_source = IndexSource::from_arg(&arg);
            let index = source::load_index(&index_source).map_err(|error| error.to_string())?;
            AppState::loaded(index_source, index, recents, recents_file)
        }
        None => AppState::open_prompt(recents, recents_file),
    };

    run_tui(state)?;
    Ok(())
}

fn run_tui(mut state: AppState) -> std::io::Result<()> {
    let mut terminal = ratatui::try_init().map_err(|error| {
        std::io::Error::new(
            error.kind(),
            format!("cannot initialize terminal (is this a TTY?): {error}"),
        )
    })?;
    let _guard = TerminalGuard;

    loop {
        terminal.draw(|frame| views::render(frame, &state))?;

        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }

        match state.handle_key(key) {
            Action::None => {}
            Action::Quit => break,
            Action::Load(index_source) => match source::load_index(&index_source) {
                Ok(index) => state.apply_loaded(index_source, index),
                Err(error) => state.apply_load_error(error.to_string()),
            },
        }

        if state.should_quit {
            break;
        }
    }

    Ok(())
}
