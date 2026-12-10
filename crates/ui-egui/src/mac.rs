// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
//! The Mac interface style (`ui.interfaceStyle`): in Mail, one toolbar over the reading pane
//! instead of the title row and the ribbon, a title and a count over the message list, and the
//! way to the other modules at the foot of the sidebar. Everything here runs the same commands
//! as the classic window; only what is drawn differs. Calendar, People and Tasks keep the
//! classic chrome. Icons are the project's own ([`icons`]).

use egui::{Color32, Rect, Sense, Stroke, Ui, pos2, vec2};
use mailcraft_engine::{Filter, Module, Pane, SortBy};
use serde_json::json;

use crate::theme::{Tokens, paint_clipped, regular, semibold};
use crate::{MailApp, icons, ribbon};

/// The toolbar's and the list header's height, one line across the window.
const BAR_H: f32 = 52.0;
const BUTTON: egui::Vec2 = egui::vec2(32.0, 30.0);
/// The least room the search box keeps at the toolbar's right.
const SEARCH_MIN: f32 = 220.0;
const SEARCH_MAX: f32 = 340.0;
/// The room "Move to" takes.
const MOVE_W: f32 = 130.0;

/// Whether the window is drawn the Mac way now: the owner chose it and Mail is in front.
pub(crate) fn in_use(app: &MailApp) -> bool {
    app.ui.mac_interface && app.session.view.module == Module::Mail
}

/// Whether the status bar has something that must be seen: a message just said, work under way,
/// or a state the owner has to know of.
pub(crate) fn has_news(app: &MailApp, ctx: &egui::Context) -> bool {
    app.status_msg.as_ref().is_some_and(|(_, at)| crate::now_ms() - at < 6000.0)
        || app.offline()
        || app.has_sync_problems()
        || app.syncing()
        || app.signing_in()
        || app.approving()
        || !app.fetching.progress.is_empty()
        || app.saving_text().is_some()
        || app.update_ready().is_some()
        || !app.auto_replies_on().is_empty()
        || app.ews_to_sign_in().is_some()
        || crate::opening::ahead_label(app).is_some()
        || crate::send_later::status_text(app, ctx).is_some()
}

/// Whether the window's own title bar is put away and its three buttons are drawn here: the Mac
/// style, where the system doesn't already draw them into the content (macOS) or there is no
/// window to speak of (the browser).
pub(crate) fn own_chrome(app: &MailApp) -> bool {
    app.ui.mac_interface && !app.integrated_titlebar && cfg!(not(target_arch = "wasm32"))
}

/// Takes the system's title bar away (or gives it back), draws close, minimise and maximise at
/// the top left, and lets the bare window be resized by its edges.
pub(crate) fn window_chrome(app: &mut MailApp, ctx: &egui::Context) {
    let own = own_chrome(app);
    let key = egui::Id::NULL.with("mac_undecorated");
    if ctx.data(|d| d.get_temp::<bool>(key)).unwrap_or(false) != own {
        ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(!own));
        ctx.data_mut(|d| d.insert_temp(key, own));
    }
    if !own {
        return;
    }
    let screen = ctx.content_rect();
    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    egui::Area::new(egui::Id::unique("mac_lights")).order(egui::Order::Foreground).fixed_pos(screen.min + vec2(12.0, 12.0)).show(ctx, |ui| {
        let (row, _) = ui.allocate_exact_size(vec2(56.0, 16.0), Sense::hover());
        let hovered = ui.rect_contains_pointer(row);
        let ink = Color32::from_black_alpha(150);
        for (i, (fill, tip)) in [
            (Color32::from_rgb(255, 95, 87), tl!("Close")),
            (Color32::from_rgb(254, 188, 46), tl!("Minimize")),
            (Color32::from_rgb(40, 200, 64), tl!("Maximize")),
        ]
        .into_iter()
        .enumerate()
        {
            let c = pos2(row.min.x + 8.0 + 20.0 * i as f32, row.center().y);
            let resp = ui.interact(Rect::from_center_size(c, vec2(16.0, 16.0)), ui.scope_id().with(("light", i)), Sense::click());
            ui.painter().circle_filled(c, 6.0, fill);
            if hovered {
                let line = |a: egui::Vec2, b: egui::Vec2| ui.painter().line_segment([c + a, c + b], Stroke::new(1.2, ink));
                match i {
                    0 => {
                        line(vec2(-2.5, -2.5), vec2(2.5, 2.5));
                        line(vec2(-2.5, 2.5), vec2(2.5, -2.5));
                    }
                    1 => {
                        line(vec2(-3.0, 0.0), vec2(3.0, 0.0));
                    }
                    _ => {
                        line(vec2(-3.0, 0.0), vec2(3.0, 0.0));
                        line(vec2(0.0, -3.0), vec2(0.0, 3.0));
                    }
                }
            }
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
            if resp.on_hover_text(tip).clicked() {
                ui.ctx().send_viewport_cmd(match i {
                    0 => egui::ViewportCommand::Close,
                    1 => egui::ViewportCommand::Minimized(true),
                    _ => egui::ViewportCommand::Maximized(!maximized),
                });
            }
        }
    });
    if maximized {
        return;
    }
    let Some(p) = ctx.input(|i| i.pointer.hover_pos()) else { return };
    use egui::viewport::ResizeDirection as Edge;
    const GRIP: f32 = 5.0;
    let (left, right) = (p.x < screen.min.x + GRIP, p.x > screen.max.x - GRIP);
    let (top, bottom) = (p.y < screen.min.y + GRIP, p.y > screen.max.y - GRIP);
    let (edge, cursor) = match (left, right, top, bottom) {
        (true, _, true, _) => (Edge::NorthWest, egui::CursorIcon::ResizeNorthWest),
        (_, true, true, _) => (Edge::NorthEast, egui::CursorIcon::ResizeNorthEast),
        (true, _, _, true) => (Edge::SouthWest, egui::CursorIcon::ResizeSouthWest),
        (_, true, _, true) => (Edge::SouthEast, egui::CursorIcon::ResizeSouthEast),
        (true, ..) => (Edge::West, egui::CursorIcon::ResizeWest),
        (_, true, ..) => (Edge::East, egui::CursorIcon::ResizeEast),
        (_, _, true, _) => (Edge::North, egui::CursorIcon::ResizeNorth),
        (_, _, _, true) => (Edge::South, egui::CursorIcon::ResizeSouth),
        _ => return,
    };
    ctx.set_cursor_icon(cursor);
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(edge));
    }
}

/// Dragging an empty part of a bar moves the window where the title bar is part of it (macOS).
fn drags_window(app: &MailApp, ui: &Ui, rect: Rect, salt: &str) {
    if (app.integrated_titlebar || own_chrome(app)) && ui.interact(rect, ui.scope_id().with(salt), Sense::click_and_drag()).drag_started() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
}

fn button(app: &mut MailApp, ui: &mut Ui, rect: Rect, icon: &str, tip: &str, enabled: bool, key: &str) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let resp = ui.interact(rect, ui.scope_id().with(("mac_button", key)), if enabled { Sense::click() } else { Sense::hover() });
    app.hit.add("macToolbar", ribbon::hit_id(key), rect);
    if enabled && resp.hovered() {
        ui.painter().rect_filled(rect, 6.0, if resp.is_pointer_button_down_on() { t.pressed } else { t.hover });
    }
    let ink = if enabled { t.icon } else { t.text_disabled };
    icons::paint(ui.painter(), Rect::from_center_size(rect.center(), vec2(18.0, 18.0)), icon, ink, ink);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, tip));
    resp.on_hover_text(tip)
}

/// The toolbar: what is done with a message, where to move it, and the search box.
pub(crate) fn toolbar(app: &mut MailApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    egui::Panel::top("mac_toolbar").exact_size(BAR_H).show_separator_line(false).frame(egui::Frame::NONE.fill(t.title_bar)).show(ui, |ui| {
        let r = ui.max_rect();
        drags_window(app, ui, r, "mac_toolbar_drag");
        ui.painter().line_segment([pos2(r.min.x, r.max.y - 0.5), pos2(r.max.x, r.max.y - 0.5)], Stroke::new(1.0, t.border));
        let search_w = (r.width() * 0.3).clamp(SEARCH_MIN, SEARCH_MAX).min((r.width() - 16.0).max(0.0));
        let search = Rect::from_min_size(pos2(r.max.x - 10.0 - search_w, r.center().y - 14.0), vec2(search_w, 28.0));
        let limit = search.min.x - 8.0;
        let mut x = r.min.x + 10.0;
        // (icon, tooltip, command, gap before it). Buttons that don't fit are left out.
        let buttons = [
            ("mail", tl!("Unread/Read"), "mail.toggleRead", 0.0),
            ("newMail", tl!("New Email"), "mail.new", 4.0),
            ("archive", tl!("Archive"), "mail.archive", 20.0),
            ("delete", tl!("Delete"), "mail.delete", 0.0),
            ("junk", tl!("Junk"), "mail.junk", 0.0),
            ("reply", tl!("Reply"), "mail.reply", 20.0),
            ("replyAll", tl!("Reply All"), "mail.replyAll", 0.0),
            ("forward", tl!("Forward"), "mail.forward", 0.0),
            ("flag", tl!("Flag for follow-up"), "mail.toggleFlag", 12.0),
        ];
        for (icon, tip, command, gap) in buttons {
            x += gap;
            if x + BUTTON.x > limit {
                return crate::chrome::search_box(app, ui, search);
            }
            let at = Rect::from_min_size(pos2(x, r.center().y - BUTTON.y / 2.0), BUTTON);
            let enabled = app.enabled(command);
            if button(app, ui, at, icon, tip, enabled, command).clicked() {
                let _ = app.run(command, json!({}));
            }
            x += BUTTON.x + 2.0;
        }
        if x + 18.0 <= limit {
            let at = Rect::from_min_size(pos2(x - 2.0, r.center().y - BUTTON.y / 2.0), vec2(18.0, BUTTON.y));
            let enabled = app.enabled("mail.toggleFlag");
            let more = button(app, ui, at, "dropdown", tl!("Follow Up"), enabled, "mac.followUp");
            if enabled {
                egui::Popup::menu(&more).show(|ui| ribbon::menu_contents(ui, app, ribbon::Menu::FollowUp));
            }
            x += 26.0;
        }
        if x + MOVE_W <= limit {
            let at = Rect::from_min_size(pos2(x, r.center().y - 14.0), vec2(MOVE_W, 28.0));
            let enabled = app.enabled("mail.move");
            let resp = ui.interact(at, ui.scope_id().with("mac_move"), if enabled { Sense::click() } else { Sense::hover() });
            app.hit.add("macToolbar", ribbon::hit_id("mac.move"), at);
            let fill = if enabled && resp.hovered() { t.hover } else { t.input };
            ui.painter().rect(at, 6.0, fill, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
            let ink = if enabled { t.icon } else { t.text_disabled };
            icons::paint(ui.painter(), Rect::from_center_size(pos2(at.min.x + 16.0, at.center().y), vec2(16.0, 16.0)), "folder", ink, ink);
            paint_clipped(ui.painter(), pos2(at.min.x + 30.0, at.center().y), MOVE_W - 36.0, tl!("Move to…"), regular(12.5), ink);
            if enabled {
                let config = egui::containers::menu::MenuConfig::default().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
                egui::Popup::menu(&resp).close_behavior(config.close_behavior).show(|ui| ribbon::menu_contents(ui, app, ribbon::Menu::MoveMessages));
            }
        }
        crate::chrome::search_box(app, ui, search);
    });
}

/// Over the message list: the folder in view and its account, how much is in it, and the button
/// that filters and arranges the list.
pub(crate) fn list_header(app: &mut MailApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), BAR_H), Sense::hover());
    drags_window(app, ui, r, "mac_header_drag");
    ui.painter().line_segment([pos2(r.min.x, r.max.y - 0.5), pos2(r.max.x, r.max.y - 0.5)], Stroke::new(1.0, t.border));

    let folder = app.session.view.folder;
    let title = {
        let mb = &app.session.mailbox;
        match (mailcraft_engine::unified::of(&app.session), mb.folder(folder)) {
            (Some(kind), _) => crate::nav::unified_name(kind).to_string(),
            (None, Some(f)) => match mb.account(f.account) {
                Some(a) => format!("{} — {}", crate::nav::folder_name(f), crate::nav::account_label(a)),
                None => crate::nav::folder_name(f).to_string(),
            },
            (None, None) => tl!("Mailbox").to_string(),
        }
    };
    let counts = app.session.folder_counts();
    let held = counts.folder(folder);
    let (total, unread) = (held.total, held.unread);
    let messages = crate::i18n::fmt(&tln!(total, "{n} message", "{n} messages"), &[("n", &total.to_string())]);
    let said = if unread == 0 {
        messages
    } else {
        format!("{messages}, {}", crate::i18n::fmt(&tln!(unread, "{n} unread", "{n} unread"), &[("n", &unread.to_string())]))
    };

    let filter_at = Rect::from_center_size(pos2(r.max.x - 28.0, r.center().y), vec2(30.0, 28.0));
    let width = (filter_at.min.x - r.min.x - 22.0).max(0.0);
    paint_clipped(ui.painter(), pos2(r.min.x + 14.0, r.min.y + 19.0), width, &title, semibold(13.5), t.text);
    paint_clipped(ui.painter(), pos2(r.min.x + 14.0, r.min.y + 35.0), width, &said, regular(11.0), t.text_dim);

    let filter = app.session.view.filter;
    let resp = ui.interact(filter_at, ui.scope_id().with("mac_filter"), Sense::click()).on_hover_text(tl!("Filter and Sort"));
    app.hit.add("listSort", 0, filter_at);
    if resp.hovered() || filter != Filter::All {
        ui.painter().rect_filled(filter_at, 6.0, if filter != Filter::All { t.checked } else { t.hover });
    }
    icons::paint(ui.painter(), Rect::from_center_size(filter_at.center(), vec2(18.0, 18.0)), "filter", t.icon, t.accent);
    let sort = app.session.view.sort;
    egui::Popup::menu(&resp).show(|ui| {
        ui.set_min_width(180.0);
        for f in Filter::ALL {
            crate::widgets::mi_check(ui, app, f.label(), f == filter, "view.filter", json!({"value": f}));
        }
        ui.separator();
        for s in SortBy::ALL {
            crate::widgets::mi_check(ui, app, s.label(), s == sort, "view.sort", json!({"by": s}));
        }
        ui.separator();
        crate::widgets::mi(ui, app, "Reverse Sort", "view.reverseSort", json!({}));
        let conv = app.session.view.conversations;
        crate::widgets::mi_check(ui, app, "Show as Conversations", conv, "view.conversations", json!({}));
        ui.separator();
        let pane = app.session.view.reading_pane;
        for (label, value, on) in [
            ("Reading pane on the right", "right", pane == Pane::Right),
            ("Reading pane at the bottom", "bottom", pane == Pane::Bottom),
            ("Reading pane off", "off", pane == Pane::Off),
        ] {
            crate::widgets::mi_check(ui, app, label, on, "view.readingPane", json!({"value": value}));
        }
    });
}

/// At the foot of the sidebar: Send/Receive, the other modules, and Options.
pub(crate) fn sidebar_foot(app: &mut MailApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    egui::Panel::bottom("mac_foot").exact_size(40.0).show_separator_line(false).frame(egui::Frame::NONE.fill(t.canvas)).show(ui, |ui| {
        let r = ui.max_rect();
        let buttons = [
            ("sync", tl!("Send/Receive All Folders"), "ui.sync"),
            ("calendar", tl!("Calendar"), "view.calendar"),
            ("people", tl!("People"), "view.people"),
            ("tasks", tl!("Tasks"), "view.tasks"),
            ("more", tl!("Options"), "ui.backstage"),
        ];
        let pitch = (r.width() - 12.0) / buttons.len() as f32;
        for (n, (icon, tip, command)) in buttons.into_iter().enumerate() {
            let center = pos2(r.min.x + 6.0 + pitch * (n as f32 + 0.5), r.center().y);
            let at = Rect::from_center_size(center, vec2(pitch.min(BUTTON.x), BUTTON.y));
            if button(app, ui, at, icon, tip, true, command).clicked() {
                let params = if command == "ui.backstage" { json!({"value": true, "page": "options"}) } else { json!({}) };
                let _ = app.run(command, params);
            }
        }
    });
}

fn formatting_id() -> egui::Id {
    egui::Id::unique("mailcraft-mac-formatting")
}

/// Whether the owner asked for the formatting tools of a message window ("Aa").
pub(crate) fn formatting_shown(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(formatting_id())).unwrap_or(false)
}

/// Over a message being written: Send at the left; attaching, saving and discarding at the right.
/// `window`: it is in a window of its own. `can_save`: there is something to save.
pub(crate) fn compose_bar(app: &mut MailApp, ui: &mut Ui, window: Option<u64>, can_save: bool, state: &str) {
    let t = Tokens::get(ui.ctx());
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), BAR_H), Sense::hover());
    ui.painter().rect_filled(r, 0.0, t.title_bar);
    ui.painter().line_segment([pos2(r.min.x, r.max.y - 0.5), pos2(r.max.x, r.max.y - 0.5)], Stroke::new(1.0, t.border));
    let at = |x: f32| Rect::from_min_size(pos2(x, r.center().y - BUTTON.y / 2.0), BUTTON);

    let send = at(r.min.x + 12.0);
    app.hit.add("composeSend", 0, send);
    if button(app, ui, send, "send", tl!("Send"), true, "compose.send").clicked() {
        let _ = app.run("compose.send", json!({}));
    }
    let later = Rect::from_min_size(pos2(send.max.x + 2.0, send.min.y), vec2(20.0, BUTTON.y));
    // (A child that doesn't move the cursor: the lines come under the whole bar.)
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(later).layout(egui::Layout::left_to_right(egui::Align::Center)));
    crate::send_later::arrow(&mut child, app);

    // From the right edge leftwards.
    let mut x = r.max.x - 12.0 - BUTTON.x;
    if window.is_none() {
        if button(app, ui, at(x), "close", tl!("Close"), true, "compose.close").clicked() {
            let _ = app.run("compose.close", json!({}));
        }
        x -= BUTTON.x + 2.0;
        app.hit.add("composePopOut", 0, at(x));
        if button(app, ui, at(x), "popOut", tl!("Pop Out"), true, "compose.popOut").clicked() {
            let _ = app.run("compose.popOut", json!({}));
        }
        x -= BUTTON.x + 14.0;
    }
    for (icon, tip, command, enabled) in [
        ("discard", tl!("Discard"), "compose.discard", true),
        ("saveDraft", tl!("Save draft"), "compose.saveDraft", can_save),
        ("attach", tl!("Attach"), "ui.attach", true),
    ] {
        if button(app, ui, at(x), icon, tip, enabled, command).clicked() && enabled {
            let _ = app.run(command, json!({}));
        }
        x -= BUTTON.x + 2.0;
    }
    // The formatting tools are the ribbon's, shown on demand.
    {
        let aa = at(x);
        let shown = formatting_shown(ui.ctx());
        let resp = ui.interact(aa, ui.scope_id().with("mac_formatting"), Sense::click()).on_hover_text(tl!("Format Text"));
        if shown || resp.hovered() {
            ui.painter().rect_filled(aa, 6.0, if shown { t.checked } else { t.hover });
        }
        ui.painter().text(aa.center(), egui::Align2::CENTER_CENTER, "Aa", regular(15.0), t.icon);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tl!("Format Text")));
        if resp.clicked() {
            ui.data_mut(|d| d.insert_temp(formatting_id(), !shown));
        }
    }
    // Whether it is saved, between Send and the buttons.
    let from = later.max.x + 12.0;
    paint_clipped(ui.painter(), pos2(from, r.center().y), (x - from - 8.0).max(0.0), state, regular(11.5), t.text_dim);
}

#[cfg(test)]
#[path = "mac_tests.rs"]
mod tests;
