//! host --- the one event loop a pearl screen runs in.
//!
//! The loop owns the terminal lease (the startup probe, the legacy notice,
//! raw mode, alternate screen and enhanced keys), the backend wrapper that
//! keeps a caret from blinking at the draw rate, and the wait on the runtime's
//! event source. A screen supplies drawing and key handling through [`Host`];
//! nothing here knows what a task, a queue or a price is.

use std::io::{self, Stdout};
use std::time::Duration;

use crossterm::cursor::SetCursorStyle;
use crossterm::event::{Event, KeyEvent, KeyModifiers, MouseEvent};
use crossterm::execute;
use pearl_terminal::{Enter, Event as TerminalEvent, Runtime, Terminal as TerminalInfo};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::Position;
use ratatui::layout::Rect;

/// How often a screen with work moving on it wakes to redraw. A screen at
/// rest asks for no tick at all and parks in the terminal's reader, so an idle
/// surface costs no frames and no wake-ups.
pub const BUSY_TICK: Duration = Duration::from_millis(33);

/// What a live screen must answer for the loop to drive it.
pub trait Host {
    /// Paint one frame.
    fn draw(&mut self, frame: &mut ratatui::Frame);
    /// A key arrived.
    fn key(&mut self, key: KeyEvent);
    /// The terminal pasted text.
    fn paste(&mut self, _text: String) {}
    /// The terminal reported a mouse event.
    fn mouse(&mut self, _mouse: MouseEvent) {}
    /// The glass changed size.
    fn resized(&mut self, _columns: u16, _rows: u16) {}
    /// Called before every frame: take in what other threads left.
    fn before_frame(&mut self) {}
    /// Called after the frame is drawn, with the cells the draw filled.
    fn drawn(&mut self, _buffer: &mut Buffer) {}
    /// Whether something on the screen is moving on its own and the loop
    /// should ask for a tick.
    fn moving(&self) -> bool {
        false
    }
    /// How far apart ticks are while `moving` is true. A spinner wants the
    /// busy rate; a once-a-second countdown can ask for a slower wake.
    fn tick(&self) -> Duration {
        BUSY_TICK
    }
    /// The caret shape the frame asks for while a prompt is focused.
    fn caret(&self) -> Option<SetCursorStyle> {
        None
    }
    /// Deferred work after a frame. Returning `true` draws again at once.
    fn settle(&mut self) -> bool {
        false
    }
    /// The screen asks for a clean terminal before the next frame, e.g. after
    /// a style switch. The flag is cleared when read.
    fn redraw(&mut self) -> bool {
        false
    }
    /// Whether the surface has asked to leave.
    fn quitting(&self) -> bool;
    /// The terminal the loop probed before the screen was entered.
    ///
    /// Called before `ground` and `Screen::enter`, so a host can choose its
    /// bindings from the support tier before the first frame.
    fn terminal(&mut self, _info: &TerminalInfo) {}
    /// The terminal answered whether it speaks the enhanced key protocol.
    fn enhanced(&mut self, _capable: bool) {}
    /// The loop has left the terminal: persist whatever the surface owns.
    fn done(&mut self) {}
}

/// How a host opens its terminal.
#[derive(Debug, Clone, Copy)]
pub struct RunConfig {
    pub mouse: bool,
}

impl Default for RunConfig {
    fn default() -> Self {
        Self { mouse: true }
    }
}

/// Settle how this process counts East Asian Ambiguous characters, as the
/// probe measured the terminal: a card framed in `╭─╮│` and cut by counting
/// narrow columns drifts left on a wide console.
fn pearl_tui_width(info: &TerminalInfo) {
    crate::fit::set_width(info.width());
}

/// Run the live screen until [`Host::quitting`] says so. Owns the terminal
/// lease: raw mode and the alternate screen on entry, restored on every exit
/// path including a panic.
pub fn run<H: Host>(host: &mut H, config: RunConfig) -> io::Result<()> {
    // Ask before borrowing the terminal: the probe speaks to /dev/tty, and a
    // legacy notice reads a line that raw mode would never finish. Once the
    // screen is entered, crossterm owns the tty and the answers are gone.
    let info = pearl_terminal::probe();
    pearl_tui_width(&info);
    host.terminal(&info);
    {
        let mut out = io::stdout();
        let mut keys = io::stdin().lock();
        pearl_terminal::ground(&mut out, &mut keys, &info)?;
    }
    let mut screen = pearl_terminal::screen::Screen::enter(
        io::stdout(),
        Enter {
            mouse: config.mouse,
        },
    )?;
    let asked = screen.enhance(info.encoding());
    host.enhanced(asked);
    let backend = Quiet::new(CrosstermBackend::new(io::stdout()));
    let mut terminal = Terminal::new(backend)?;
    let mut log = event_log();
    let result = event_loop(&mut terminal, host, &mut log);
    // Put the caret back before the lease is handed back: leaving the
    // alternate screen first hands the shell a cursor shape the surface
    // chose, and a shell has no way to know it has to ask for its own.
    let restored = execute!(terminal.backend_mut(), SetCursorStyle::DefaultUserShape)
        .and_then(|()| terminal.show_cursor());
    // The screen is handed back here rather than after the frame's own
    // backend has been dropped: a `?` anywhere above this line, in the
    // drawing or in the wait, is a terminal left holding a flag stack the
    // next program reads keys through.
    screen.hand_back();
    restored?;
    host.done();
    result
}

fn event_loop(
    terminal: &mut Terminal<Quiet<CrosstermBackend<Stdout>>>,
    host: &mut impl Host,
    log: &mut Option<std::fs::File>,
) -> io::Result<()> {
    let mut runtime = Runtime::new();
    let mut last_shape: Option<SetCursorStyle> = None;
    loop {
        if host.quitting() {
            break;
        }
        host.before_frame();
        if host.quitting() {
            break;
        }
        if host.redraw() {
            terminal.clear()?;
        }
        terminal.draw(|frame| host.draw(frame))?;
        host.drawn(terminal.current_buffer_mut());
        if let Some(shape) = host.caret()
            && last_shape != Some(shape)
        {
            execute!(terminal.backend_mut(), shape)?;
            last_shape = Some(shape);
        }
        if host.settle() {
            continue;
        }
        runtime.set_tick(host.moving().then_some(host.tick()));
        match runtime.next()? {
            TerminalEvent::Key(key) => {
                log_terminal(log, &TerminalEvent::Key(key));
                host.key(key);
            }
            TerminalEvent::Resize(columns, rows) => {
                log_terminal(log, &TerminalEvent::Resize(columns, rows));
                host.resized(columns, rows);
            }
            TerminalEvent::Paste(text) => {
                log_terminal(log, &TerminalEvent::Paste(text.clone()));
                host.paste(text);
            }
            TerminalEvent::Mouse(mouse) => {
                log_terminal(log, &TerminalEvent::Mouse(mouse));
                host.mouse(mouse);
            }
            TerminalEvent::Tick | TerminalEvent::Wake => {}
        }
    }
    Ok(())
}

/// One line for one event, for the reports that cannot be answered from the
/// code: whether the terminal sends pinyin spellings, a Return per keystroke,
/// or nothing at all is not something a screen can infer. `PEARL_EVENT_LOG`
/// names a file and the loop writes this line for every event it reads.
pub fn describe_event(event: &Event) -> String {
    match event {
        Event::Key(key) => {
            let held: Vec<&str> = [
                (KeyModifiers::CONTROL, "CONTROL"),
                (KeyModifiers::ALT, "ALT"),
                (KeyModifiers::SHIFT, "SHIFT"),
            ]
            .iter()
            .filter(|(bit, _)| key.modifiers.contains(*bit))
            .map(|(_, name)| *name)
            .collect();
            let held = if held.is_empty() {
                String::from("NONE")
            } else {
                held.join("|")
            };
            format!("key {:?} {held}", key.code)
        }
        Event::Paste(text) => format!("paste {} chars", text.chars().count()),
        Event::Mouse(mouse) => format!("mouse {:?} {},{}", mouse.kind, mouse.column, mouse.row),
        Event::Resize(columns, rows) => format!("resize {columns}x{rows}"),
        Event::FocusGained => String::from("focus gained"),
        Event::FocusLost => String::from("focus lost"),
    }
}

/// Open the event log named by `PEARL_EVENT_LOG`, if it is named at all.
fn event_log() -> Option<std::fs::File> {
    let path = std::env::var("PEARL_EVENT_LOG").ok()?;
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .ok()
}

fn log_terminal(log: &mut Option<std::fs::File>, event: &TerminalEvent) {
    let Some(log) = log.as_mut() else {
        return;
    };
    use std::io::Write;
    let described = match event {
        TerminalEvent::Key(key) => describe_event(&Event::Key(*key)),
        TerminalEvent::Paste(text) => describe_event(&Event::Paste(text.clone())),
        TerminalEvent::Resize(columns, rows) => describe_event(&Event::Resize(*columns, *rows)),
        TerminalEvent::Mouse(mouse) => describe_event(&Event::Mouse(*mouse)),
        _ => return,
    };
    writeln!(log, "{described}").ok();
}

/// The cell a surface with nothing to type into leaves its cursor on, hidden:
/// the left of the bottom row, where the input method's unconfirmed spelling
/// has a whole line's room.
pub fn park(area: Rect) -> (u16, u16) {
    (area.x, area.y.saturating_add(area.height.saturating_sub(1)))
}

/// A backend that writes no cursor command the terminal is already in.
///
/// A screen with work moving on it redraws thirty times a second, and ratatui
/// writes the cursor for every frame: it moves it over each run of cells its
/// diff writes and back onto the caret, and hides it outright on a frame with
/// no caret. A terminal restarts its blink timer whenever the cursor is hidden
/// or shown again, so a hide/show pair per frame is a caret blinking at thirty
/// hertz rather than at its own rate. This wrapper says nothing the terminal
/// is already doing.
pub struct Quiet<B> {
    inner: B,
    visible: bool,
    at: Option<Position>,
    parked: Option<Position>,
}

impl<B> Quiet<B> {
    pub fn new(inner: B) -> Self {
        Self {
            inner,
            visible: true,
            at: None,
            parked: None,
        }
    }

    /// The backend underneath, for a story that counts what actually reached
    /// the terminal rather than what was asked of the wrapper.
    pub fn inner(&self) -> &B {
        &self.inner
    }
}

impl<B: io::Write> io::Write for Quiet<B> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.inner.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

impl<B: ratatui::backend::Backend> ratatui::backend::Backend for Quiet<B> {
    type Error = B::Error;

    fn draw<'a, I>(&mut self, content: I) -> Result<(), Self::Error>
    where
        I: Iterator<Item = (u16, u16, &'a ratatui::buffer::Cell)>,
    {
        let mut content = content.peekable();
        if content.peek().is_none() {
            return Ok(());
        }
        self.inner.draw(content)?;
        self.at = None;
        if let Some(parked) = self.parked {
            self.inner.set_cursor_position(parked)?;
            self.at = Some(parked);
        }
        Ok(())
    }

    fn hide_cursor(&mut self) -> Result<(), Self::Error> {
        if self.visible {
            self.inner.hide_cursor()?;
            self.visible = false;
        }
        let size = self.inner.size()?;
        let (x, y) = park(Rect::new(0, 0, size.width, size.height));
        let park = Position::new(x, y);
        if self.at != Some(park) {
            self.inner.set_cursor_position(park)?;
            self.at = Some(park);
        }
        self.parked = Some(park);
        Ok(())
    }

    fn show_cursor(&mut self) -> Result<(), Self::Error> {
        if !self.visible {
            self.inner.show_cursor()?;
            self.visible = true;
        }
        self.parked = None;
        Ok(())
    }

    fn get_cursor_position(&mut self) -> Result<Position, Self::Error> {
        self.inner.get_cursor_position()
    }

    fn set_cursor_position<P: Into<Position>>(&mut self, position: P) -> Result<(), Self::Error> {
        let position = position.into();
        if self.at == Some(position) {
            return Ok(());
        }
        self.inner.set_cursor_position(position)?;
        self.at = Some(position);
        self.parked = None;
        Ok(())
    }

    fn clear(&mut self) -> Result<(), Self::Error> {
        self.inner.clear()
    }

    fn clear_region(&mut self, clear_type: ratatui::backend::ClearType) -> Result<(), Self::Error> {
        self.inner.clear_region(clear_type)
    }

    fn size(&self) -> Result<ratatui::layout::Size, Self::Error> {
        self.inner.size()
    }

    fn window_size(&mut self) -> Result<ratatui::backend::WindowSize, Self::Error> {
        self.inner.window_size()
    }

    fn flush(&mut self) -> Result<(), Self::Error> {
        self.inner.flush()
    }
}
