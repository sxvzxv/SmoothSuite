//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{BarSection, Edge, Island};
use smooth_core::layout::{fit_apps, grow, row, Item, Placed};
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

pub const GAP: f32 = 8.0;
pub const MARGIN: f32 = 8.0;
/// The strip kept free for the bar.
pub fn strip(st: &State) -> f32 {
    st.cfg.bar.height + MARGIN * 2.0 - 4.0
}

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    if st.cfg.bar.edge.upright() {
        return upright(st, sh, ctx);
    }
    use smooth_core::config::MediaDock;
    let left = st.docked_player(MediaDock::Left);
    let right = st.docked_player(MediaDock::Right);
    let replace_pill = (left || right) && st.pill() == crate::state::Pill::Media;
    let wisp = st.cfg.bar.wisp;
    let gap = if wisp { 0.0 } else { GAP };
    let dock = (!wisp || st.cfg.bar.apps_section != BarSection::Middle) && (st.cfg.bar.status_right || right);
    let wisp_order = [Island::Apps, Island::Pill, Island::Status];
    let order: &[Island] = if wisp { &wisp_order } else { &st.cfg.bar.order };
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    // Keep the user's position in the order even when all favourite apps are closed.
    items.retain(|i| i.kind != Island::Media && !(replace_pill && i.kind == Island::Pill) && i.kind != Island::ShowDesktop && (i.kind != Island::Tray || (!dock && i.w > 0.0)));
    // Keep the player on its own surface so the screenshot can animate independently.
    if left {
        items.push(Item { kind: Island::Media, w: bar::size(st, sh, *ctx, Island::Media).0 });
    }
    if wisp && st.pill() == crate::state::Pill::Idle {
        items.retain(|i| i.kind != Island::Pill || grown.is_some_and(|g| g.0 == Island::Pill));
    }
    // The apps take what the others leave.
    let n = st.tasks_on(ctx.monitor).len();
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + gap).sum();
        let (least, room) = (bar::apps_padding(st, *ctx) + bar::SLOT, ctx.w - MARGIN * 2.0 - others);
        ctx.apps = fit_apps(n, bar::SLOT, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    let status = if dock { items.iter().position(|i| i.kind == Island::Status).map(|index| items.remove(index)) } else { None };
    let player = if left { items.iter().position(|i| i.kind == Island::Media).map(|index| items.remove(index)) } else { None };
    let mut placed = row(&items, ctx.w, gap);
    let bar = &st.cfg.bar;
    let groups = bar.apps_section != BarSection::Middle || (!wisp && !bar.island_sections.is_empty());
    if groups {
        if let Some(player) = player {
            items.insert(0, player);
        }
        if let Some(status) = status {
            items.push(status);
        }
        placed = sections(&items, ctx.w, GAP, |i| section(bar, i, dock));
    } else if let Some(player) = player {
        let shift = placed.first().map_or(0.0, |p| (MARGIN + player.w + GAP - p.x).max(0.0));
        for p in &mut placed {
            p.x += shift;
        }
        placed.insert(0, Placed { kind: Island::Media, x: MARGIN, w: player.w });
    }
    if let Some(status) = status.filter(|_| !groups) {
        let x = (ctx.w - MARGIN - status.w).floor();
        // Preserve true centering until the app row would touch the right group.
        let shift = placed.last().map_or(0.0, |p| (p.x + p.w + GAP - x).max(0.0));
        for p in &mut placed {
            p.x -= shift;
        }
        placed.push(Placed { kind: Island::Status, x, w: status.w });
    }
    if let Some((i, s)) = grown {
        // A panel stays over its island, and one from the side opens away from the pill.
        let at = order.iter().position(|o| *o == i).unwrap_or(mid);
        let hold = if section(bar, i, dock) == BarSection::Trailing {
            1.0
        } else if section(bar, i, dock) == BarSection::Leading {
            0.0
        } else {
            match at.cmp(&mid) {
                Ordering::Less => 1.0,
                Ordering::Equal => 0.5,
                Ordering::Greater => 0.0,
            }
        };
        placed = grow(&placed, i, s.0, hold, ctx.w, gap, MARGIN);
    }
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let line = if bottom { ctx.h - MARGIN - st.cfg.bar.height / 2.0 } else { MARGIN + st.cfg.bar.height / 2.0 };
    let place = |p: Placed<Island>| {
        let rest = st.cfg.bar.height;
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ if p.kind == Island::Pill => bar::pill_height(st),
            _ => st.cfg.bar.height,
        };
        // Panels grow away from the edge.
        (p.kind, rect(p.x, if bottom { line + rest / 2.0 - h } else { line - rest / 2.0 }, p.w, h))
    };
    placed.into_iter().map(place).collect()
}

fn upright(st: &State, sh: &Shared, ctx: &mut Ctx) -> Vec<(Island, Rect)> {
    let bar = &st.cfg.bar;
    let limit = (ctx.h - 2.0 * MARGIN).max(0.0);
    let mut items: Vec<_> = bar
        .order
        .iter()
        .copied()
        .filter(|i| !matches!(i, Island::Media | Island::ShowDesktop))
        .map(|kind| Item { kind, w: super::views::bar::size(st, sh, *ctx, kind).1 })
        .filter(|i| i.w > 0.0)
        .collect();
    let fixed: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + GAP).sum();
    ctx.apps = fit_apps(st.tasks_on(ctx.monitor).len(), bar::SLOT, bar::SLOT + 10.0, limit - fixed);
    if let Some(apps) = items.iter_mut().find(|i| i.kind == Island::Apps) {
        apps.w = super::views::bar::size(st, sh, *ctx, Island::Apps).1;
    }
    while items.iter().map(|i| i.w + GAP).sum::<f32>() > limit + GAP {
        let Some(at) = items.iter().rposition(|i| !i.kind.fixed()) else { break };
        items.remove(at);
    }
    let x = if bar.edge == Edge::Left { MARGIN } else { ctx.w - MARGIN - bar.height };
    sections(&items, ctx.h, GAP, |i| section(bar, i, bar.status_right)).into_iter().map(|i| (i.kind, rect(x, i.x, bar.height, i.w))).collect()
}

fn section(bar: &smooth_core::config::Bar, island: Island, dock_status: bool) -> BarSection {
    match island {
        Island::Apps => bar.apps_section,
        Island::Media => BarSection::Leading,
        Island::Status if dock_status => BarSection::Trailing,
        _ if !bar.wisp || bar.edge.upright() => bar.island_sections.get(&island).copied().unwrap_or_default(),
        _ => BarSection::Middle,
    }
}

fn sections(items: &[Item<Island>], length: f32, gap: f32, group: impl Fn(Island) -> BarSection) -> Vec<Placed<Island>> {
    let span = |wanted| items.iter().filter(|i| group(i.kind) == wanted).map(|i| i.w + gap).sum::<f32>();
    let leading = span(BarSection::Leading);
    let trailing = span(BarSection::Trailing);
    let middle = (span(BarSection::Middle) - gap).max(0.0);
    let start = MARGIN + leading;
    let end = (length - MARGIN - trailing - middle).max(start);
    let positions = [(BarSection::Leading, MARGIN), (BarSection::Middle, ((length - middle) / 2.0).round().clamp(start, end)), (BarSection::Trailing, length - MARGIN - (trailing - gap).max(0.0))];
    let mut placed = Vec::with_capacity(items.len());
    for (section, mut x) in positions {
        for item in items.iter().filter(|i| group(i.kind) == section) {
            placed.push(Placed { kind: item.kind, x, w: item.w });
            x += item.w + gap;
        }
    }
    placed
}

fn beside(st: &State, ctx: Ctx, from: Rect, size: (f32, f32), gap: f32) -> Rect {
    let inset = MARGIN + st.cfg.bar.height + gap;
    let w = size.0.min((ctx.w - inset - MARGIN).max(1.0));
    let h = size.1.min((ctx.h - 2.0 * MARGIN).max(1.0));
    let x = if st.cfg.bar.edge == Edge::Left { inset } else { ctx.w - inset - w };
    let y = (from.cy() - h / 2.0).clamp(MARGIN, (ctx.h - h - MARGIN).max(MARGIN));
    rect(x, y, w, h)
}

/// Keep the whole row clear.
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let gap = if st.cfg.bar.magnify { 16.0 } else { 10.0 };
    if st.cfg.bar.edge.upright() {
        return beside(st, ctx, from, size, gap);
    }
    let inset = MARGIN + bar::pill_height(st) + gap;
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let h = size.1.min((ctx.h - inset - MARGIN).max(1.0));
    let x = (from.cx() - w / 2.0).clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
    let y = if st.cfg.bar.edge == Edge::Bottom { ctx.h - inset - h } else { inset };
    rect(x, y, w, h)
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    if st.cfg.bar.edge.upright() {
        return beside(st, ctx, from, s, gap);
    }
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let bottom = ctx.h - MARGIN - st.cfg.bar.height;
    let y = if st.cfg.bar.edge == Edge::Bottom { from.y.min(bottom + 3.0) - gap - s.1 } else { from.bottom().max(MARGIN + st.cfg.bar.height - 3.0) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let on_side = match st.cfg.bar.edge {
        Edge::Left => x < strip(st),
        Edge::Right => x > ctx.w - strip(st),
        _ => false,
    };
    if on_side {
        return beside(st, ctx, rect(x, y, 0.0, 0.0), s, 4.0);
    }
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    if if bottom { y > ctx.h - strip(st) } else { y < strip(st) } {
        return above(st, ctx, rect(x, if bottom { ctx.h - strip(st) } else { strip(st) }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        (Ctx { apps: 0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn wisp_and_smooth_notifications_fit_the_reserved_strip() {
        use crate::state::{To, Toast};
        let sh = shared();
        for width in [800., 1366., 1920.] {
            let (mut ctx, mut st) = screen(width, 900.);
            st.toast = Some(Toast {
                note: smooth_platform::notify::Note { id: 1, app: "Smooth".into(), aumid: String::new(), title: "Copied".into(), body: String::new(), at: 0, face: None, link: None },
                until: std::time::Instant::now() + std::time::Duration::from_secs(60),
                to: To::Sender,
            });
            for wisp in [false, true] {
                st.cfg.bar.wisp = wisp;
                for height in [34., 39., 64.] {
                    st.cfg.bar.height = height;
                    let places = islands(&st, &sh, &mut ctx, None);
                    let p = places.iter().find(|p| p.0 == Island::Pill).unwrap().1;
                    assert_eq!(p.h, height);
                    assert!(p.w < 150. && p.y >= ctx.h - strip(&st));
                    if wisp {
                        assert_eq!(places.len(), 3);
                        assert!(places.windows(2).all(|p| p[0].1.right() == p[1].1.x));
                        assert!(places[0].1.x >= 0. && places[2].1.right() <= width);
                    }
                }
            }
        }
    }

    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.status_right = false;
        let original = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx, None);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.cfg.bar.status_right = true;
        let docked = islands(&st, &sh, &mut ctx, None);
        assert!(!docked.iter().any(|(i, _)| *i == Island::Tray));
        let status_width = |v: &[(Island, Rect)]| v.iter().find(|(i, _)| *i == Island::Status).unwrap().1.w;
        assert!(status_width(&docked) > status_width(&original));
        st.cfg.bar.status_right = false;
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx, None), shown);
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
    }

    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                                _ => unreachable!(),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - MARGIN - st.cfg.bar.height - 10.0);
        }
    }
    #[test]
    fn side_bar_reserves_sections_and_keeps_panels_in_bounds() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1280.0, 720.0);
        st.cfg.bar.apps_section = BarSection::Leading;
        st.cfg.bar.status_right = true;
        for edge in [Edge::Left, Edge::Right] {
            st.cfg.bar.edge = edge;
            let bars = islands(&st, &sh, &mut ctx, None);
            assert_eq!(bars.first().unwrap().0, Island::Apps);
            assert_eq!(bars.last().unwrap().0, Island::Status);
            assert!(bars.windows(2).all(|p| p[0].1.bottom() <= p[1].1.y));
            for (_, r) in bars {
                assert_eq!(r.w, st.cfg.bar.height);
                let panel = popover(&st, ctx, r, (640.0, 760.0));
                assert!(panel.y >= MARGIN && panel.bottom() <= ctx.h - MARGIN);
                assert!(if edge == Edge::Left { panel.x > r.right() } else { panel.right() < r.x });
            }
        }
    }
    #[test]
    fn media_docks_and_returns_when_playback_ends() {
        use smooth_core::config::MediaDock;
        let sh = shared();
        let (mut ctx, mut st) = screen(1366.0, 768.0);
        st.track = Some(smooth_platform::media::Track {
            app: "Spotify".into(),
            title: "Long track name ".repeat(16),
            artist: "Artist".into(),
            cover: None,
            playing: true,
            position: 1.0,
            duration: 250.0,
            at: std::time::Instant::now(),
            can_next: true,
            can_prev: true,
            can_seek: true,
            sources: 1,
        });
        let normal = islands(&st, &sh, &mut ctx, None);
        assert_eq!(normal[0].0, Island::Media);
        assert_eq!(normal[0].1.x, MARGIN);
        let width = normal.last().unwrap().1.w;
        st.cfg.bar.media_dock = MediaDock::Center;
        assert!(islands(&st, &sh, &mut ctx, None).iter().any(|(i, r)| *i == Island::Pill && r.x > MARGIN));
        st.cfg.bar.media_dock = MediaDock::Right;
        let joined = islands(&st, &sh, &mut ctx, None);
        assert!(!joined.iter().any(|(i, _)| *i == Island::Pill));
        assert!(joined.last().unwrap().1.w > width);
        assert_eq!(joined.last().unwrap().1.right(), ctx.w - MARGIN);
        st.shot = Some(crate::state::Shot { id: 1, until: std::time::Instant::now() + std::time::Duration::from_secs(5), away: true });
        for away in [true, false] {
            st.shot.as_mut().unwrap().away = away;
            for side in [MediaDock::Left, MediaDock::Right] {
                st.cfg.bar.media_dock = side;
                let v = islands(&st, &sh, &mut ctx, None);
                assert!(v.iter().any(|(i, _)| *i == Island::Pill));
                if side == MediaDock::Left {
                    assert_eq!(v[0], normal[0]);
                } else {
                    assert_eq!(v.last(), joined.last());
                }
            }
        }
        st.shot = None;
        st.track = None;
        assert!(islands(&st, &sh, &mut ctx, None).iter().any(|(i, _)| *i == Island::Pill));
    }

    #[test]
    fn right_group_shares_height_and_never_overlaps_apps() {
        let sh = shared();
        for w in [880.0, 1366.0, 1920.0] {
            let (mut ctx, mut st) = screen(w, 864.0);
            st.cfg.bar.order.push(Island::ShowDesktop);
            for height in [34.0, 40.0, 64.0] {
                st.cfg.bar.height = height;
                let v = islands(&st, &sh, &mut ctx, None);
                assert_eq!(v.last().unwrap().1.right(), w - MARGIN);
                assert_eq!(v.last().unwrap().0, Island::Status);
                assert!(v.iter().all(|(i, r)| *i != Island::ShowDesktop && r.h == height));
                assert!(v.windows(2).all(|p| p[0].1.right() + GAP <= p[1].1.x));
                let width = v.last().unwrap().1.w;
                st.cfg.bar.desktop_button = false;
                assert!(islands(&st, &sh, &mut ctx, None).last().unwrap().1.w < width);
                st.cfg.bar.desktop_button = true;
            }
        }
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        st.cfg.bar.status_right = false;
        st.cfg.bar.order = Island::ALL.iter().copied().filter(|i| *i != Island::ShowDesktop).collect();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
