# Smooth Stars

Windows 11 x64 custom build of Smooth 0.6.0, based on https://github.com/fursonek/smooth at f8599a83c7216d11eca02cb884f4af203839281f. GPL-3.0-only. See LICENSE and README.md for the upstream features and terms.

## Using the build

1. If the original Smooth is running, right-click its bar and choose Quit.
2. Open Smooth Stars.exe. The Windows taskbar is hidden while the replacement is running. Right-click the bar to open Settings or Quit. Opening the same executable again also opens settings.
3. In Settings > Bar, use Layout to adjust the height (34 to 64 logical pixels), right docking, the desktop button and stars. The height follows Windows scaling and Smooth's overall size. Music follows the same height. Notification popups can still expand.
4. Under Bar > Tray icons, pin the background apps you want shown beside the clock. Select the date to open the calendar or the network and volume icons for quick settings. The screen symbol next to the time toggles Show Desktop.
5. The star field sits behind the icons on the Windows 11 raised desktop. Move the cursor to shift depth, or drag to add drift. The layer is temporary. Existing wallpaper software can keep running behind it.

First normal launch reads the original Smooth config if present. Changes are saved independently under %LOCALAPPDATA%\SmoothStars. Upstream update checks default to off because installing an upstream build would replace the custom behavior. Use the portable EXE. The inherited install and startup controls share Windows integration with upstream Smooth.

## PowerShell commands from the Desktop

    & ".\Smooth Stars.exe" --stars-preview
    & ".\Smooth Stars.exe" --try
    & ".\Smooth Stars.exe" --quit
    & ".\Smooth Stars.exe" --restore

The wallpaper preview lasts eight seconds. Trial mode leaves the Windows taskbar alone and skips the wallpaper. Quit restores Windows. Restore is a fallback if the normal bar stays hidden.

## Rebuild

On Windows with Rust 1.90 or newer and the Visual Studio C++ tools, run cargo build --release --locked. The executable is target\release\smooth.exe. On this PC the local GNU toolchain can also be selected by running .\build-stars.ps1 in this folder. No global PATH changes are required.

## Media and tray update

In Settings > Bar > Layout, choose Left, Center or Join right under Spotify and media. Drag a playing or paused track to the left edge, the middle, or onto the right-hand clock group. Other alerts can temporarily replace the music display.

The arrow beside the network and volume controls opens the tray grid. Left-click a tray icon to activate it or right-click for its own menu. Use the pin button for persistent icons. Right-click empty space anywhere along the visible bar for settings, tray icons, Task Manager and Quit.

The wallpaper uses a 30 FPS frame deadline, with rendering paused behind a full-screen game.
