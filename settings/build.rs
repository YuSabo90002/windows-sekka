// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! Embeds `settings.rc` (the settings dialog, the Sekka icon and the
//! application manifest) into `sekka-settings.exe`.
//!
//! Only a Windows target gets the resources. On a Windows host the build fails
//! when they cannot be compiled, so an executable without its dialog is never
//! produced. A non-Windows host has no resource compiler; there the build only
//! goes as far as checking (for example `cargo clippy --target
//! x86_64-pc-windows-msvc` on Linux, which does not link), so the resources
//! are skipped.

use std::env;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=settings.rc");
    println!("cargo:rerun-if-changed=sekka-settings.exe.manifest");
    println!("cargo:rerun-if-changed=../assets/sekka.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    // `cfg!(windows)` in a build script describes the host it runs on.
    if !cfg!(windows) {
        return;
    }
    if let Err(error) =
        embed_resource::compile("settings.rc", embed_resource::NONE).manifest_required()
    {
        panic!("could not embed settings.rc into sekka-settings.exe: {error}");
    }
}
