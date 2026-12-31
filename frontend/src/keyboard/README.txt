The keys as the page shows them: which there are (keys.ts), where they go
(layout.ts, arrange.ts), what is pressed (press.ts), and how it looks. The keys
on the screen are drawn in Rust (crates/app/src/hud) with the same rules;
places.test.ts keeps both in step. Design: docs/keyboard-overlay.md.
SizeAndPlace is shared by the page and the Alt+W panel.
