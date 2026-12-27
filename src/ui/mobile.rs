//! Responsive mobile portrait layout for YouTube Music Rust (Android & iOS).
//!
//! Styled directly after YouTube Music Premium: pitch obsidian `#030303`, elevated `#212121`
//! bars, signature YouTube Red `#FF0000` highlights, crisp `#FFFFFF` / `#AAAAAA` typography,
//! full safe-area inset handling, touch-friendly targets (>= 44pt), and smooth swipeable shelves.

use egui::{Align2, Color32, CornerRadius, Id, Order, Rect, Sense, Stroke, Ui, pos2, vec2};

use crate::shader::Frost;
use crate::theme::{self, icon};

use super::widgets::{self, icon_at, icon_button, named, play_pause_glyph};
use super::{Action, App, LibTab, Page};

pub(super) const TOP_H: f32 = 52.0;
pub(super) const MINI_H: f32 = 70.0;
pub(super) const NAV_H: f32 = 60.0;
pub(super) const NP_BAR_H: f32 = 114.0;
const DRAWER_W: f32 = 296.0;
const BREAKPOINT_W: f32 = 680.0;

// Official YouTube Music Premium dark surface tokens (WCAG AAA contrast).
const YT_BLACK: Color32 = Color32::from_rgb(3, 3, 3);
const YT_BAR: Color32 = Color32::from_rgb(24, 24, 24);
const YT_SURFACE: Color32 = Color32::from_rgb(33, 33, 33);
const YT_WHITE: Color32 = Color32::from_rgb(255, 255, 255);
const YT_TEXT_DIM: Color32 = Color32::from_rgb(170, 170, 170);
const YT_RED: Color32 = Color32::from_rgb(255, 0, 0);
const YT_BORDER: Color32 = Color32::from_rgba_premultiplied(255, 255, 255, 22);

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Insets {
    pub(super) top: f32,
    pub(super) bottom: f32,
    pub(super) left: f32,
    pub(super) right: f32,
    pub(super) ime_bottom: f32,
}

pub(super) fn active(screen: Rect) -> bool {
    cfg!(any(target_os = "android", target_os = "ios")) || screen.width() < BREAKPOINT_W
}

pub(super) fn insets() -> Insets {
    #[cfg(target_os = "android")]
    {
        let i = crate::android::insets();
        Insets { top: i.top, bottom: i.bottom, left: i.left, right: i.right, ime_bottom: i.ime_bottom }
    }
    #[cfg(target_os = "ios")]
    {
        let i = crate::ios::insets();
        Insets { top: i.top, bottom: i.bottom, left: i.left, right: i.right, ime_bottom: i.ime_bottom }
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    Insets::default()
}

fn drawer_open_id() -> Id {
    Id::unique("mobile-drawer-open")
}

fn search_open_id() -> Id {
    Id::unique("mobile-search-open")
}

fn search_focus_req_id() -> Id {
    Id::unique("mobile-search-focus-req")
}

fn paint_ytm_badge(ui: &mut Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let c = rect.center();
    let r = size * 0.48;
    ui.painter().circle_filled(c, r, YT_RED);
    ui.painter().circle_stroke(c, r * 0.68, Stroke::new((size * 0.065).max(1.2), YT_WHITE));
    let tri_r = r * 0.34;
    let ox = c.x + r * 0.05;
    let pts = vec![
        pos2(ox - tri_r * 0.62, c.y - tri_r * 0.86),
        pos2(ox - tri_r * 0.62, c.y + tri_r * 0.86),
        pos2(ox + tri_r * 1.02, c.y),
    ];
    ui.painter().add(egui::Shape::convex_polygon(pts, YT_WHITE, Stroke::NONE));
}

fn paint_brand(ui: &mut Ui, font_size: f32) {
    paint_ytm_badge(ui, font_size + 7.0);
    ui.add_space(4.0);
    ui.add(egui::Label::new(egui::RichText::new("Music").font(theme::bold(font_size + 1.0)).color(YT_WHITE)).truncate());
}

/// Smooth axis-locked horizontal touch scroller for mobile chip strips and carousels so
/// vertical page scrolling never gets hijacked while horizontal swipes glide with momentum.
pub(super) fn hscroll_strip(ui: &mut Ui, id_salt: impl std::hash::Hash + std::fmt::Debug, add: impl FnOnce(&mut Ui)) {
    use egui::scroll_area::{DragScroll, ScrollSource};
    let sid = Id::unique(("mobile-hstrip", id_salt));
    let state_id = ui.make_persistent_id(egui::IdSalt::new(sid));
    let size_id = sid.with("size");
    let coast_id = sid.with("coast");
    let anim_id = sid.with("anim");

    let current = egui::scroll_area::State::load(ui.ctx(), state_id).map_or(0.0, |s| s.clamped_offset().x);
    let last_size = ui.ctx().data(|d| d.get_temp::<(f32, f32)>(size_id));
    let drag = last_size.map_or(widgets::ShelfDrag::Idle, |(h, _)| {
        let rect = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), h));
        let resp = ui.interact(rect, sid.with("drag"), Sense::DRAG);
        widgets::shelf_drag(ui, &resp, sid.with("axis"))
    });

    let max_scroll = last_size.map_or(0.0, |(_, cw)| (cw - ui.available_width()).max(0.0));
    let mut held = None;
    let mut coast: Option<f32> = ui.ctx().data(|d| d.get_temp(coast_id));
    match drag {
        widgets::ShelfDrag::Move(dx) => {
            coast = None;
            ui.ctx().data_mut(|d| {
                d.remove::<f32>(coast_id);
            });
            held = Some((current - dx).clamp(0.0, max_scroll));
        }
        widgets::ShelfDrag::Coast(dx) => {
            let c = (current - dx).clamp(0.0, max_scroll);
            ui.ctx().animate_value_with_time(anim_id, current, 0.0);
            coast = Some(c);
            ui.ctx().data_mut(|d| d.insert_temp(coast_id, c));
        }
        widgets::ShelfDrag::Idle => {}
    }

    let mut area = egui::ScrollArea::horizontal()
        .id_salt(sid)
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .scroll_source(ScrollSource { drag: DragScroll::Never, ..ScrollSource::default() });
    if let Some(x) = held {
        area = area.horizontal_scroll_offset(x);
    } else if let Some(c) = coast {
        let v = ui.ctx().animate_value_with_time(anim_id, c, 0.32 * theme::speed());
        area = area.horizontal_scroll_offset(v);
        if (v - c).abs() < 0.5 {
            ui.ctx().data_mut(|d| {
                d.remove::<f32>(coast_id);
            });
        }
    }
    let out = area.show(ui, |ui| {
        ui.horizontal(add);
    });
    ui.ctx().data_mut(|d| {
        d.insert_temp(size_id, (out.content_size.y, out.content_size.x));
    });
}

pub(super) fn drawer_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(drawer_open_id())).unwrap_or(false)
}

pub(super) fn set_drawer_open(ctx: &egui::Context, open: bool) {
    ctx.data_mut(|d| d.insert_temp(drawer_open_id(), open));
}

pub(super) fn search_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(search_open_id())).unwrap_or(false)
}

pub(super) fn set_search_open(ctx: &egui::Context, open: bool) {
    let was = search_open(ctx);
    ctx.data_mut(|d| {
        d.insert_temp(search_open_id(), open);
        if open && !was {
            d.insert_temp(search_focus_req_id(), true);
        }
    });
    #[cfg(target_os = "android")]
    if !open && was {
        crate::android::hide_keyboard();
    }
    #[cfg(target_os = "ios")]
    if !open && was {
        crate::ios::hide_keyboard();
    }
}

/// Edge-to-edge YouTube Music top header bar extending cleanly behind status bar / Dynamic Island.
pub(super) fn top_bar(app: &mut App, ui: &mut Ui, ins: Insets) {
    let ctx = ui.ctx().clone();
    let full = ui.max_rect();
    let is_root = matches!(app.page, Page::Home | Page::Explore | Page::Library(_));
    let searching = search_open(&ctx);

    if crate::shader::glass_ready() {
        crate::shader::frost(
            ui.painter(),
            full,
            Frost { look: [16.0, 1.2, 1.0], radius: 0.0, opacity: 1.0, fade: 0.0 },
        );
    }
    ui.painter().rect_filled(full, 0.0, theme::with_alpha(YT_BLACK, 0.88));
    ui.painter().hline(full.x_range(), full.bottom() - 0.5, Stroke::new(1.0, YT_BORDER));

    let row = Rect::from_min_max(
        pos2(full.left() + 10.0 + ins.left, full.top() + ins.top),
        pos2(full.right() - 10.0 - ins.right, full.bottom()),
    );
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
    inner.spacing_mut().item_spacing.x = 4.0;

    if searching {
        if icon_button(&mut inner, icon::CHEVRON_LEFT, 20.0, crate::tr!("nav-back"), false).clicked() {
            set_search_open(&ctx, false);
        }
        let has_text = !app.search_text.is_empty();
        let clear_w = if has_text { 36.0 } else { 0.0 };
        let field_w = (inner.available_width() - 48.0 - clear_w).max(100.0);
        let edit = egui::TextEdit::singleline(&mut app.search_text)
            .id(Id::unique("mobile-search-input"))
            .hint_text(crate::tr!("nav-search-music"))
            .desired_width(field_w)
            .margin(vec2(10.0, 9.0));
        let resp = inner.add(edit);
        let need_focus = ctx.data(|d| d.get_temp::<bool>(search_focus_req_id())).unwrap_or(false);
        if need_focus {
            ctx.data_mut(|d| d.insert_temp(search_focus_req_id(), false));
            resp.request_focus();
        }
        #[cfg(target_os = "android")]
        if resp.clicked() && insets().ime_bottom < 40.0 {
            crate::android::show_keyboard();
        }
        #[cfg(target_os = "ios")]
        if resp.clicked() && insets().ime_bottom < 40.0 {
            crate::ios::show_keyboard();
        }
        if has_text && icon_button(&mut inner, icon::X, 16.0, crate::tr!("ui-close"), false).clicked() {
            app.search_text.clear();
            resp.request_focus();
        }
        let enter_pressed = inner.input(|i| i.key_pressed(egui::Key::Enter));
        let submit = (resp.has_focus() || resp.lost_focus()) && enter_pressed;
        let go_btn = icon_button(&mut inner, icon::SEARCH, 18.0, crate::tr!("nav-search-music"), false).clicked();
        if submit || go_btn {
            let q = app.search_text.trim().to_owned();
            if !q.is_empty() {
                if let Some(link) = crate::link::parse(&q) {
                    app.actions.push(Action::OpenLink(link, false));
                } else {
                    app.actions.push(Action::Go(Page::Search(q)));
                }
                set_search_open(&ctx, false);
            }
        }
        return;
    }

    if is_root {
        let menu_resp = named(
            inner.allocate_exact_size(vec2(44.0, 44.0), Sense::click()).1,
            crate::tr!("nav-menu"),
        );
        let r = menu_resp.rect;
        let c = if menu_resp.hovered() { YT_WHITE } else { YT_TEXT_DIM };
        for dy in [-6.0, 0.0, 6.0] {
            inner.painter().hline(r.center().x - 9.0..=r.center().x + 9.0, r.center().y + dy, Stroke::new(1.8, c));
        }
        if menu_resp.clicked() {
            set_drawer_open(&ctx, !drawer_open(&ctx));
        }
    } else if icon_button(&mut inner, icon::CHEVRON_LEFT, 20.0, crate::tr!("nav-back"), false).clicked() {
        app.nav_back(&ctx);
    }

    let show_queue = app.current().is_some() || app.queue_open;
    let right_reserve = if show_queue { 126.0 } else { 86.0 };
    let title_w = (inner.available_width() - right_reserve).max(80.0);
    inner.allocate_ui_with_layout(vec2(title_w, row.height()), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        match &app.page {
            Page::Home => paint_brand(ui, 16.5),
            Page::Explore => {
                ui.label(egui::RichText::new(crate::tr!("nav-explore")).font(theme::bold(18.0)).color(YT_WHITE));
            }
            Page::Library(LibTab::Downloads) => {
                ui.label(egui::RichText::new(crate::tr!("nav-downloads")).font(theme::bold(18.0)).color(YT_WHITE));
            }
            Page::Library(_) => {
                ui.label(egui::RichText::new(crate::tr!("nav-library")).font(theme::bold(18.0)).color(YT_WHITE));
            }
            Page::Jam => {
                ui.label(egui::RichText::new(crate::tr!("nav-listen-together")).font(theme::bold(18.0)).color(YT_WHITE));
            }
            Page::Transfer => {
                ui.label(egui::RichText::new(crate::tr!("nav-transfer")).font(theme::bold(18.0)).color(YT_WHITE));
            }
            Page::Settings => {
                ui.label(egui::RichText::new(crate::tr!("settings-title")).font(theme::bold(18.0)).color(YT_WHITE));
            }
            Page::Search(q) => {
                let text = q.clone();
                if ui
                    .add(egui::Label::new(egui::RichText::new(text).font(theme::semibold(16.0)).color(YT_WHITE)).truncate().sense(Sense::click()))
                    .clicked()
                {
                    set_search_open(&ctx, true);
                }
            }
            _ => paint_brand(ui, 16.0),
        }
    });

    inner.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        if icon_button(ui, icon::SETTINGS, 19.0, crate::tr!("settings-title"), app.settings_open).clicked() {
            app.settings_open = !app.settings_open;
        }
        if show_queue && icon_button(ui, icon::LIST_MUSIC, 19.0, crate::tr!("ui-queue"), app.queue_open).clicked() {
            app.queue_open = !app.queue_open;
        }
        if icon_button(ui, icon::SEARCH, 19.0, crate::tr!("nav-search-music"), false).clicked() {
            set_search_open(&ctx, true);
        }
    });
}

/// YouTube Music Premium mini player sitting cleanly above the bottom navigation bar.
pub(super) fn mini_player(app: &mut App, ui: &mut Ui, _now: f64) {
    let Some(track) = app.current().cloned() else { return };
    let ins = insets();
    let full = ui.max_rect();
    let card = Rect::from_min_max(
        pos2(full.left() + 8.0 + ins.left, full.top() + 2.0),
        pos2(full.right() - 8.0 - ins.right, full.bottom() - 6.0),
    );
    let playing = app.playing();
    let status = app.audio.status.clone();
    let total = status.duration().map(|d| d.as_secs_f32()).or(track.duration.map(|d| d as f32)).unwrap_or(0.0);
    let pos = status.position_smooth().as_secs_f32().clamp(0.0, total.max(0.0));
    let frac = if total > 0.0 { (pos / total).clamp(0.0, 1.0) } else { 0.0 };

    ui.painter().rect_filled(card, CornerRadius::same(10), YT_SURFACE);
    ui.painter().rect_stroke(card, CornerRadius::same(10), Stroke::new(1.0, YT_BORDER), egui::StrokeKind::Inside);

    // Signature YouTube Music thin progress line along the bottom of the mini player.
    let bar = Rect::from_min_max(pos2(card.left() + 8.0, card.bottom() - 2.5), pos2(card.right() - 8.0, card.bottom() - 0.5));
    ui.painter().rect_filled(bar, 1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 36));
    if frac > 0.0 {
        let filled = bar.with_max_x(egui::lerp(bar.x_range(), frac));
        ui.painter().rect_filled(filled, 1.0, YT_WHITE);
    }

    let tap = ui.interact(card.with_max_x(card.right() - 92.0), ui.scope_id().with("mobile-mini-np"), Sense::click());
    if tap.clicked() {
        app.actions.push(Action::OpenNowPlaying(true));
    }
    super::bar_swipe::swipe(app, ui.ctx(), card, "mobile-bar", None);

    let art_rect = Rect::from_min_size(pos2(card.left() + 8.0, card.center().y - 22.0), vec2(44.0, 44.0));
    if !crate::covers::hidden() {
        widgets::paint_song_cover_fill(ui, art_rect, &track, Color32::WHITE);
    } else {
        ui.painter().rect_filled(art_rect, CornerRadius::same(6), YT_BAR);
        icon_at(ui, art_rect.center(), icon::MUSIC, 18.0, YT_WHITE);
    }

    let text_left = art_rect.right() + 10.0;
    let text_right = card.right() - 96.0;
    let text_w = (text_right - text_left).max(40.0);
    let title_g = widgets::galley(ui, &track.title, theme::semibold(13.5), YT_WHITE, text_w);
    ui.painter().galley(pos2(text_left, card.center().y - 16.5), title_g, YT_WHITE);
    let artist = track.artist_line();
    let artist_g = widgets::galley(ui, &artist, theme::regular(11.5), YT_TEXT_DIM, text_w);
    ui.painter().galley(pos2(text_left, card.center().y + 1.5), artist_g, YT_TEXT_DIM);

    let play_rect = Rect::from_center_size(pos2(card.right() - 62.0, card.center().y), vec2(44.0, 44.0));
    let play_resp = named(ui.interact(play_rect, ui.scope_id().with("mobile-play"), Sense::click()), crate::tr!("settings-play-pause"));
    play_pause_glyph(ui, play_rect.center(), 10.5, YT_WHITE, playing);
    if play_resp.clicked() {
        app.actions.push(Action::TogglePlay);
    }

    let next_rect = Rect::from_center_size(pos2(card.right() - 22.0, card.center().y), vec2(44.0, 44.0));
    let next_resp = named(ui.interact(next_rect, ui.scope_id().with("mobile-next"), Sense::click()), crate::tr!("player-next-song"));
    icon_at(ui, next_rect.center(), icon::SKIP_FORWARD, 18.0, YT_WHITE);
    if next_resp.clicked() {
        app.next();
    }
}

/// Official YouTube Music Premium 4-tab bottom navigation bar: Home, Explore, Library, Downloads.
pub(super) fn bottom_nav(app: &mut App, ui: &mut Ui, ins: Insets) {
    let ctx = ui.ctx().clone();
    let full = ui.max_rect();
    ui.painter().rect_filled(full, 0.0, YT_BAR);
    ui.painter().hline(full.x_range(), full.top() + 0.5, Stroke::new(1.0, YT_BORDER));

    let in_downloads = matches!(app.page, Page::Library(LibTab::Downloads));
    let items = [
        (icon::HOUSE, crate::tr!("settings-home"), matches!(app.page, Page::Home | Page::ListenAgain(_)), 0u8),
        (icon::COMPASS, crate::tr!("nav-explore"), matches!(app.page, Page::Explore | Page::NewReleases | Page::Mood(_)), 1u8),
        (icon::LIBRARY, crate::tr!("nav-library"), matches!(app.page, Page::Library(_)) && !in_downloads, 2u8),
        (icon::DOWNLOAD, crate::tr!("nav-downloads"), in_downloads, 3u8),
    ];
    let left = full.left() + ins.left;
    let usable_w = (full.width() - ins.left - ins.right).max(160.0);
    let tab_w = usable_w / items.len() as f32;
    let tab_h = NAV_H.min((full.height() - ins.bottom).max(48.0));
    for (idx, (glyph, label, selected, id)) in items.into_iter().enumerate() {
        let r = Rect::from_min_size(pos2(left + tab_w * idx as f32, full.top()), vec2(tab_w, tab_h));
        let resp = named(ui.interact(r, ui.scope_id().with(("mobile-tab", id)), Sense::click()), label);
        let color = if selected { YT_WHITE } else { YT_TEXT_DIM };
        if selected {
            let pill = Rect::from_center_size(pos2(r.center().x, r.top() + 20.0), vec2(52.0, 28.0));
            ui.painter().rect_filled(pill, CornerRadius::same(14), Color32::from_rgba_unmultiplied(255, 255, 255, 20));
        }
        icon_at(ui, pos2(r.center().x, r.top() + 20.0), glyph, 19.0, color);
        ui.painter().text(pos2(r.center().x, r.top() + 44.5), Align2::CENTER_CENTER, label, theme::semibold(10.5), color);
        if resp.clicked() {
            set_drawer_open(&ctx, false);
            match id {
                0 => app.actions.push(Action::Go(Page::Home)),
                1 => app.actions.push(Action::Go(Page::Explore)),
                2 => app.actions.push(Action::Go(Page::Library(LibTab::Playlists))),
                _ => app.actions.push(Action::Go(Page::Library(LibTab::Downloads))),
            }
        }
    }
}

/// Clean dark backdrop for the mobile slide-over Queue sheet.
pub(super) fn paint_queue_backdrop(ui: &Ui, rect: Rect) {
    ui.painter().rect_filled(rect, CornerRadius::same(16), YT_BAR);
    ui.painter().rect_stroke(rect, CornerRadius::same(16), Stroke::new(1.0, YT_BORDER), egui::StrokeKind::Inside);
}

/// Slide-out navigation drawer styled after YouTube Music dark navigation.
pub(super) fn drawer(app: &mut App, ctx: &egui::Context, screen: Rect) {
    let open = drawer_open(ctx);
    let anim = theme::anim_bool(ctx, "mobile-drawer-anim", open, 0.20).clamp(0.0, 1.0);
    if anim <= 0.01 {
        return;
    }
    let ins = insets();
    let w = DRAWER_W.min(screen.width() * 0.84);
    let x = screen.left() - w * (1.0 - anim);
    let rect = Rect::from_min_size(pos2(x, screen.top()), vec2(w, screen.height()));

    let area = egui::Area::new(Id::unique("mobile-drawer-overlay"))
        .order(Order::Foreground)
        .constrain(false)
        .fixed_pos(screen.min);
    ctx.move_to_top(area.layer());
    area.show(ctx, |ui| {
        let scrim = ui.allocate_rect(screen, Sense::click());
        ui.painter().rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, (150.0 * anim) as u8));

        let _ = ui.interact(rect, ui.scope_id().with("drawer-body-catch"), Sense::click());
        ui.painter().rect_filled(rect, 0.0, Color32::from_rgb(15, 15, 15));
        ui.painter().vline(rect.right() - 0.5, rect.y_range(), Stroke::new(1.0, YT_BORDER));

        let content = Rect::from_min_max(
            pos2(rect.left() + 14.0 + ins.left, rect.top() + 14.0 + ins.top),
            pos2(rect.right() - 14.0, rect.bottom() - 14.0 - ins.bottom),
        );
        let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(content));
        inner.set_clip_rect(rect);

        inner.horizontal(|ui| {
            paint_brand(ui, 17.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(ui, icon::X, 18.0, crate::tr!("ui-close"), false).clicked() {
                    set_drawer_open(ctx, false);
                }
            });
        });
        inner.add_space(12.0);

        // Quick Sign-In / Account status card in drawer.
        if !app.logged_in {
            let (btn_r, btn_resp) = inner.allocate_exact_size(vec2(inner.available_width(), 40.0), Sense::click());
            let btn_resp = named(btn_resp, crate::tr!("settings-sign-in"));
            inner.painter().rect_filled(btn_r, CornerRadius::same(20), YT_WHITE);
            inner.painter().text(btn_r.center(), Align2::CENTER_CENTER, crate::tr!("settings-sign-in"), theme::semibold(13.5), YT_BLACK);
            if btn_resp.clicked() {
                set_drawer_open(ctx, false);
                app.start_sign_in(ctx);
            }
            inner.add_space(12.0);
        }

        if app.sponsorblock {
            let badge_rect = inner.allocate_exact_size(vec2(inner.available_width(), 30.0), Sense::hover()).0;
            inner.painter().rect_filled(badge_rect, CornerRadius::same(8), Color32::from_rgba_unmultiplied(255, 0, 0, 26));
            inner.painter().rect_stroke(badge_rect, CornerRadius::same(8), Stroke::new(0.8, Color32::from_rgba_unmultiplied(255, 0, 0, 72)), egui::StrokeKind::Inside);
            icon_at(&inner, pos2(badge_rect.left() + 14.0, badge_rect.center().y), icon::CHECK, 13.5, YT_WHITE);
            inner.painter().text(
                pos2(badge_rect.left() + 30.0, badge_rect.center().y),
                Align2::LEFT_CENTER,
                crate::tr!("nav-ad-free-badge"),
                theme::semibold(11.5),
                YT_WHITE,
            );
            inner.add_space(10.0);
        }

        let entries = [
            (icon::HOUSE, crate::tr!("settings-home"), Page::Home),
            (icon::COMPASS, crate::tr!("nav-explore"), Page::Explore),
            (icon::LIBRARY, crate::tr!("nav-playlists"), Page::Library(LibTab::Playlists)),
            (icon::DISC_3, crate::tr!("nav-albums"), Page::Library(LibTab::Albums)),
            (icon::HEART, crate::tr!("nav-liked-songs"), Page::Library(LibTab::Songs)),
            (icon::DOWNLOAD, crate::tr!("nav-downloads"), Page::Library(LibTab::Downloads)),
            (icon::HISTORY, crate::tr!("nav-history"), Page::Library(LibTab::History)),
            (icon::UPLOAD, crate::tr!("nav-uploads"), Page::Library(LibTab::Uploads)),
            (icon::USERS, crate::tr!("nav-listen-together"), Page::Jam),
            (icon::SETTINGS, crate::tr!("settings-title"), Page::Settings),
        ];
        egui::ScrollArea::vertical().show(&mut inner, |ui| {
            for (i, (glyph, label, page)) in entries.into_iter().enumerate() {
                let selected = app.page == page && (page == Page::Settings || !app.settings_open);
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
                let resp = named(resp, label);
                if selected {
                    ui.painter().rect_filled(r, CornerRadius::same(10), YT_SURFACE);
                } else if resp.hovered() {
                    ui.painter().rect_filled(r, CornerRadius::same(10), Color32::from_rgba_unmultiplied(255, 255, 255, 14));
                }
                let color = if selected { YT_WHITE } else { YT_TEXT_DIM };
                icon_at(ui, pos2(r.left() + 18.0, r.center().y), glyph, 18.0, color);
                ui.painter().text(pos2(r.left() + 48.0, r.center().y), Align2::LEFT_CENTER, label, theme::semibold(14.0), color);
                if resp.clicked() {
                    set_drawer_open(ctx, false);
                    if page == Page::Settings {
                        app.settings_open = true;
                    } else {
                        app.actions.push(Action::Go(page));
                    }
                }
                if i == 1 || i == 7 {
                    ui.add_space(5.0);
                    ui.painter().hline(r.x_range().min + 8.0..=r.x_range().max - 8.0, ui.cursor().top(), Stroke::new(1.0, YT_BORDER));
                    ui.add_space(5.0);
                }
            }
        });

        if scrim.clicked() && !rect.contains(scrim.interact_pointer_pos().unwrap_or(rect.center())) {
            set_drawer_open(ctx, false);
        }
    });
}

/// Touch-friendly YouTube Music Premium transport dock over Now Playing on mobile.
pub(super) fn np_transport(app: &mut App, ctx: &egui::Context, screen: Rect, ins: Insets, np: f32) {
    let Some(track) = app.current().cloned() else { return };
    let bar_h = NP_BAR_H + ins.bottom;
    let y = screen.bottom() - bar_h + screen.height() * (1.0 - np);
    let rect = Rect::from_min_size(pos2(screen.left(), y), vec2(screen.width(), bar_h));
    let playing = app.playing();
    let status = app.audio.status.clone();
    let total = status.duration().map(|d| d.as_secs_f32()).or(track.duration.map(|d| d as f32)).unwrap_or(0.0);
    let pos = status.position_smooth().as_secs_f32().clamp(0.0, total.max(0.0));
    let frac = if total > 0.0 { (pos / total).clamp(0.0, 1.0) } else { 0.0 };

    let area = egui::Area::new(Id::unique("mobile-np-transport"))
        .order(Order::Middle)
        .constrain(false)
        .fixed_pos(rect.min);
    ctx.move_to_top(area.layer());
    area.show(ctx, |ui| {
        ui.set_clip_rect(screen);
        let _ = ui.allocate_rect(rect, Sense::click());
        let dock = Rect::from_min_max(
            pos2(rect.left() + 12.0 + ins.left, rect.top() + 2.0),
            pos2(rect.right() - 12.0 - ins.right, rect.bottom() - ins.bottom - 4.0),
        );
        ui.painter().rect_filled(dock, CornerRadius::same(18), theme::with_alpha(YT_BAR, 0.86));
        ui.painter().rect_stroke(dock, CornerRadius::same(18), Stroke::new(1.0, YT_BORDER), egui::StrokeKind::Inside);

        let content = dock.shrink2(vec2(14.0, 8.0));

        // Crisp white/red YouTube Music scrubber bar with elapsed and remaining timestamps.
        let seek_y = content.top() + 10.0;
        let track_rect = Rect::from_min_max(pos2(content.left(), seek_y - 2.0), pos2(content.right(), seek_y + 2.0));
        let seek_hit = track_rect.expand2(vec2(0.0, 14.0));
        let seek_resp = named(ui.interact(seek_hit, ui.scope_id().with("mobile-np-seek"), Sense::click_and_drag()), crate::tr!("ui-seek"));
        ui.painter().rect_filled(track_rect, 2.0, Color32::from_rgba_unmultiplied(255, 255, 255, 56));
        if frac > 0.0 {
            let filled = track_rect.with_max_x(egui::lerp(track_rect.x_range(), frac));
            ui.painter().rect_filled(filled, 2.0, YT_WHITE);
            ui.painter().circle_filled(pos2(filled.right(), seek_y), 6.5, YT_WHITE);
        }
        if (seek_resp.clicked() || seek_resp.drag_stopped())
            && total > 0.0
            && let Some(p) = seek_resp.interact_pointer_pos()
        {
            let target = ((p.x - track_rect.left()) / track_rect.width().max(1.0)).clamp(0.0, 1.0) * total;
            app.actions.push(Action::Seek(target));
        }

        let time_font = theme::semibold(11.0);
        widgets::time_at(ui, pos2(content.left(), seek_y + 16.0), Align2::LEFT_CENTER, &super::fmt_time(pos as u32), time_font.clone(), YT_TEXT_DIM);
        widgets::time_at(ui, pos2(content.right(), seek_y + 16.0), Align2::RIGHT_CENTER, &super::fmt_end(pos, total, app.time_left), time_font, YT_TEXT_DIM);

        let cy = content.bottom() - 26.0;
        let cx = content.center().x;
        let span = (content.width() * 0.42).min(148.0);
        let inner = span * 0.52;

        let shuf_r = Rect::from_center_size(pos2(cx - span, cy), vec2(44.0, 44.0));
        let shuf_on = app.queue.shuffled();
        let shuf_resp = named(ui.interact(shuf_r, ui.scope_id().with("mnp-shuf"), Sense::click()), crate::tr!("ui-shuffle"));
        icon_at(ui, shuf_r.center(), icon::SHUFFLE, 19.0, if shuf_on { YT_WHITE } else { YT_TEXT_DIM });
        if shuf_resp.clicked() {
            app.toggle_shuffle();
        }

        let prev_r = Rect::from_center_size(pos2(cx - inner, cy), vec2(46.0, 46.0));
        let prev_resp = named(ui.interact(prev_r, ui.scope_id().with("mnp-prev"), Sense::click()), crate::tr!("ui-previous"));
        icon_at(ui, prev_r.center(), icon::SKIP_BACK, 23.0, YT_WHITE);
        if prev_resp.clicked() {
            app.prev();
        }

        let play_r = Rect::from_center_size(pos2(cx, cy), vec2(56.0, 56.0));
        let play_resp = named(ui.interact(play_r, ui.scope_id().with("mnp-play"), Sense::click()), if playing { crate::tr!("ui-pause") } else { crate::tr!("ui-play") });
        ui.painter().circle_filled(play_r.center(), 27.0, YT_WHITE);
        play_pause_glyph(ui, play_r.center(), 11.5, YT_BLACK, playing);
        if play_resp.clicked() {
            app.actions.push(Action::TogglePlay);
        }

        let next_r = Rect::from_center_size(pos2(cx + inner, cy), vec2(46.0, 46.0));
        let next_resp = named(ui.interact(next_r, ui.scope_id().with("mnp-next"), Sense::click()), crate::tr!("ui-next"));
        icon_at(ui, next_r.center(), icon::SKIP_FORWARD, 23.0, YT_WHITE);
        if next_resp.clicked() {
            app.next();
        }

        let (rep_icon, rep_on) = match app.queue.repeat {
            super::Repeat::Off => (icon::REPEAT, false),
            super::Repeat::All => (icon::REPEAT, true),
            super::Repeat::One => (icon::REPEAT_1, true),
        };
        let rep_r = Rect::from_center_size(pos2(cx + span, cy), vec2(44.0, 44.0));
        let rep_resp = named(ui.interact(rep_r, ui.scope_id().with("mnp-rep"), Sense::click()), crate::tr!("ui-repeat"));
        icon_at(ui, rep_r.center(), rep_icon, 19.0, if rep_on { YT_WHITE } else { YT_TEXT_DIM });
        if rep_resp.clicked() {
            app.queue.repeat = app.queue.repeat.next();
        }
    });
}
