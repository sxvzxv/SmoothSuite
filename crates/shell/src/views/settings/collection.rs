use super::*;
pub(super) fn tools(l: &mut List) {
    let cfg = &l.ui.st.cfg;
    l.section("Phone and PC");
    if crate::parcel::active() {
        l.button("Smooth Transfer", "Waiting for your phone · link expires after five minutes", "Stop", Act::Extra(9));
    } else {
        l.choose(
            "Smooth Transfer",
            "Send or receive files over Wi-Fi · incoming files save to Downloads",
            &[("Send to phone".into(), false, Act::Extra(7)), ("Receive from phone".into(), false, Act::Extra(8))],
        );
    }
    l.section("Smooth Compressor");
    use crate::compressor::Job;
    l.choose("Compress to ZIP", "Lossless · checks every file", &[("File".into(), false, Act::Compress(Job::File)), ("Folder".into(), false, Act::Compress(Job::Folder))]);
    l.choose(
        "Compress video",
        "Smaller MP4 · lower limits reduce quality",
        &[("10 MB".into(), false, Act::Compress(Job::Video(10))), ("20 MB".into(), false, Act::Compress(Job::Video(20))), ("50 MB".into(), false, Act::Compress(Job::Video(50)))],
    );
    l.field("Custom video limit", "Maximum MP4 size in MB", Field::CompressionLimit, "1 – 10,000");
    l.button("Use custom limit", "Saves beside the original", "Choose video", Act::Compress(Job::Custom));
    l.button("Check ZIP integrity", "Test every entry without extracting files", "Verify ZIP", Act::Compress(Job::Check));
    l.section("Desktop and games");
    for (p, desc) in [
        (Page::Library, "Steam, Epic and your favorite apps"),
        (Page::Canvas, "Desktop cards, mini-games, cursor and screensaver"),
        (Page::Snap, "Arrange open windows in halves, quarters or thirds"),
        (Page::Timeline, "Find recent apps, files and clipboard entries"),
        (Page::Radar, "Network activity and app usage"),
        (Page::Clean, "Review duplicate files, old temp files and empty folders"),
    ] {
        l.button(page(p).1, desc, "Open", Act::Open(What::Settings(p)));
    }
    l.toggle("Smooth Switch", "Live Alt+Tab previews · type to filter windows", cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
    l.choose("Smooth Notes", "Floating Markdown scratchpad · autosaves locally", &[("Write".into(), false, Act::Extra(0)), ("Show file".into(), false, Act::Extra(10))]);
    l.section("Smooth Lens");
    l.choose(
        "Select text on screen",
        "Search and translation ask before sending text online",
        &[("Copy".into(), false, Act::Extra(4)), ("Search".into(), false, Act::Extra(5)), ("Translate".into(), false, Act::Extra(6))],
    );
    l.button("Identify a color", "Click a pixel to copy its value", "Pick", Act::ColorPicker);
}
pub(super) fn page_rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    let c = &cfg.suite;
    if p != Page::Canvas && l.filter.is_some() {
        l.button(page(p).1, "", "Open", Act::Open(What::Settings(p)));
        return;
    }
    match p {
        Page::Canvas => {
            l.section("Smooth Studio");
            l.pick("Layout", "Independent positions and sizes", picks!(c.canvas_layout,suite.canvas_layout;"Main"=>0,"Work"=>1,"Play"=>2));
            if c.canvas != 0 {
                l.button("Edit desktop", "Drag cards or corner grips · mint lines show alignment · Esc finishes", "Edit", Act::Extra(12));
            } else {
                l.note("Enable a widget below to start editing.");
            }
            l.toggle("Layout lock", "Prevent accidental moves outside the editor", c.canvas_lock, |c| c.suite.canvas_lock ^= true);
            l.toggle("Studio grid", "Align to a 16 px grid while editing · Shift bypasses snapping", c.canvas_grid, |c| c.suite.canvas_grid ^= true);
            l.button("Reset this layout", "Restore card positions and sizes in the selected layout", "Reset", Act::Extra(3));
            l.section("Desktop widgets");
            l.pick("Card size", "", picks!(c.canvas_size,suite.canvas_size;"Small"=>0,"Medium"=>1,"Large"=>2));
            l.toggle("Always show", "Keep widgets and Dynamic Island on exposed desktop space behind apps", c.keep_desktop, |c| c.suite.keep_desktop ^= true);
            l.toggle("Desktop glass", "Shared with Dynamic Island · change finish and opacity there", c.island_glass, |c| c.suite.island_glass ^= true);
            l.toggle("Snap widgets", "Align to nearby cards and desktop edges · hold Shift to bypass", c.canvas_snap, |c| c.suite.canvas_snap ^= true);
            for (n, (title, desc)) in [
                ("Day clock", "Time, date and progress through the day"),
                ("System pulse", "CPU, memory and network · click for Task Manager"),
                ("Now playing", "Previous, play or pause, and next track"),
                ("Up next", "Your first three tasks · click to write a note"),
                ("Lights Out", "Switch off every square by toggling its neighbors"),
                ("Pairs", "Find all eight matching pairs"),
                ("Slide Eight", "Slide the tiles into numerical order"),
                ("Drop Four", "Connect four against the computer"),
                ("Number Rush", "Race the clock from 1 to 16"),
                ("Snake", "Click toward a direction to turn · click the score to pause"),
                ("Gold Catch", "Move the paddle with your mouse · catch gold and avoid red"),
                ("Floating weekday", "Wide lettering directly on your wallpaper"),
                ("Power strip", "Lock, restart or shut down with confirmation"),
                ("Month calendar", "Monday first · today highlighted"),
                ("Stopwatch", "Keep time while using other apps"),
            ]
            .into_iter()
            .enumerate()
            {
                if n == 4 {
                    l.section("Mini-games");
                }
                if n == 11 {
                    l.section("Desktop essentials");
                }
                l.switch(title, desc, c.canvas & (1 << n) != 0, Act::Set(Rc::new(move |cfg| cfg.suite.canvas ^= 1 << n)));
            }
            if c.canvas & (1 << 11) != 0 || l.filter.is_some() {
                l.section("Floating weekday");
                l.toggle("Lock to screen center", "Keep the weekday centered and click through it in every layout", c.weekday_center, |c| c.suite.weekday_center ^= true);
                l.pick("Lettering", "", picks!(c.weekday_style,suite.weekday_style;"Open"=>0,"Solid"=>1));
                l.pick("Letter spacing", "", picks!(c.weekday_spacing,suite.weekday_spacing;"Compact"=>0,"Balanced"=>1,"Wide"=>2));
            }
            l.section("Widget designer");
            l.toggle("Custom dashboard", "Combine three live readouts into one card", c.canvas & 0x8000 != 0, |c| c.suite.canvas ^= 0x8000);
            if c.canvas & 0x8000 != 0 || l.filter.is_some() {
                l.pick("Accent", "", picks!(c.designer_color,suite.designer_color;"Mint"=>0,"Ice"=>1,"Coral"=>2,"Lilac"=>3));
                for (i, label) in ["Top", "Middle", "Bottom"].into_iter().enumerate() {
                    let options: Vec<_> = ["Clock", "CPU", "RAM", "Network", "Media", "Tasks", "Volume", "Battery"]
                        .into_iter()
                        .enumerate()
                        .map(|(n, name)| (name.to_string(), c.designer[i] == n as u8, Act::Set(Rc::new(move |cfg| cfg.suite.designer[i] = n as u8))))
                        .collect();
                    if l.filter.is_none() {
                        l.section(label);
                        l.choose("System", "", &options[..4]);
                        l.choose("Personal", "", &options[4..]);
                    }
                }
            }
            l.section("Smooth Cursor");
            l.pick("Pointer effect", "", picks!(c.pointer_fx,suite.pointer_fx;"Off"=>0,"Halo"=>1,"Trail"=>2));
            if c.pointer_fx != 0 {
                l.toggle("Show over apps", "Otherwise only on the desktop", c.pointer_apps, |c| c.suite.pointer_apps ^= true);
            }
            if c.pointer_apps || !c.pointer_profiles.is_empty() {
                l.section("App overrides");
                let mut apps = std::collections::BTreeSet::new();
                apps.extend(c.pointer_profiles.keys().cloned());
                apps.extend(st.wins.iter().filter(|w| w.pid != std::process::id() && !w.exe.is_empty()).map(|w| w.exe.to_lowercase()));
                for exe in apps {
                    let selected = c.pointer_profiles.get(&exe).copied().unwrap_or(3);
                    let action = |value: u8| {
                        let exe = exe.clone();
                        Act::Set(Rc::new(move |cfg| {
                            let profiles = &mut cfg.suite.pointer_profiles;
                            if value == 3 {
                                profiles.remove(&exe);
                            } else {
                                profiles.insert(exe.clone(), value);
                            }
                        }))
                    };
                    l.choose(
                        &smooth_platform::util::file_stem(&exe),
                        "",
                        &[
                            ("Default".into(), selected == 3, action(3)),
                            ("Off".into(), selected == 0, action(0)),
                            ("Halo".into(), selected == 1, action(1)),
                            ("Trail".into(), selected == 2, action(2)),
                        ],
                    );
                }
            }
            l.section("Smooth Boot");
            l.toggle("Welcome animation", "When SmoothSuite starts", c.intro, |c| c.suite.intro ^= true);
            l.button("Startup card", "", "Preview", Act::Extra(1));
            l.section("Smooth Lock");
            l.pick("Idle on desktop", "", picks!(c.rest_minutes,suite.rest_minutes;"Off"=>0,"2m"=>2,"5m"=>5,"15m"=>15));
            l.button("Ambient clock", "Screensaver only · use Win + L to lock Windows", "Preview", Act::Extra(2));
            l.section("Smooth Palette");
            l.toggle("Match suite colors", "Apply the main accent across the bar, panels and desktop cards", c.palette_sync, |c| c.suite.palette_sync ^= true);
            l.button(
                "Follow Windows accent",
                "Apply your Windows accent to supported SmoothSuite apps",
                "Sync",
                Act::Set(Rc::new(|c| {
                    c.look.accent = "windows".into();
                    c.suite.palette_sync = true;
                })),
            );
            l.button("Accent and materials", "Adjust the palette for all integrated tools", "Edit", Act::Open(What::Settings(Page::Look)));
        }
        Page::Library => {
            l.field("Find apps", "Search installed apps to add more", Field::LibraryQuery, "Game or app");
            let q = st.draft(Field::LibraryQuery).trim().to_lowercase();
            let mut entries = vec![];
            let mut listed = std::collections::HashSet::new();
            let pinned = c.library.iter().chain(c.dock_apps.iter()).map(|id| (id, st.app_name(id)));
            for (id, name) in pinned.chain(st.apps.iter().map(|a| (&a.id, a.name.clone()))) {
                if !listed.insert(id) {
                    continue;
                }
                let lower = name.to_lowercase();
                let game = id.starts_with("steam://rungameid/")
                    || id == "epic:Fortnite"
                    || ["minecraft", "epic games launcher", "oneclient", "steam", "xbox", "battle.net", "riot client"].iter().any(|n| lower.contains(n));
                if if q.is_empty() { game || c.library.contains(id) } else { lower.contains(&q) } {
                    entries.push((id.clone(), name));
                }
            }
            if entries.is_empty() {
                l.note("No matches. Search for an installed launcher or game.");
            }
            if !entries.is_empty() && q.is_empty() {
                l.section("Play");
            }
            for chunk in entries.chunks(3) {
                let row = l.a.cut_top(144.);
                if l.dry || !l.ui.p.sees(row) {
                    continue;
                }
                for (i, (id, name)) in chunk.iter().enumerate() {
                    let w = row.w / 3.;
                    let r = rect(row.x + i as f32 * w, row.y, w, 144.).inset(4., 4.);
                    l.ui.card(r);
                    let cover = rect(r.x + 6., r.y + 6., r.w - 12., r.h - 48.);
                    let art = id.strip_prefix("steam://rungameid/").and_then(|a| st.icon(&format!("library-art:{a}")));
                    let hover = st.library_hover.as_ref().filter(|(key, _, _)| key == id).map_or(0., |(_, at, on)| {
                        let v = (1. - at.elapsed().as_secs_f32() / 0.18).max(0.).powi(3);
                        if *on {
                            1. - v
                        } else {
                            v
                        }
                    });
                    if hover > 0. {
                        l.ui.p.stroke(r, 12., 1.5, l.ui.c.accent.alpha(hover * 0.85));
                    }
                    if let Some(b) = art {
                        l.ui.p.image(&b, cover.inset(-3. * hover, -1.5 * hover), 8., 1.);
                    } else {
                        let color = l.ui.c.accent;
                        l.ui.p.fill_gradient(cover, 8., &[(0., color.alpha(0.28)), (1., color.alpha(0.04))], true);
                        l.ui.picture(&IconRef::App(id.clone()), cover.center(54. + 7. * hover, 54. + 7. * hover));
                    }
                    l.ui.text(name, rect(r.x + 12., r.bottom() - 39., r.w - 55., 32.), 13., 600, l.ui.c.text);
                    let spot = l.ui.spot(r, name, 10., Act::App(id.clone()));
                    spot.tip = Some(format!("Launch {name}"));
                    let key = id.clone();
                    let pinned = c.library.contains(id);
                    l.ui.icon_button(
                        rect(r.right() - 38., r.bottom() - 39., 32., 32.),
                        if pinned { g::UNPIN } else { g::PIN },
                        "Favorite",
                        Act::Set(Rc::new(move |cfg| {
                            let v = &mut cfg.suite.library;
                            if v.contains(&key) {
                                v.retain(|id| id != &key)
                            } else {
                                v.push(key.clone())
                            }
                        })),
                    );
                }
            }
        }
        Page::Timeline => {
            l.field("Search activity", "Uses existing local history", Field::TimelineQuery, "App, file or text");
            let q = st.draft(Field::TimelineQuery).to_lowercase();
            let matches = |s: &str| s.to_lowercase().contains(&q);
            l.section("Apps · last seven days");
            let mut seen = std::collections::HashSet::new();
            for i in 0..7 {
                let day = st.today().add(-i);
                for (id, secs) in st.screen.top(day, 80) {
                    let name = st.app_name(&id);
                    if matches(&name) && seen.insert(id.clone()) {
                        l.button(&name, &format!("{}  ·  {} min", day.key(), (secs + 59) / 60), "Open", Act::App(id));
                    }
                }
            }
            if seen.is_empty() {
                l.note("No app activity recorded for this search.");
            }
            if cfg.search.recent {
                l.section("Recent files");
                for (name, path) in &st.recent {
                    if matches(name) || matches(path) {
                        l.button(name, "", "Open", Act::Url(path.clone()));
                    }
                }
            }
            if cfg.feeds.clipboard {
                l.section("Clipboard");
                for item in st.stash.items.iter().filter(|v| !matches!(v.kind, smooth_core::stash::StashKind::Code { .. })).filter(|v| matches(&super::super::clips::title(v))).take(60) {
                    l.button(&super::super::clips::title(item), &super::super::clips::about(item), "Copy", Act::StashCopy(item.id));
                }
            }
        }
        Page::Snap => {
            l.toggle("Magnetic edges", "Hold Shift when dragging to a side, corner or top third", c.snap_edges, |c| c.suite.snap_edges ^= true);
            l.section("Arrange windows");
            for win in st.wins.iter().filter(|w| !w.title.is_empty() && w.pid != std::process::id()) {
                let place = |n| Act::Arrange(win.hwnd, win.pid, n);
                l.choose(&win.title, "", &[("Left".into(), false, place(0)), ("Center".into(), false, place(2)), ("Right".into(), false, place(1))]);
                l.choose("Quarters", "", &[("↖".into(), false, place(3)), ("↗".into(), false, place(4)), ("↙".into(), false, place(5)), ("↘".into(), false, place(6))]);
                l.choose("Thirds", "", &[("1".into(), false, place(7)), ("2".into(), false, place(8)), ("3".into(), false, place(9))]);
            }
        }
        Page::Radar => {
            let speed = super::super::bar::speed;
            l.section(&format!("↓ {}   ·   ↑ {}", speed(st.stats.down), speed(st.stats.up)));
            let area = l.a.cut_top(112.).inset(0., 3.);
            if !l.dry {
                l.ui.card(area);
                let peak = st.traffic.iter().fold(1f32, |m, v| m.max(v.0).max(v.1));
                for up in [false, true] {
                    let values = st.traffic.iter().map(|p| if up { p.1 / peak } else { p.0 / peak }).collect::<Vec<_>>();
                    l.ui.p.chart(area.inset(14., 14.), &values, 1.8, if up { l.ui.c.good } else { l.ui.c.accent }, true);
                }
            }
            let data = crate::extras::RADAR.lock().unwrap();
            l.section("Current network · last 24 hours");
            if data.apps.is_empty() {
                l.button("No app totals reported", "Some Windows profiles restrict traffic history", "Data usage", Act::Url("ms-settings:datausage".into()));
            }
            for (app, rx, tx) in &data.apps {
                l.note(&format!("{app}     ↓ {}     ↑ {}", bytes(*rx), bytes(*tx)));
            }
            l.section("Open IPv4 connections");
            for (app, n) in &data.connections {
                l.note(&format!("{app}    ·    {n} established"));
            }
        }
        Page::Clean => {
            use crate::extras::*;
            l.button("Find duplicates", "Review matching files by size and content", "Scan drives", Act::Open(What::Settings(Page::Storage)));
            l.button(
                "Review old files",
                "Old temporary files and empty app folders · no automatic deletion",
                if SCANNING.load(std::sync::atomic::Ordering::Relaxed) { "Scanning" } else { "Scan" },
                Act::Extra(11),
            );
            l.button("Windows cleanup", "Review system files", "Open", Act::Url("ms-settings:storagesense".into()));
            for (path, reason) in REVIEW.lock().unwrap().iter() {
                l.button(std::path::Path::new(path).file_name().and_then(|s| s.to_str()).unwrap_or(path), reason, "Show", Act::Reveal(path.clone()));
            }
        }
        _ => {}
    }
}
