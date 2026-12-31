# WinRust components in SmoothSuite

The Rust sources in this directory are adapted from [WinRust](https://github.com/HuhDept/WinRust) commit `addf13656aa9cf26cc458cec4f440740516d21f7` under the included MIT license. SmoothSuite embeds the license, available with `--winrust-license`.

The three window implementations, picker and common library are Cargo path dependencies. Build from the SmoothRust root with build-stars.ps1. The result is target/release/SmoothSuite.exe. The standalone WinRust installer and plugin binaries are not required.

Smooth's Start menu uses smooth:files, smooth:tasks and smooth:settings. Each window has a separate message loop in the shell process. The Windows taskbar can still show separate window buttons. Closing the shell ends all hosted windows. Complete file operations before exiting. Windows may launch external programs for opened files or request a separate elevated process for privileged actions.

To run the isolated window test, set APPDATA to a temporary test folder so existing tray preferences do not affect the test. Run `cargo test --locked -p smooth-shell --profile fast integrated_windows_reopen -- --ignored --nocapture`. It creates a noninteractive desktop and opens, closes and reopens all three windows, checking their process IDs.
