# SmoothSuite

A customized Windows 11 desktop shell built on [Smooth](https://github.com/fursonek/smooth). This fork combines the taskbar, Dynamic Island, desktop widgets, recording, screenshots, file transfers, and compression in one Rust application.

See [the suite guide](SMOOTH-SUITE.md) and [wallpaper notes](STARS.md). The [upstream documentation](README-UPSTREAM.md) describes the original project. Its download links point to upstream builds.

## Build on Windows

Install stable Rust and the Windows C++ build tools with the Windows SDK. From this directory run

~~~powershell
cargo build --locked --release -p smooth-shell
Copy-Item target/release/smooth.exe target/release/SmoothSuite.exe
~~~

Quit any running instance before launching the new build. SmoothSuite changes the desktop shell while it runs. Use Quit in the taskbar menu to exit.

## Smooth Compressor

Open Settings → Utilities. Create verified ZIP files, check an existing archive, or encode an MP4 with a preset or custom size limit. Video compression can reduce quality. Outputs are saved beside the originals.

## License

GPL-3.0-only. See [LICENSE](LICENSE). Third-party notices include [WinRust](third-party/winrust/LICENSE-MIT), [Pillar](third-party/pillar/LICENSE) and [Wisp](crates/shell/WISP-LICENSE.txt).
