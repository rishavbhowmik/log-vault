//! log-vault binary: terminal setup + event loop. UI state lives in `app`.

use ratatui::crossterm::event::{self, Event, KeyCode, KeyModifiers};
use tui_textarea::TextArea;

fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;
    let mut terminal = ratatui::init();
    let result = run(&mut terminal);
    ratatui::restore();
    result
}

fn run(terminal: &mut ratatui::DefaultTerminal) -> color_eyre::Result<()> {
    let mut editor = TextArea::default();
    loop {
        terminal.draw(|f| f.render_widget(&editor, f.area()))?;
        if let Event::Key(key) = event::read()? {
            if key.modifiers == KeyModifiers::CONTROL && key.code == KeyCode::Char('q') {
                return Ok(());
            }
            editor.input(key);
        }
    }
}
