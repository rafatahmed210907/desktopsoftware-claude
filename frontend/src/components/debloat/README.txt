DebloatPage — customization UI.
Nothing is selected by default. Search, per-item risk labels, exact preview of
registry key/value changes, explicit confirmation, per-item results and one-click
Undo. Applying a change never happens from a bare toggle.
Layout: a bento grid of CategoryCard tiles; the row arrangement lives in
layout.ts (TWEAK_ROWS, APP_ROWS). App removal gets its own section because
Revert can't bring an app back.
ChangesDialog lists applied, removed, failed and already-set items; status.ts
maps the live debloat_status to row states.
Not in the Microsoft Store version (docs/microsoft-store.md).
