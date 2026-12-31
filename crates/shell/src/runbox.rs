//! The Run field is transient. Never store command lines in the config.
use crate::{state::*, ui::*};
use smooth_core::color::Palette;
use smooth_platform::util;

pub fn draw(ui: &mut Ui) {
    let mut a = ui.p.area().inset(22., 18.);
    let mut head = a.cut_top(34.);
    ui.p.icon('\u{E756}', head.cut_left(28.), 19., ui.c.text);
    ui.icon_button(head.cut_right(32.), g::CLOSE, "Close", Act::Close);
    ui.text("Smooth Run", head, 19., 600, ui.c.text);
    a.cut_top(12.);
    ui.field(a.cut_top(42.), Field::Run, "App, command, folder or URL", Some(g::SEARCH), 15.);
    a.cut_top(9.);
    let mut bottom = a.cut_bottom(36.);
    ui.button(bottom.cut_right(96.), None, "Run", Kind::Primary, Act::RunCommand);
    bottom.cut_right(8.);
    ui.button(bottom.cut_right(88.), None, "Cancel", Kind::Normal, Act::Close);
    ui.text("Enter to run", bottom, 12., 400, ui.c.dim);
    for (r, (icon, title, id)) in
        a.cut_top(34.).columns(3, 7.).into_iter().zip([(g::FOLDER, "Files", "smooth:files"), (g::SPEED, "Task Manager", "smooth:tasks"), (g::SETTINGS, "Settings", "smooth:settings")])
    {
        ui.button(r, Some(icon), title, Kind::Normal, Act::Launch(id.into()));
    }
}

fn split(line: &str) -> (&str, &str) {
    let line = line.trim();
    if let Some(rest) = line.strip_prefix('"') {
        if let Some((program, args)) = rest.split_once('"') {
            return (program, args.trim_start());
        }
    }
    line.split_once(char::is_whitespace).map_or((line, ""), |(cmd, args)| (cmd, args.trim_start()))
}
pub fn launch(raw: &str, palette: Palette) {
    use windows::{core::HSTRING, Win32::System::Environment::ExpandEnvironmentStringsW};
    let mut buf = vec![0u16; 32768];
    let len = unsafe { ExpandEnvironmentStringsW(&HSTRING::from(raw), Some(&mut buf)) as usize };
    let line = if len > 0 && len <= buf.len() { String::from_utf16_lossy(&buf[..len - 1]) } else { raw.to_string() };
    if std::path::Path::new(&line).is_dir() && rust_explorer::open_bookmark(line.clone()).is_ok() {
        return;
    }
    let (cmd, args) = if std::path::Path::new(&line).exists() { (line.as_str(), "") } else { split(&line) };
    if args.is_empty() {
        let alias = match cmd.to_ascii_lowercase().as_str() {
            "explorer" | "files" => "smooth:files",
            "taskmgr" => "smooth:tasks",
            "settings" => "smooth:settings",
            _ => cmd,
        };
        if crate::tools::open(alias, palette) {
            return;
        }
    }
    if !cmd.is_empty() {
        util::run(cmd, args, false);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quoted_target_and_args() {
        assert_eq!(split(r#""C:\Program Files\test.exe"   "my file""#), (r"C:\Program Files\test.exe", r#""my file""#));
        assert_eq!(split("  notepad  a b "), ("notepad", "a b"));
        assert_eq!(split("ms-settings:display"), ("ms-settings:display", ""));
    }
}
