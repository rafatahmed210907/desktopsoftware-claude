# Third-party notices

This file lists third-party projects whose code, configuration shape, or
assets are used by or adapted into Windows All-in-One Utility. It is kept in
sync manually for the reference configuration and generated in CI for the
full Rust dependency inventory (see `scripts/`).

## Win11Debloat

- Source: https://github.com/Raphire/Win11Debloat
- Copyright (c) 2020 Raphire (https://github.com/Raphire)
- License: MIT
- Usage in this project: the debloat/customization **data model** (app
  allowlist entries with recommendation and removal method; feature
  categories and groups) is modeled after Win11Debloat's configuration.
  No Win11Debloat code is executed at runtime. Adapted configuration data
  preserves this attribution.

```
MIT License

Copyright (c) 2020 Raphire (https://github.com/Raphire)

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## RustyFiles

- Source: https://github.com/gelenmedya/rustyfiles, version 1.3.5
- Copyright (c) 2026 Özer Güzel (gelenmedya). Thank you.
- License: MIT
- Usage in this project: `crates/core-files/src/bin.rs`, which renames files into the
  Recycle Bin and writes their records, is adapted from its `fastrecycle.rs`.

```
MIT License

Copyright (c) 2026 Özer Güzel (gelenmedya)

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## winget-pkgs

- Source: https://github.com/microsoft/winget-pkgs
- Copyright (c) Microsoft Corporation and contributors. Thank you to everyone who
  keeps the versions of so many programs up to date.
- License: MIT
- Usage in this project: Program updates downloads the index Microsoft builds from
  this repository (`source2.msix`) and compares it with the installed programs. The
  index is not part of the app.

## BatteryHub

- Source: https://github.com/ferloom/Wireless-Device-Battery-Monitor
- By ferloom and contributors
- License: GPL-3.0
- Usage in this project: only in the widgets program (`vendor/smooth`, GPL-3.0). The
  list of receivers in `crates/platform/src/battery_ids.rs` is taken from it, and
  `batteries.rs` asks the devices the way it documents.

## ATK Control

- Source: https://github.com/NasirA1991/atk-control
- Copyright (c) 2026 Nasir A. and ATK Control contributors
- License: MIT. Permission is granted, free of charge, to any person obtaining a copy
  to use, copy, modify, merge, publish, distribute, sublicense and/or sell it, subject
  to this notice being included. It is provided "as is", without warranty of any kind.
- Usage in this project: only in the widgets program. The names in
  `vendor/smooth/crates/platform/src/mouse_names.rs` are from its `docs/audit/catalog.md`.

## A dynamic island at the top of the screen (proposal for Smooth)

- Source: https://github.com/fursonek/smooth/pull/45
- By dayumcodes (https://github.com/dayumcodes)
- License: GPL-3.0, as Smooth
- Usage in this project: only in the widgets program (`vendor/smooth`, GPL-3.0). In
  `vendor/smooth/crates/compose/src/glass.rs` the glass goes on above the edge of the
  screen, so that only its lower corners are round. The rest of the island is our own.

## Barcontrol

- Source: https://github.com/Andre3728/Barcontrol
- Copyright (c) 2026 Barcontrol contributors. Thank you.
- License: MIT. Permission is hereby granted, free of charge, to any person
  obtaining a copy of this software, to deal in it without restriction, subject
  to the copyright notice and this permission notice being included. It is
  provided "as is", without warranty of any kind.
- Usage in this project: only in the widgets program (`vendor/smooth`). Its
  message format, and its rules for which phone is shown and for the volume, are written
  anew in `vendor/smooth/crates/core/src/phone.rs` and `crates/platform/src/phone.rs`
  there. Its Android app is not shipped.

## LRCLIB

- Source: https://github.com/tranxuanthang/lrclib, service: https://lrclib.net
- By tranxuanthang (https://github.com/tranxuanthang) and everyone who adds
  lyrics. Thank you.
- License: MIT
- Usage in this project: no code. The widgets ask the free service for the
  lyrics of what is playing, once somebody has switched that on.

## NvAPIWrapper

- Source: https://github.com/falahati/NvAPIWrapper
- By falahati (https://github.com/falahati) and contributors. Thank you.
- License: LGPL-3.0
- Usage in this project: no code. The numbers of the digital vibrance and hue
  functions of `nvapi64.dll` and the layout of their structures, which
  `crates/core-color/src/nvidia.rs` declares on its own, were looked up there.

## AMD Display Library (ADL) SDK

- Source: https://github.com/GPUOpen-LibrariesAndSDKs/display-library
- Copyright (c) 2016 - 2022 Advanced Micro Devices, Inc.
- License: MIT. Permission is hereby granted, free of charge, to any person
  obtaining a copy of this software, to deal in it without restriction, subject
  to the copyright notice and this permission notice being included. It is
  provided "as is", without warranty of any kind.
- Usage in this project: the structures, function signatures and constants in
  `crates/core-color/src/amd.rs` follow its headers. The library itself
  (`atiadlxx.dll`) comes with AMD's driver and is not shipped.

## Smooth

- Source: https://github.com/fursonek/smooth, version 0.6.0 with parts of 0.7.0 and 0.7.1
- By fursonek (https://github.com/fursonek) and Smooth contributors. Thank you
  for making the source public.
- License: GPL-3.0-only (its `motion`, `shapes` and `compose` crates: MIT or
  Apache-2.0). Full text: `vendor/smooth/LICENSE`
- Usage in this project: `utility-widgets.exe` is built from its source in
  `vendor/smooth`, with the changes listed in `vendor/smooth/CHANGES.txt`, and
  shipped next to the app as a separate program under the GPL-3.0. The app runs
  it and is not linked with it. The method that picks an accent colour from the
  wallpaper in `frontend/src/components/widgets/useWallpaper.ts` is adapted from
  the `shapes` crate, used under the Apache License 2.0.
