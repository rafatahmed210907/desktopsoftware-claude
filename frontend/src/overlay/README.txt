Performance overlay. The numbers on the screen are drawn in Rust (see
crates/app/src/hud), without the browser engine. OverlayPanel is the Alt+W
control panel (loaded with #overlay-panel, see main.tsx). OverlayControls,
OverlayPreview and OverlayReadout are shared with the Overlay page; metrics.ts
is the metric catalog. What OverlayReadout shows has to look like hud/paint.rs
and readout.rs.
KeyboardTab is the second tab of the panel: the keys and the mouse.
