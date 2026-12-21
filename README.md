# pearl-tui

The generic terminal UI toolkit PEARL screens share, in two crates:

- [`pearl-tui`](crates/pearl-tui) — geometry (`frame`), fitting (`fit`),
  markdown marks (`marks`), the attribute-only palette (`style`), test
  helpers, and the one event-driven terminal host loop (`host`).
- [`pearl-input`](crates/pearl-input) — draft layout and caret placement
  (`draft`) and filesystem path completion (`completion`) over `pearl-text`
  and its editor crates.

The toolkit depends on `pearl-terminal` for the terminal lease and probe and
on ratatui/crossterm for drawing and input. It knows nothing about queues,
tasks, prices, balances, tools or sandboxes.

Consumers: [pearl-agent](https://github.com/OverbearingPearl/pearl-agent)
(its `pearl-ui` product surface crate) and
[pearl-keys-playground](https://github.com/OverbearingPearl/pearl-keys-playground)
(which runs on `pearl_tui::run`).
