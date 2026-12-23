// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Draws real DirectX frames at a known pace and checks the counted rate.
//! Needs administrator rights, so it is skipped without them except on CI,
//! where the runners have them.
#![cfg(windows)]

use std::time::{Duration, Instant};

use core_metrics::providers::frames::FrameCounter;
use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_FLAG, D3D11_SDK_VERSION, D3D11CreateDeviceAndSwapChain,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_MODE_DESC, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    DXGI_PRESENT, DXGI_SWAP_CHAIN_DESC, DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGISwapChain,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW,
};
use windows::core::w;

/// A software-rendered swap chain on a window that is never shown.
fn swap_chain() -> IDXGISwapChain {
    unsafe {
        let window: HWND = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!("frame test"),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            64,
            64,
            None,
            None,
            None,
            None,
        )
        .expect("window");
        let desc = DXGI_SWAP_CHAIN_DESC {
            BufferDesc: DXGI_MODE_DESC {
                Width: 64,
                Height: 64,
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                ..Default::default()
            },
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 1,
            OutputWindow: window,
            Windowed: true.into(),
            ..Default::default()
        };
        let mut chain = None;
        D3D11CreateDeviceAndSwapChain(
            None,
            D3D_DRIVER_TYPE_WARP,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_FLAG(0),
            None,
            D3D11_SDK_VERSION,
            Some(&desc),
            Some(&mut chain),
            None,
            None,
            None,
        )
        .expect("Direct3D device");
        chain.expect("swap chain")
    }
}

#[test]
fn counts_the_frames_a_process_draws() {
    let mut counter = FrameCounter::default();
    counter.set_enabled(true);
    if let Some(reason) = counter.failure() {
        assert!(
            std::env::var_os("CI").is_none(),
            "frame counting must work on CI: {reason}"
        );
        eprintln!("skipped: {reason}");
        return;
    }

    let chain = swap_chain();
    let started = Instant::now();
    let mut drawn = 0u32;
    while started.elapsed() < Duration::from_secs(5) {
        unsafe { chain.Present(0, DXGI_PRESENT(0)) }.unwrap();
        drawn += 1;
        std::thread::sleep(Duration::from_millis(16));
    }
    let actual = drawn as f32 / started.elapsed().as_secs_f32();
    let counted = counter
        .rate_of(std::process::id())
        .expect("this process just drew frames");
    println!("drew {actual:.1} fps, counted {counted:.1} fps");
    assert!(
        (counted - actual).abs() < actual * 0.2,
        "drew {actual} fps but counted {counted}"
    );
}
