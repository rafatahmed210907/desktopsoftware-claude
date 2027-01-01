The Widgets section (third sidebar button). Minimal control: Home (WidgetsPage,
Minimal) and What's inside (InsidePage). Advanced control adds a page for each
area (SettingsPages), all made from the list in settings.ts, which has every
option once. The pages share widgetsStore; a choice reaches running widgets at
once and can be undone. rendering.ts and RealWidgets.tsx show the pictures the
widgets program paints of itself. See docs/widgets.md.
IcloudAccount signs in to iCloud and out; the password is kept only until it is sent.
BarEditor sets size, padding, spacing and corners of one bar widget (forms.ts);
QuickTiles arranges quick settings (tiles.ts); steadyOrder.ts keeps the rows of a
list where they are when one is switched.
