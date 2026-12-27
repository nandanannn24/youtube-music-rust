//! UI for user-created Local Albums & Playlists (works offline & without Google sign-in).

use egui::{Align2, Color32, CornerRadius, Rect, RichText, Sense, Stroke, Ui, Vec2, pos2, vec2};

use crate::local_collections::CollectionKind;
use crate::model::Track;
use crate::theme::{self, icon};

use super::pages::Rows;
use super::widgets::{self, icon_at, pill};
use super::{Action, App};

fn fmt_duration(total_secs: u32) -> String {
    let h = total_secs / 3600;
    let m = (total_secs % 3600) / 60;
    let s = total_secs % 60;
    if h > 0 {
        format!("{h} hr {m} min")
    } else if m > 0 {
        format!("{m} min {s:02} sec")
    } else {
        format!("{s} sec")
    }
}

/// Renders either the opened Local Album/Playlist detail page (returning `true` to take over
/// the Downloads view) or the compact "My Albums & Playlists" shelf above downloaded tracks.
pub(super) fn draw_in_downloads(app: &mut App, ui: &mut Ui, rows: &Rows) -> bool {
    if let Some(id) = app.active_local_collection.clone() {
        if app.local_collections.get(&id).is_some() {
            draw_detail(app, ui, rows, &id);
            return true;
        }
        app.active_local_collection = None;
    }

    draw_shelf(app, ui, true);
    false
}

/// Renders the "My Albums & Playlists" shelf (also shown on Library › Albums / Playlists when
/// signed out so users can organize and save music without hitting a login wall).
pub(super) fn draw_shelf(app: &mut App, ui: &mut Ui, show_divider: bool) {
    let collections: Vec<_> = app.local_collections.all().to_vec();
    ui.horizontal(|ui| {
        ui.label(RichText::new("My Albums & Playlists").font(theme::bold(18.0)).color(theme::text()));
        ui.add_space(10.0);
        if pill(ui, "New album / playlist", Some(icon::LIST_PLUS), false).clicked() {
            app.actions.push(Action::SaveLocal(Vec::new()));
        }
    });
    ui.add_space(8.0);
    if collections.is_empty() {
        ui.label(
            RichText::new("Create custom albums or playlists and save any song offline — works with or without signing in.")
                .font(theme::regular(13.0))
                .color(theme::text_dim()),
        );
    } else {
        let gap = 12.0;
        let room = ui.available_width();
        let cols = (((room + gap) / (240.0 + gap)).floor() as usize).max(1);
        let card_w = ((room - gap * (cols - 1) as f32) / cols as f32).min(300.0).floor().max(160.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(gap, 10.0);
            for col in &collections {
                ui.push_id(&col.id, |ui| {
                    let (rect, resp) = ui.allocate_exact_size(vec2(card_w, 68.0), Sense::click());
                    let resp = widgets::named(resp, &col.title).on_hover_cursor(egui::CursorIcon::PointingHand);
                    let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.14);
                    ui.painter().rect_filled(rect, CornerRadius::same(10), theme::glass(0.06 + 0.06 * h));
                    ui.painter().rect_stroke(
                        rect,
                        CornerRadius::same(10),
                        Stroke::new(1.0, theme::glass(0.10 + 0.08 * h)),
                        egui::StrokeKind::Inside,
                    );

                    let art = Rect::from_center_size(pos2(rect.left() + 34.0, rect.center().y), Vec2::splat(52.0));
                    if !col.thumbs().is_empty() {
                        widgets::paint_cover(ui, art, col.thumbs(), 6.0, 1.0);
                    } else {
                        ui.painter().rect_filled(art, CornerRadius::same(6), theme::glass(0.12));
                        let glyph = match col.kind {
                            CollectionKind::Album => icon::DISC_3,
                            CollectionKind::Playlist => icon::LIST_MUSIC,
                        };
                        icon_at(ui, art.center(), glyph, 22.0, theme::text_dim());
                    }

                    let tx = art.right() + 12.0;
                    let tw = (rect.right() - tx - 10.0).max(40.0);
                    widgets::text_at(ui, pos2(tx, rect.top() + 13.0), &col.title, theme::semibold(14.0), theme::text(), tw);
                    let meta = if col.artist.is_empty() {
                        format!("{} · {} songs", col.kind.label(), col.tracks.len())
                    } else {
                        format!("{} · {} · {} songs", col.kind.label(), col.artist, col.tracks.len())
                    };
                    widgets::text_at(ui, pos2(tx, rect.top() + 35.0), &meta, theme::regular(12.0), theme::text_dim(), tw);

                    if resp.clicked() {
                        app.actions.push(Action::OpenLocalCollection(col.id.clone()));
                    }
                });
            }
        });
    }
    if show_divider {
        ui.add_space(14.0);
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
        ui.painter().rect_filled(line, 0.0, theme::glass(0.10));
        ui.add_space(12.0);
    }
}

fn draw_detail(app: &mut App, ui: &mut Ui, rows: &Rows, id: &str) {
    let Some(col) = app.local_collections.get(id).cloned() else { return };

    if pill(ui, "Back to Downloads", Some(icon::CHEVRON_LEFT), false).clicked() {
        app.active_local_collection = None;
        return;
    }
    ui.add_space(14.0);

    // Album / Playlist header.
    let narrow = ui.available_width() < 560.0;
    let cover_size = if narrow { 112.0 } else { 156.0 };
    ui.horizontal_top(|ui| {
        let (art, _) = ui.allocate_exact_size(Vec2::splat(cover_size), Sense::hover());
        if !col.thumbs().is_empty() {
            widgets::paint_cover(ui, art, col.thumbs(), 10.0, 1.0);
        } else {
            ui.painter().rect_filled(art, CornerRadius::same(10), theme::glass(0.10));
            let glyph = match col.kind {
                CollectionKind::Album => icon::DISC_3,
                CollectionKind::Playlist => icon::LIST_MUSIC,
            };
            icon_at(ui, art.center(), glyph, cover_size * 0.34, theme::text_dim());
        }
        ui.add_space(16.0);
        ui.vertical(|ui| {
            ui.label(
                RichText::new(format!("LOCAL {}", col.kind.label().to_uppercase()))
                    .font(theme::semibold(11.0))
                    .color(Color32::from_rgb(255, 68, 68)),
            );
            ui.add_space(4.0);
            ui.label(RichText::new(&col.title).font(theme::bold(if narrow { 22.0 } else { 28.0 })).color(theme::text()));
            if !col.artist.is_empty() {
                ui.add_space(2.0);
                ui.label(RichText::new(&col.artist).font(theme::semibold(14.5)).color(theme::text_dim()));
            }
            ui.add_space(4.0);
            let total_secs = col.total_duration_secs();
            let stats = if total_secs > 0 {
                format!("{} songs · {}", col.tracks.len(), fmt_duration(total_secs))
            } else {
                format!("{} songs", col.tracks.len())
            };
            ui.label(RichText::new(stats).font(theme::regular(13.0)).color(theme::text_faint()));
            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                if !col.tracks.is_empty() {
                    if pill(ui, crate::tr!("ui-play"), Some(icon::PLAY), true).clicked() {
                        app.actions.push(Action::Play(col.tracks.clone(), 0));
                    }
                    if pill(ui, crate::tr!("ui-shuffle"), Some(icon::SHUFFLE), false).clicked() {
                        app.actions.push(Action::Shuffle(col.tracks.clone()));
                    }
                    let missing_count = col.tracks.iter().filter(|t| crate::downloads::file_for(t).is_none()).count();
                    if missing_count > 0 && pill(ui, &format!("Download all ({missing_count})"), Some(icon::DOWNLOAD), false).clicked() {
                        for t in &col.tracks {
                            if crate::downloads::file_for(t).is_none() {
                                app.actions.push(Action::Download(t.clone()));
                            }
                        }
                        app.toast(format!("Downloading {missing_count} tracks offline..."));
                    }
                }
                if pill(ui, "Edit", Some(icon::SETTINGS), false).clicked() {
                    app.actions.push(Action::EditLocalCollection(col.id.clone()));
                }
                if pill(ui, "Delete", Some(icon::TRASH_2), false).clicked() {
                    app.local_collections.delete(&col.id);
                    app.active_local_collection = None;
                    app.toast(format!("Deleted \"{}\"", col.title));
                }
            });
        });
    });

    ui.add_space(18.0);
    if col.tracks.is_empty() {
        ui.label(
            RichText::new("This album is empty. Open any song's menu (•••) and pick \"Save to My Album / Playlist\" to add tracks here.")
                .font(theme::regular(13.5))
                .color(theme::text_dim()),
        );
        return;
    }

    let mut remove_id: Option<String> = None;
    let mut move_op: Option<(usize, usize)> = None;
    let mut play_idx: Option<usize> = None;
    let total = col.tracks.len();
    for (i, track) in col.tracks.iter().enumerate() {
        ui.push_id((&col.id, &track.id, i), |ui| {
            let downloaded = crate::downloads::file_for(track).is_some();
            ui.horizontal(|ui| {
                let controls_w = if narrow { 92.0 } else { 114.0 };
                let row_w = (ui.available_width() - controls_w).max(160.0);
                ui.allocate_ui_with_layout(vec2(row_w, 56.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    let mut opts = rows.opts(&app.liked, track, Some(i + 1), false);
                    if downloaded {
                        opts.added = Some("Offline".to_owned());
                    }
                    let resp = widgets::track_row(ui, track, &opts, &mut app.actions);
                    if widgets::row_activated(ui, &resp, false) {
                        play_idx = Some(i);
                    }
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if widgets::icon_button(ui, icon::TRASH_2, 15.0, "Remove from album", false).clicked() {
                        remove_id = Some(track.id.clone());
                    }
                    if i + 1 < total && widgets::icon_button(ui, icon::CHEVRON_DOWN, 15.0, "Move down", false).clicked() {
                        move_op = Some((i, i + 1));
                    }
                    if i > 0 && widgets::icon_button(ui, icon::CHEVRON_UP, 15.0, "Move up", false).clicked() {
                        move_op = Some((i, i - 1));
                    }
                });
            });
        });
    }

    if let Some(idx) = play_idx {
        let tracks: Vec<Track> = col.tracks.clone();
        app.actions.push(Action::Play(tracks, idx));
    }
    if let Some((from, to)) = move_op {
        app.local_collections.move_track(&col.id, from, to);
    }
    if let Some(vid) = remove_id {
        app.local_collections.remove_track(&col.id, &vid);
        app.toast("Removed from album");
    }
}

/// Draws a clean sidebar button & compact local albums list for quick access on Desktop.
pub(super) fn draw_sidebar_section(app: &mut App, ui: &mut Ui, a: f32, full_w: f32) {
    if a <= 0.01 {
        return;
    }
    let collections: Vec<_> = app.local_collections.all().iter().take(6).cloned().collect();
    ui.add_space(10.0);
    let (btn_r, btn_resp) = ui.allocate_exact_size(vec2((full_w - 8.0).max(80.0), 34.0), Sense::click());
    let btn_resp = widgets::named(btn_resp, "New album / playlist").on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = theme::anim_bool(ui.ctx(), btn_resp.id.with("h"), btn_resp.hovered(), 0.14);
    ui.painter().rect_filled(btn_r, CornerRadius::same(17), theme::glass(0.09 + 0.07 * h));
    ui.painter().rect_stroke(btn_r, CornerRadius::same(17), Stroke::new(1.0, theme::glass(0.14)), egui::StrokeKind::Inside);
    icon_at(ui, pos2(btn_r.left() + 18.0, btn_r.center().y), icon::LIST_PLUS, 14.0, theme::with_alpha(theme::text(), a));
    ui.painter().text(
        pos2(btn_r.left() + 34.0, btn_r.center().y),
        Align2::LEFT_CENTER,
        "New album / playlist",
        theme::semibold(12.5),
        theme::with_alpha(theme::text(), a),
    );
    if btn_resp.clicked() {
        app.actions.push(Action::SaveLocal(Vec::new()));
    }

    if !collections.is_empty() {
        ui.add_space(10.0);
        ui.label(RichText::new("MY ALBUMS").font(theme::semibold(11.0)).color(theme::with_alpha(theme::text_faint(), a)));
        ui.add_space(4.0);
        for col in collections {
            let active = app.active_local_collection.as_deref() == Some(col.id.as_str());
            let (r, resp) = ui.allocate_exact_size(vec2((full_w - 8.0).max(80.0), 40.0), Sense::click());
            let resp = widgets::named(resp, &col.title).on_hover_cursor(egui::CursorIcon::PointingHand);
            if active || resp.hovered() {
                ui.painter().rect_filled(r, CornerRadius::same(8), theme::glass(if active { 0.14 } else { 0.07 }));
            }
            let art = Rect::from_center_size(pos2(r.left() + 18.0, r.center().y), Vec2::splat(28.0));
            if !col.thumbs().is_empty() {
                widgets::paint_cover(ui, art, col.thumbs(), 4.0, a);
            } else {
                ui.painter().rect_filled(art, CornerRadius::same(4), theme::glass(0.12));
                icon_at(ui, art.center(), icon::DISC_3, 14.0, theme::with_alpha(theme::text_dim(), a));
            }
            let tw = (r.right() - art.right() - 14.0).max(20.0);
            widgets::text_at(ui, pos2(art.right() + 8.0, r.top() + 5.0), &col.title, theme::semibold(12.5), theme::with_alpha(theme::text(), a), tw);
            widgets::text_at(
                ui,
                pos2(art.right() + 8.0, r.top() + 21.0),
                &format!("{} · {}", col.kind.label(), col.tracks.len()),
                theme::regular(11.0),
                theme::with_alpha(theme::text_dim(), a),
                tw,
            );
            if resp.clicked() {
                app.actions.push(Action::OpenLocalCollection(col.id));
            }
        }
    }
}
