// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! Embeds `tip.rc` (the Sekka icon) into `sekka_tip.dll`.
//!
//! Only the DLL of a Windows target gets the resources; the rlib the tests
//! link does not need them. On a Windows host the build fails when they
//! cannot be compiled, so a DLL without its icon is never produced. A
//! non-Windows host has no resource compiler; there the build only goes as far
//! as checking (for example `cargo clippy --target x86_64-pc-windows-msvc` on
//! Linux, which does not link), so the resources are skipped.

use std::env;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=tip.rc");
    println!("cargo:rerun-if-changed=../assets/sekka.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    // `cfg!(windows)` in a build script describes the host it runs on.
    if !cfg!(windows) {
        return;
    }
    if let Err(error) =
        embed_resource::compile_for_cdylib("tip.rc", embed_resource::NONE).manifest_required()
    {
        panic!("could not embed tip.rc into sekka_tip.dll: {error}");
    }
}
