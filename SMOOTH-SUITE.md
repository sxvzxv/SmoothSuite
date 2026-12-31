# Smooth Suite

Open Settings from the taskbar context menu. SmoothSuite.exe hosts File Explorer, Task Manager and Settings as window threads. Existing preferences stay in the SmoothStars data directory. Quit closes all hosted windows, so finish file transfers first.

## Screenshot Studio

Press **Win + Shift + S** or **Print Screen**. Both bindings can be disabled individually in Screenshot Studio. They yield to Windows when Smooth enters game mode. The Quick Settings screenshot command also opens Studio. For a timer, choose **3 seconds** in Screenshot Studio.

- Drag in any direction across the frozen desktop. The top toolbar switches between Region, Window and All screens. Use **F** for the entire virtual desktop, **W** and click a titled window, or **R** for a region. Window capture crops the visible screen and includes anything covering that window.
- **Quick copy** closes the overlay after copying so you can paste immediately. A temporary preview appears above the taskbar. Click it to edit, dismiss with × or right-click, or let it expire. The preview is local to Smooth Suite and does not go into Windows Notification Center. The notification duration comes from Notifications. Disable **Capture preview** to suppress it. Turn Quick copy off to go straight into editing.
- Drag a region with Mark, Blur, Pixel or Crop. Click with Text, type and press Enter. Click Pick to copy a hex color. Color cycles through swatches and Size changes stroke width.
- **Tab** moves the toolbar. **Ctrl + Z** and **Ctrl + Y** undo or redo annotations. Crop changes the export bounds separately. New resets edits on the frozen screen.
- **Ctrl + C** copies the edited image. **Ctrl + S** saves a timestamped PNG in `Pictures\Screenshots`. Scale cycles through 100%, 75%, 50% and 25%. **Enter** or Done copies and closes. Escape or right-click closes. Hover over a tool for its name or shortcut.
- OCR copies recognized text using locally available Windows OCR languages. Pin floats the image above other windows. Drag to move the pin and right-click to close it.
- **Save selections** saves the original capture to `Pictures\Screenshots`. Saving edited copies creates separate files. For private screenshots disable both automatic outputs before selecting. Clipboard history can retain the original before edits.
- Capture history opens the pictures filter of the existing clipboard manager. It requires clipboard history. Reopening a large picture in the editor fits it to the display and may reduce resolution.

## Dynamic Island

The desktop-only island is a native Rust adaptation of [PILLAR](https://github.com/warpirate/pillar-dynamic-island-for-windows/tree/4017de9ee1c83d156952771a9f685175bbb27e9f) by warpirate. Its MIT notice is in `third-party/pillar/LICENSE` and available from the executable with `--pillar-license`.

Click the desktop to see the clock or current timer. Hover for CPU, GPU and RAM. Enable **Stats at rest** to leave the readout visible. Click to expand the panel. Escape, right-click or click outside to collapse it.

- **System** shows the last 40 samples, network throughput, uptime and dedicated GPU memory. The island runs on the primary monitor. GPU percentage shows the busiest engine reported by Windows, summed across processes on that engine. VRAM totals the reported adapters. A dash indicates an unavailable counter.
- **Timer** offers 5, 15, 25 and 45 minute presets with pause, resume and stop. **Focus** starts the configured focus countdown and shows open tasks. Starting a timer replaces the current countdown.
- **Media** controls the active Windows media session. **Audio** adjusts master volume and opens the Suite mixer.
- **Notifs** lists recent notifications available to Smooth Suite. Opening one uses the same action as the notification center.
- The footer opens Screenshot Studio and island settings. The port uses Smooth Suite's existing services and does not include Prism AI.

Choose left, center or right alignment, top margin and which details appear. Activity includes volume, song changes and capture feedback. Notification summaries are optional and show only the sender app. The dashboard shows system load and this process's CPU use and working set.

## Utilities and customization

- **Appearance → Accent** keeps the presets and adds a color wheel. Drag for hue and saturation, adjust brightness below and click the hex value to copy it.

- In Utilities, enable **Alt + Space** to open the existing launcher. Try `3 mi to km`, `32 F to C`, `2 h to min` or `clip invoice`. The clip prefix searches local clipboard history.
- Utilities also opens the mixer, notifications and clipboard. Unpinned history expiration is disabled initially. Changing it to one or seven days includes existing unpinned entries. The password manager filter uses the clipboard owner's executable name and cannot detect every sensitive copy.
- Wallpaper Studio controls star density, speed, color, shooting stars, connections near the pointer, and 15, 30 or 60 FPS. Audio response uses the same signal as the taskbar visualizer.
- Other contains Weather and accounts, AI limits, Shortcuts, Privacy and About.

## Development

Build with `build-stars.ps1` from the local Rust workspace. Run `cargo test --workspace --locked --profile fast` with the same toolchain environment. The executable accepts `--island-preview` for an eight-second preview and `--capture` for a standalone capture.
