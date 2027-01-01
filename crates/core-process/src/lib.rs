// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Running processes (with per-process CPU, memory and disk I/O) and
//! Windows services. Destructive actions refuse to touch the processes and
//! services Windows itself depends on.

pub mod cycles;
pub mod processes;
pub mod services;
