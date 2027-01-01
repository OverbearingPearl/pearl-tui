//! host --- the one event loop a pearl screen runs in.
//!
//! The loop owns the terminal lease (the startup probe, the legacy notice,
//! raw mode, alternate screen and enhanced keys), the backend wrapper that
//! keeps a caret from blinking at the draw rate, and the wait on the runtime's
//! event source. A screen supplies drawing and key handling through [`Host`];
//! nothing here knows what a task, a queue or a price is.

use std::io::{self, Stdout};
use std::time::{Duration, Instant};

use crossterm::cursor::SetCursorStyle;
use crossterm::event::{Event, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
use crossterm::execute;
use pearl_terminal::{Enter, Event as TerminalEvent, Runtime};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::Position;
use ratatui::layout::Rect;

/// How often a screen with work moving on it wakes to redraw. A screen at
/// rest asks for no tick at all and parks in the terminal's reader, so an idle
/// surface costs no frames and no wake-ups.
pub const BUSY_TICK: Duration = Duration::from_millis(33);

/// How long a wheel notch waits for the frame that draws it. Long enough that
/// the notches of one flick of the wheel land in one frame, short enough that
/// a hand feels no delay between the wheel and the surface.
pub const WHEEL_HOLD: Duration = Duration::from_millis(12);

/// The shortest wake the loop asks for. A tick shorter than this is no
/// guarantee at all: a timer at zero fires at once and the loop spins.
const MIN_TICK: Duration = Duration::from_millis(1);

/// Whether `mouse` is a turn of the wheel rather than a click or a move. A
/// wheel notch is a step the screen takes now; every other mouse event is a
/// place the hand pointed at and is answered as it arrives.
pub fn is_wheel(mouse: MouseEvent) -> bool {
    matches!(
        mouse.kind,
        MouseEventKind::ScrollUp | MouseEventKind::ScrollDown
    )
}

/// The wheel notch waiting for the frame that draws it.
///
/// A terminal answers one turn of the wheel with one mouse event, and the
/// loop draws a frame for each event it reads. That is the right rate while
/// the surface keeps up. A long report takes longer to paint than a hand
/// takes to spin the wheel, and then the notches queue up behind the frames:
/// every one of them is painted long after the hand has stopped, so a flick
/// carries the surface far past where the hand ended.
///
/// A wheel names a place rather than a count. The notch is therefore held
/// here for [`WHEEL_HOLD`], and a newer notch that arrives first abandons the
/// one that has not been drawn yet: the older place is already stale. A
/// burst ends as one frame at the place the hand stopped.
#[derive(Debug, Default)]
pub struct Wheel {
    due: Option<Instant>,
    held: Option<MouseEvent>,
}

impl Wheel {
    /// Hold one notch for the frame that draws it, abandoning the notch held
    /// before it. The first notch of a burst settles when that frame is due;
    /// the ones after it join the same hold rather than pushing it away, so
    /// the surface keeps moving while the wheel is still turning.
    pub fn push(&mut self, at: Instant, mouse: MouseEvent) {
        self.due.get_or_insert(at + WHEEL_HOLD);
        self.held = Some(mouse);
    }

    /// Whether a notch is waiting for its frame.
    pub fn waiting(&self) -> bool {
        self.due.is_some()
    }

    /// Whether the held notch is owed its frame `now`.
    pub fn ready(&self, now: Instant) -> bool {
        self.due.is_some_and(|due| now >= due)
    }

    /// How long until the held notch is owed a frame, or `None` when nothing
    /// is held. The loop wakes no later than this.
    pub fn left(&self, now: Instant) -> Option<Duration> {
        Some(self.due?.saturating_duration_since(now))
    }

    /// Take the held notch, for the screen that is about to draw it.
    pub fn take(&mut self) -> Option<MouseEvent> {
        self.due = None;
        self.held.take()
    }
}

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
    fn terminal(&mut self, _info: &pearl_terminal::Terminal) {}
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
fn pearl_tui_width(info: &pearl_terminal::Terminal) {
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
    let mut wheel = Wheel::default();
    loop {
        if host.quitting() {
            break;
        }
        // A notch whose hold has passed is taken by this frame, not the next
        // one: the frame is drawn for it.
        if wheel.ready(Instant::now()) {
            answer_wheel(host, &mut wheel);
        }
        // A notch still inside its hold is not drawn. Painting it would be
        // the stale frame the hold exists to save.
        if !wheel.waiting() {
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
        }
        // Wake for whichever comes first: the screen's own tick, or the frame
        // the held notch is owed. A held notch with no tick would otherwise
        // sit in the reader until something else arrived to draw it.
        let period = match (wheel.left(Instant::now()), host.moving()) {
            // A held notch is owed a frame no later than its hold runs out,
            // and never at a zero delay: a tick of nothing is no tick at all
            // and the loop would sit in the reader with the notch held.
            (Some(left), true) => Some(left.max(MIN_TICK).min(host.tick())),
            (Some(left), false) => Some(left.max(MIN_TICK)),
            (None, true) => Some(host.tick()),
            (None, false) => None,
        };
        runtime.set_tick(period);
        match runtime.next()? {
            TerminalEvent::Key(key) => {
                log_terminal(log, &TerminalEvent::Key(key));
                answer_wheel(host, &mut wheel);
                host.key(key);
            }
            TerminalEvent::Resize(columns, rows) => {
                log_terminal(log, &TerminalEvent::Resize(columns, rows));
                answer_wheel(host, &mut wheel);
                host.resized(columns, rows);
            }
            TerminalEvent::Paste(text) => {
                log_terminal(log, &TerminalEvent::Paste(text.clone()));
                answer_wheel(host, &mut wheel);
                host.paste(text);
            }
            TerminalEvent::Mouse(mouse) if is_wheel(mouse) => {
                log_terminal(log, &TerminalEvent::Mouse(mouse));
                wheel.push(Instant::now(), mouse);
            }
            TerminalEvent::Mouse(mouse) => {
                log_terminal(log, &TerminalEvent::Mouse(mouse));
                answer_wheel(host, &mut wheel);
                host.mouse(mouse);
            }
            TerminalEvent::Tick | TerminalEvent::Wake => {}
        }
    }
    Ok(())
}

/// Hand the screen the wheel notch it is holding, if it holds one. Any other
/// input goes after the notch: the place the wheel named was named first.
fn answer_wheel(host: &mut impl Host, wheel: &mut Wheel) {
    if let Some(mouse) = wheel.take() {
        host.mouse(mouse);
    }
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
