# pearl-tui

Generic terminal UI toolkit:

- `frame` — `Insets`, `Offset`, `Region`, `Surface` geometry.
- `fit` — display-column measurement and whole-item fitting (`width_of`,
  `fit`, `fit_keeping`, `fit_worth` and its `Worth` for a row whose items are
  not equally needed, `head`, `tail`, `middle`, `label_keeping`,
  `tail_path`).
- `marks` — markdown answers drawn as styling and glyphs, never syntax.
- `style` — attribute-only styles with an optional calm 256-colour hue
  (`heart` for the pink the wordmark's heart wears, the one slot chosen for how
  it looks rather than for what it warns about), and `split_hint` for the key
  hint at the end of a header item.
- `host` — the `Host` trait and `run` loop: terminal lease, probe, enhanced
  key flags, the `Quiet` backend, cursor-shape suppression, `Wheel` (a burst
  of wheel notches is answered by one frame at the place the hand stopped)
  and the event log (`PEARL_EVENT_LOG`).
- `testkit` — a `TestBackend` terminal and plain-text frame reader.

## In the family

- **Built on:** `pearl-terminal`.
- **Used by:** `pearl-input`, `pearl-keys-playground`, `pearl-ui`.
