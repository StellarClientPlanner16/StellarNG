use crate::models::{AppData, PingState, Protocol, RoutingMode, ServerConfig};
use crate::persian::fa;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId,
    Frame, Layout, Margin, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, Vec2,
    ViewportCommand,
};
use std::sync::Arc;

// StellarNG Dark Theme Palette
pub const BG_OBSIDIAN: Color32 = Color32::from_rgb(11, 15, 25); // #0B0F19
pub const CARD_SLATE: Color32 = Color32::from_rgb(19, 25, 38); // #131926
pub const CARD_HOVER: Color32 = Color32::from_rgb(26, 34, 52); // #1A2234
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(36, 47, 70); // #242F46
pub const ACCENT_GOLD: Color32 = Color32::from_rgb(212, 175, 55); // #D4AF37
pub const ACCENT_CYAN: Color32 = Color32::from_rgb(0, 229, 255); // #00E5FF
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(235, 240, 247);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(142, 156, 178);
pub const STATUS_GREEN: Color32 = Color32::from_rgb(56, 211, 153);
pub const STATUS_RED: Color32 = Color32::from_rgb(248, 81, 73);

fn bold_family() -> FontFamily {
    FontFamily::Name(Arc::from("bold"))
}

fn bold_text(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text)
        .font(FontId::new(size, bold_family()))
        .color(color)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GroupFilter {
    All,
    Manual,
    Subscription(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportTab {
    SingleLinks,
    SubscriptionUrl,
}

pub enum UiAction {
    ToggleConnect,
    SelectServer(String),
    ConnectServer(String),
    DeleteServer(String),
    DeleteSubscription(String),
    SetRoutingMode(RoutingMode),
    ToggleAutoSysproxy(bool),
    ImportClipboard,
    ImportLinksText(String),
    ImportSubscription { url: String, name: String },
    RefreshAllSubscriptions,
    TestAllPings,
    MinimizeToTray,
    MinimizeTaskbar,
    QuitApp,
}

pub struct UiState {
    pub connected: bool,
    pub active_proxy_ping: PingState,
    pub xray_present: bool,
    pub geo_present: (bool, bool),
    pub filter: GroupFilter,
    pub show_import_modal: bool,
    pub import_tab: ImportTab,
    pub import_text: String,
    pub sub_url_input: String,
    pub sub_name_input: String,
    pub busy_subscription: bool,
    pub testing_pings: bool,
    pub banner: Option<(String, bool)>,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            connected: false,
            active_proxy_ping: PingState::Untested,
            xray_present: true,
            geo_present: (true, true),
            filter: GroupFilter::All,
            show_import_modal: false,
            import_tab: ImportTab::SingleLinks,
            import_text: String::new(),
            sub_url_input: String::new(),
            sub_name_input: String::new(),
            busy_subscription: false,
            testing_pings: false,
            banner: None,
        }
    }
}

pub fn configure_fonts_and_theme(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "samim".to_owned(),
        Arc::new(FontData::from_static(include_bytes!("../assets/Samim.ttf"))),
    );
    fonts.font_data.insert(
        "samim-bold".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/Samim-Bold.ttf"
        ))),
    );

    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "samim".to_owned());
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .push("samim".to_owned());
    fonts.families.insert(
        bold_family(),
        vec!["samim-bold".to_owned(), "samim".to_owned()],
    );
    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
    ctx.set_style(style);

    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = BG_OBSIDIAN;
    visuals.panel_fill = BG_OBSIDIAN;
    visuals.faint_bg_color = CARD_SLATE;
    visuals.extreme_bg_color = Color32::from_rgb(7, 10, 18);
    visuals.widgets.noninteractive.bg_fill = CARD_SLATE;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.inactive.bg_fill = CARD_SLATE;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.hovered.bg_fill = CARD_HOVER;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, ACCENT_CYAN);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_CYAN);
    visuals.widgets.active.bg_fill = Color32::from_rgb(30, 42, 64);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, ACCENT_GOLD);
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(0, 229, 255, 45);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT_CYAN);
    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);
    ctx.set_visuals(visuals);
}

pub fn render_root_ui(
    ctx: &egui::Context,
    data: &AppData,
    state: &mut UiState,
) -> Vec<UiAction> {
    let mut actions = Vec::new();

    let root_frame = Frame::new()
        .fill(BG_OBSIDIAN)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(0));

    egui::CentralPanel::default()
        .frame(root_frame)
        .show(ctx, |ui| {
            render_title_bar(ui, ctx, state, &mut actions);

            let content_frame = Frame::new().inner_margin(Margin::symmetric(16, 12));
            content_frame.show(ui, |ui| {
                if !state.xray_present {
                    render_alert_banner(
                        ui,
                        "فایل xray.exe در کنار StellarNG.exe یافت نشد. لطفاً xray.exe و geoip.dat / geosite.dat را در پوشه برنامه قرار دهید.",
                        true,
                        None,
                    );
                    ui.add_space(6.0);
                } else if let Some((msg, is_err)) = state.banner.clone() {
                    let mut dismiss = false;
                    render_alert_banner(ui, &msg, is_err, Some(&mut dismiss));
                    if dismiss {
                        state.banner = None;
                    }
                    ui.add_space(6.0);
                }

                render_connection_card(ui, data, state, &mut actions);
                ui.add_space(10.0);
                render_toolbar(ui, data, state, &mut actions);
                ui.add_space(8.0);
                render_group_tabs(ui, data, state, &mut actions);
                ui.add_space(6.0);
                render_server_list(ui, data, state, &mut actions);
            });
        });

    if state.show_import_modal {
        render_import_modal(ctx, state, &mut actions);
    }

    actions
}

fn render_title_bar(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    state: &UiState,
    actions: &mut Vec<UiAction>,
) {
    let bar_height = 46.0;
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), bar_height),
        Sense::hover(),
    );

    let painter = ui.painter();
    painter.rect_filled(
        rect,
        CornerRadius {
            nw: 12,
            ne: 12,
            sw: 0,
            se: 0,
        },
        Color32::from_rgb(14, 19, 31),
    );
    painter.line_segment(
        [
            Pos2::new(rect.left(), rect.bottom()),
            Pos2::new(rect.right(), rect.bottom()),
        ],
        Stroke::new(1.0_f32, BORDER_SUBTLE),
    );

    let controls_width = 116.0;
    let drag_rect = Rect::from_min_max(
        rect.min,
        Pos2::new((rect.right() - controls_width).max(rect.left()), rect.bottom()),
    );
    let drag_resp = ui.interact(drag_rect, ui.id().with("titlebar_drag"), Sense::click_and_drag());
    if drag_resp.is_pointer_button_down_on() {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }

    // Emblem + Brand Title
    let icon_center = Pos2::new(rect.left() + 24.0, rect.center().y);
    painter.circle_stroke(icon_center, 9.5, Stroke::new(1.6_f32, ACCENT_GOLD));
    painter.circle_filled(icon_center, 3.8, ACCENT_CYAN);

    painter.text(
        Pos2::new(rect.left() + 42.0, rect.center().y),
        Align2::LEFT_CENTER,
        "StellarNG",
        FontId::new(16.0, bold_family()),
        TEXT_PRIMARY,
    );

    let (dot_col, status_txt) = if state.connected {
        (STATUS_GREEN, fa("متصل"))
    } else if state.xray_present {
        (ACCENT_GOLD, fa("آماده"))
    } else {
        (STATUS_RED, fa("نیازمند Xray"))
    };
    painter.circle_filled(Pos2::new(rect.left() + 132.0, rect.center().y), 4.0, dot_col);
    painter.text(
        Pos2::new(rect.left() + 142.0, rect.center().y),
        Align2::LEFT_CENTER,
        status_txt,
        FontId::proportional(12.0),
        TEXT_MUTED,
    );

    // Vector window buttons on the right (independent of font glyphs)
    let close_rect = Rect::from_center_size(
        Pos2::new(rect.right() - 24.0, rect.center().y),
        Vec2::new(30.0, 28.0),
    );
    let tray_rect = Rect::from_center_size(
        Pos2::new(rect.right() - 58.0, rect.center().y),
        Vec2::new(30.0, 28.0),
    );
    let min_rect = Rect::from_center_size(
        Pos2::new(rect.right() - 92.0, rect.center().y),
        Vec2::new(30.0, 28.0),
    );

    let close_resp = ui
        .interact(close_rect, ui.id().with("tb_close"), Sense::click())
        .on_hover_text(fa("خروج کامل"));
    let tray_resp = ui
        .interact(tray_rect, ui.id().with("tb_tray"), Sense::click())
        .on_hover_text(fa("انتقال به سینی سیستم"));
    let min_resp = ui
        .interact(min_rect, ui.id().with("tb_min"), Sense::click())
        .on_hover_text(fa("کوچک‌کردن پنجره"));

    if close_resp.hovered() {
        painter.rect_filled(
            close_rect,
            CornerRadius::same(6),
            Color32::from_rgba_unmultiplied(248, 81, 73, 45),
        );
    }
    let cc = close_rect.center();
    let cross_col = if close_resp.hovered() {
        STATUS_RED
    } else {
        TEXT_PRIMARY
    };
    painter.line_segment(
        [Pos2::new(cc.x - 4.5, cc.y - 4.5), Pos2::new(cc.x + 4.5, cc.y + 4.5)],
        Stroke::new(1.6_f32, cross_col),
    );
    painter.line_segment(
        [Pos2::new(cc.x + 4.5, cc.y - 4.5), Pos2::new(cc.x - 4.5, cc.y + 4.5)],
        Stroke::new(1.6_f32, cross_col),
    );

    if tray_resp.hovered() {
        painter.rect_filled(tray_rect, CornerRadius::same(6), CARD_HOVER);
    }
    let tc = tray_rect.center();
    let tray_col = if tray_resp.hovered() {
        ACCENT_CYAN
    } else {
        TEXT_MUTED
    };
    // Down-arrow into tray line
    painter.line_segment(
        [Pos2::new(tc.x, tc.y - 5.0), Pos2::new(tc.x, tc.y + 2.0)],
        Stroke::new(1.5_f32, tray_col),
    );
    painter.line_segment(
        [Pos2::new(tc.x - 3.5, tc.y - 1.5), Pos2::new(tc.x, tc.y + 2.0)],
        Stroke::new(1.5_f32, tray_col),
    );
    painter.line_segment(
        [Pos2::new(tc.x + 3.5, tc.y - 1.5), Pos2::new(tc.x, tc.y + 2.0)],
        Stroke::new(1.5_f32, tray_col),
    );
    painter.line_segment(
        [Pos2::new(tc.x - 5.5, tc.y + 5.0), Pos2::new(tc.x + 5.5, tc.y + 5.0)],
        Stroke::new(1.5_f32, tray_col),
    );

    if min_resp.hovered() {
        painter.rect_filled(min_rect, CornerRadius::same(6), CARD_HOVER);
    }
    let mc = min_rect.center();
    let min_col = if min_resp.hovered() {
        TEXT_PRIMARY
    } else {
        TEXT_MUTED
    };
    painter.line_segment(
        [Pos2::new(mc.x - 5.0, mc.y + 1.0), Pos2::new(mc.x + 5.0, mc.y + 1.0)],
        Stroke::new(1.6_f32, min_col),
    );

    if close_resp.clicked() {
        actions.push(UiAction::QuitApp);
    }
    if tray_resp.clicked() {
        actions.push(UiAction::MinimizeToTray);
    }
    if min_resp.clicked() {
        actions.push(UiAction::MinimizeTaskbar);
    }
}

fn render_alert_banner(
    ui: &mut egui::Ui,
    msg: &str,
    is_error: bool,
    dismiss: Option<&mut bool>,
) {
    let (bg, border, fg) = if is_error {
        (
            Color32::from_rgba_unmultiplied(248, 81, 73, 28),
            Color32::from_rgba_unmultiplied(248, 81, 73, 120),
            Color32::from_rgb(255, 174, 168),
        )
    } else {
        (
            Color32::from_rgba_unmultiplied(0, 229, 255, 22),
            Color32::from_rgba_unmultiplied(0, 229, 255, 110),
            ACCENT_CYAN,
        )
    };

    Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if let Some(d) = dismiss {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("X").size(11.0).color(fg))
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE)
                                .min_size(Vec2::new(22.0, 22.0)),
                        )
                        .clicked()
                    {
                        *d = true;
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add(
                        egui::Label::new(RichText::new(fa(msg)).size(12.5).color(fg)).wrap(),
                    );
                });
            });
        });
}

fn render_connection_card(
    ui: &mut egui::Ui,
    data: &AppData,
    state: &UiState,
    actions: &mut Vec<UiAction>,
) {
    let active_server = data
        .active_server_id
        .as_ref()
        .and_then(|id| data.servers.iter().find(|s| &s.id == id));

    let border_color = if state.connected {
        ACCENT_CYAN
    } else {
        BORDER_SUBTLE
    };

    Frame::new()
        .fill(CARD_SLATE)
        .stroke(Stroke::new(1.2_f32, border_color))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(16, 14))
        .show(ui, |ui| {
            // Top hero row: Connect button on left, active server status on right
            ui.horizontal(|ui| {
                let (btn_text, btn_fill, btn_stroke, text_col) = if state.connected {
                    (
                        fa("قطع اتصال"),
                        Color32::from_rgba_unmultiplied(0, 229, 255, 34),
                        ACCENT_CYAN,
                        ACCENT_CYAN,
                    )
                } else {
                    (
                        fa("اتصال"),
                        Color32::from_rgba_unmultiplied(212, 175, 55, 36),
                        ACCENT_GOLD,
                        ACCENT_GOLD,
                    )
                };

                let enabled = state.xray_present && (state.connected || active_server.is_some());
                let connect_btn = egui::Button::new(bold_text(btn_text, 16.0, text_col))
                    .fill(btn_fill)
                    .stroke(Stroke::new(1.5_f32, btn_stroke))
                    .corner_radius(CornerRadius::same(10))
                    .min_size(Vec2::new(136.0, 56.0));

                if ui.add_enabled(enabled, connect_btn).clicked() {
                    actions.push(UiAction::ToggleConnect);
                }

                ui.add_space(12.0);

                ui.vertical(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let status_widget = if state.connected {
                            bold_text(fa("متصل به شبکه آزاد"), 14.0, STATUS_GREEN)
                        } else {
                            bold_text(fa("در انتظار اتصال"), 14.0, ACCENT_GOLD)
                        };
                        ui.label(status_widget);

                        if state.connected {
                            ui.add_space(8.0);
                            let delay_str = match state.active_proxy_ping {
                                PingState::Ok(ms) => format!("{ms} ms"),
                                PingState::Testing => "...".to_string(),
                                PingState::Failed => "خطا".to_string(),
                                PingState::Untested => "--".to_string(),
                            };
                            let delay_col = match state.active_proxy_ping {
                                PingState::Ok(ms) if ms < 250 => STATUS_GREEN,
                                PingState::Ok(_) => ACCENT_GOLD,
                                PingState::Failed => STATUS_RED,
                                _ => TEXT_MUTED,
                            };
                            ui.label(
                                RichText::new(fa(&format!("تاخیر واقعی: {delay_str}")))
                                    .size(12.0)
                                    .color(delay_col),
                            );
                        }
                    });

                    ui.add_space(3.0);

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some(srv) = active_server {
                            ui.label(bold_text(fa(&srv.remark), 14.5, TEXT_PRIMARY));
                        } else {
                            ui.label(
                                RichText::new(fa("هنوز سروری انتخاب نشده است"))
                                    .size(13.0)
                                    .color(TEXT_MUTED),
                            );
                        }
                    });

                    if let Some(srv) = active_server {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{}  ·  {}:{}  ·  {}",
                                    srv.protocol.badge(),
                                    srv.address,
                                    srv.port,
                                    srv.network
                                ))
                                .size(11.5)
                                .color(TEXT_MUTED),
                            );
                        });
                    }
                });
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(10.0);

            // Routing mode: 2 equal-width columns (cannot overlap)
            ui.columns(2, |cols| {
                let modes = [
                    (RoutingMode::Global, &mut cols[0]),
                    (RoutingMode::BypassIran, &mut cols[1]),
                ];
                for (mode, col_ui) in modes {
                    let selected = data.routing_mode == mode;
                    let fill = if selected {
                        Color32::from_rgba_unmultiplied(0, 229, 255, 28)
                    } else {
                        BG_OBSIDIAN
                    };
                    let stroke = if selected { ACCENT_CYAN } else { BORDER_SUBTLE };
                    let fg = if selected { ACCENT_CYAN } else { TEXT_MUTED };

                    let btn = egui::Button::new(RichText::new(fa(mode.label_fa())).size(12.0).color(fg))
                        .fill(fill)
                        .stroke(Stroke::new(1.0_f32, stroke))
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(col_ui.available_width(), 32.0));

                    if col_ui.add(btn).clicked() && !selected {
                        actions.push(UiAction::SetRoutingMode(mode));
                    }
                }
            });

            ui.add_space(8.0);

            // System proxy & local ports row
            ui.horizontal(|ui| {
                Frame::new()
                    .fill(BG_OBSIDIAN)
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!(
                                "SOCKS5: {}  |  HTTP: {}",
                                data.socks_port, data.http_port
                            ))
                            .size(11.5)
                            .color(TEXT_MUTED),
                        );
                    });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let mut auto_proxy = data.auto_sysproxy;
                    if ui
                        .checkbox(
                            &mut auto_proxy,
                            RichText::new(fa(&format!(
                                "پراکسی سیستم ویندوز (127.0.0.1:{})",
                                data.http_port
                            )))
                            .size(12.0)
                            .color(TEXT_PRIMARY),
                        )
                        .changed()
                    {
                        actions.push(UiAction::ToggleAutoSysproxy(auto_proxy));
                    }
                });
            });

            if data.routing_mode == RoutingMode::BypassIran
                && (!state.geo_present.0 || !state.geo_present.1)
            {
                ui.add_space(4.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(fa(
                            "فایل‌های geoip.dat یا geosite.dat یافت نشدند؛ فقط دامنه‌های .ir دور زده می‌شوند.",
                        ))
                        .size(11.0)
                        .color(ACCENT_GOLD),
                    );
                });
            }
        });
}

fn render_toolbar(
    ui: &mut egui::Ui,
    data: &AppData,
    state: &mut UiState,
    actions: &mut Vec<UiAction>,
) {
    ui.horizontal(|ui| {
        let clip_btn = egui::Button::new(
            RichText::new(fa("خواندن از کلیپ‌بورد"))
                .size(12.5)
                .color(ACCENT_GOLD),
        )
        .fill(CARD_SLATE)
        .stroke(Stroke::new(1.0_f32, ACCENT_GOLD))
        .min_size(Vec2::new(0.0, 34.0));
        if ui.add(clip_btn).clicked() {
            actions.push(UiAction::ImportClipboard);
        }

        let add_btn = egui::Button::new(
            RichText::new(fa("افزودن لینک / اشتراک"))
                .size(12.5)
                .color(ACCENT_CYAN),
        )
        .fill(CARD_SLATE)
        .stroke(Stroke::new(1.0_f32, ACCENT_CYAN))
        .min_size(Vec2::new(0.0, 34.0));
        if ui.add(add_btn).clicked() {
            state.show_import_modal = true;
        }

        let ping_label = if state.testing_pings {
            fa("در حال تست...")
        } else {
            fa("تست پینگ همه")
        };
        let ping_btn = egui::Button::new(RichText::new(ping_label).size(12.5).color(TEXT_PRIMARY))
            .fill(CARD_SLATE)
            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
            .min_size(Vec2::new(0.0, 34.0));
        if ui
            .add_enabled(!data.servers.is_empty() && !state.testing_pings, ping_btn)
            .clicked()
        {
            actions.push(UiAction::TestAllPings);
        }

        if !data.subscriptions.is_empty() {
            let sub_label = if state.busy_subscription {
                fa("در حال دریافت...")
            } else {
                fa("به‌روزرسانی اشتراک‌ها")
            };
            let sub_btn =
                egui::Button::new(RichText::new(sub_label).size(12.5).color(TEXT_PRIMARY))
                    .fill(CARD_SLATE)
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .min_size(Vec2::new(0.0, 34.0));
            if ui.add_enabled(!state.busy_subscription, sub_btn).clicked() {
                actions.push(UiAction::RefreshAllSubscriptions);
            }
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(fa(&format!("سرورها: {}", data.servers.len())))
                    .size(12.0)
                    .color(TEXT_MUTED),
            );
        });
    });
}

fn render_group_tabs(
    ui: &mut egui::Ui,
    data: &AppData,
    state: &mut UiState,
    actions: &mut Vec<UiAction>,
) {
    ScrollArea::horizontal()
        .id_salt("group_tabs_scroll")
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let all_count = data.servers.len();
                group_tab_button(
                    ui,
                    &fa(&format!("همه ({all_count})")),
                    state.filter == GroupFilter::All,
                    || state.filter = GroupFilter::All,
                );

                let manual_count = data
                    .servers
                    .iter()
                    .filter(|s| s.subscription_id.is_none())
                    .count();
                if manual_count > 0 {
                    group_tab_button(
                        ui,
                        &fa(&format!("دستی ({manual_count})")),
                        state.filter == GroupFilter::Manual,
                        || state.filter = GroupFilter::Manual,
                    );
                }

                for sub in &data.subscriptions {
                    let count = data
                        .servers
                        .iter()
                        .filter(|s| s.subscription_id.as_deref() == Some(sub.id.as_str()))
                        .count();
                    let active = state.filter == GroupFilter::Subscription(sub.id.clone());
                    let label = fa(&format!("{} ({count})", sub.name));
                    group_tab_button(ui, &label, active, || {
                        state.filter = GroupFilter::Subscription(sub.id.clone());
                    });

                    if active {
                        let del_sub = egui::Button::new(
                            RichText::new("X").size(11.0).color(STATUS_RED),
                        )
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE);
                        if ui
                            .add(del_sub)
                            .on_hover_text(fa("حذف این اشتراک"))
                            .clicked()
                        {
                            actions.push(UiAction::DeleteSubscription(sub.id.clone()));
                        }
                    }
                }
            });
        });
}

fn group_tab_button(
    ui: &mut egui::Ui,
    label: &str,
    active: bool,
    on_click: impl FnOnce(),
) {
    let (fill, stroke, text_col) = if active {
        (
            Color32::from_rgba_unmultiplied(212, 175, 55, 32),
            ACCENT_GOLD,
            ACCENT_GOLD,
        )
    } else {
        (CARD_SLATE, BORDER_SUBTLE, TEXT_MUTED)
    };
    let btn = egui::Button::new(RichText::new(label).size(12.0).color(text_col))
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, stroke))
        .corner_radius(CornerRadius::same(14));
    if ui.add(btn).clicked() {
        on_click();
    }
}

fn render_server_list(
    ui: &mut egui::Ui,
    data: &AppData,
    state: &UiState,
    actions: &mut Vec<UiAction>,
) {
    let filtered: Vec<&ServerConfig> = data
        .servers
        .iter()
        .filter(|s| match &state.filter {
            GroupFilter::All => true,
            GroupFilter::Manual => s.subscription_id.is_none(),
            GroupFilter::Subscription(id) => s.subscription_id.as_deref() == Some(id.as_str()),
        })
        .collect();

    if filtered.is_empty() {
        Frame::new()
            .fill(CARD_SLATE)
            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(32))
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(bold_text(fa("هنوز هیچ سروری اضافه نشده است"), 15.0, TEXT_PRIMARY));
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(fa(
                            "یک لینک vless / vmess / trojan / ss را کپی کرده و روی «خواندن از کلیپ‌بورد» کلیک کنید یا لینک اشتراک اضافه نمایید.",
                        ))
                        .size(12.5)
                        .color(TEXT_MUTED),
                    );
                });
            });
        return;
    }

    ScrollArea::vertical()
        .id_salt("servers_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for srv in filtered {
                let is_active = data.active_server_id.as_deref() == Some(srv.id.as_str());
                render_server_card(ui, srv, is_active, state.connected && is_active, actions);
                ui.add_space(6.0);
            }
        });
}

fn render_server_card(
    ui: &mut egui::Ui,
    srv: &ServerConfig,
    is_selected: bool,
    is_connected: bool,
    actions: &mut Vec<UiAction>,
) {
    let border = if is_connected {
        ACCENT_CYAN
    } else if is_selected {
        ACCENT_GOLD
    } else {
        BORDER_SUBTLE
    };
    let fill = if is_selected {
        Color32::from_rgb(23, 31, 48)
    } else {
        CARD_SLATE
    };

    let mut delete_clicked = false;
    let resp = Frame::new()
        .fill(fill)
        .stroke(Stroke::new(if is_selected { 1.4_f32 } else { 1.0_f32 }, border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let del_btn = egui::Button::new(RichText::new("X").size(11.0).color(TEXT_MUTED))
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::NONE)
                    .min_size(Vec2::new(24.0, 24.0));
                if ui
                    .add(del_btn)
                    .on_hover_text(fa("حذف سرور"))
                    .clicked()
                {
                    delete_clicked = true;
                }

                let proto_col = protocol_color(srv.protocol);
                Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(
                        proto_col.r(),
                        proto_col.g(),
                        proto_col.b(),
                        28,
                    ))
                    .stroke(Stroke::new(1.0_f32, proto_col))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(srv.protocol.badge())
                                .size(11.0)
                                .strong()
                                .color(proto_col),
                        );
                    });

                ui.add_space(6.0);

                let (ping_txt, ping_col) = match srv.ping {
                    PingState::Ok(ms) if ms < 200 => (format!("{ms} ms"), STATUS_GREEN),
                    PingState::Ok(ms) if ms < 500 => (format!("{ms} ms"), ACCENT_GOLD),
                    PingState::Ok(ms) => (format!("{ms} ms"), Color32::from_rgb(255, 140, 80)),
                    PingState::Testing => ("...".to_string(), ACCENT_CYAN),
                    PingState::Failed => (fa("خطا"), STATUS_RED),
                    PingState::Untested => ("—".to_string(), TEXT_MUTED),
                };
                ui.label(RichText::new(ping_txt).size(12.0).strong().color(ping_col));

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.vertical(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(bold_text(
                                fa(&srv.remark),
                                14.0,
                                if is_selected { ACCENT_GOLD } else { TEXT_PRIMARY },
                            ));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{}:{}  ·  {}",
                                    srv.address, srv.port, srv.network
                                ))
                                .size(11.5)
                                .color(TEXT_MUTED),
                            );
                            if srv.subscription_id.is_some() {
                                ui.label(
                                    RichText::new(fa(&srv.subscription_name))
                                        .size(11.0)
                                        .color(ACCENT_CYAN),
                                );
                            }
                        });
                    });
                });
            });
        })
        .response;

    if delete_clicked {
        actions.push(UiAction::DeleteServer(srv.id.clone()));
        return;
    }

    let select_rect = Rect::from_min_max(
        Pos2::new(resp.rect.left() + 38.0, resp.rect.top()),
        resp.rect.max,
    );
    let card_interact = ui.interact(
        select_rect,
        ui.id().with(("srv_card", &srv.id)),
        Sense::click(),
    );
    if card_interact.double_clicked() {
        actions.push(UiAction::ConnectServer(srv.id.clone()));
    } else if card_interact.clicked() {
        actions.push(UiAction::SelectServer(srv.id.clone()));
    }

    if card_interact.hovered() {
        ui.painter().rect_stroke(
            resp.rect,
            CornerRadius::same(10),
            Stroke::new(1.0_f32, ACCENT_CYAN),
            StrokeKind::Inside,
        );
    }
}

fn protocol_color(p: Protocol) -> Color32 {
    match p {
        Protocol::Vless => ACCENT_CYAN,
        Protocol::Vmess => ACCENT_GOLD,
        Protocol::Trojan => STATUS_GREEN,
        Protocol::Shadowsocks => Color32::from_rgb(179, 146, 240),
    }
}

fn render_import_modal(
    ctx: &egui::Context,
    state: &mut UiState,
    actions: &mut Vec<UiAction>,
) {
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("import_backdrop"))
        .fixed_pos(screen.min)
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            let resp = ui.allocate_response(screen.size(), Sense::click());
            ui.painter().rect_filled(
                screen,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(4, 6, 12, 185),
            );
            if resp.clicked() && !state.busy_subscription {
                state.show_import_modal = false;
            }
        });

    egui::Window::new("import_window")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(490.0, 310.0))
        .frame(
            Frame::new()
                .fill(CARD_SLATE)
                .stroke(Stroke::new(1.2_f32, ACCENT_GOLD))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(18)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("X").size(12.0).color(TEXT_MUTED))
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE),
                    )
                    .clicked()
                    && !state.busy_subscription
                {
                    state.show_import_modal = false;
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(bold_text(fa("افزودن کانفیگ یا اشتراک"), 15.5, ACCENT_GOLD));
                });
            });

            ui.add_space(10.0);

            ui.horizontal(|ui| {
                group_tab_button(
                    ui,
                    &fa("لینک اشتراک (Subscription)"),
                    state.import_tab == ImportTab::SubscriptionUrl,
                    || state.import_tab = ImportTab::SubscriptionUrl,
                );
                group_tab_button(
                    ui,
                    &fa("لینک تکی / متنی"),
                    state.import_tab == ImportTab::SingleLinks,
                    || state.import_tab = ImportTab::SingleLinks,
                );
            });

            ui.add_space(10.0);

            match state.import_tab {
                ImportTab::SingleLinks => {
                    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                        ui.label(
                            RichText::new(fa(
                                "لینک‌های vless / vmess / trojan / ss را وارد کنید:",
                            ))
                            .size(12.0)
                            .color(TEXT_MUTED),
                        );
                    });
                    ui.add_space(6.0);
                    ScrollArea::vertical()
                        .max_height(145.0)
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::multiline(&mut state.import_text)
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(6)
                                    .hint_text("vless://...\nvmess://..."),
                            );
                        });
                    ui.add_space(10.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let submit = egui::Button::new(bold_text(
                            fa("افزودن سرورها"),
                            13.0,
                            BG_OBSIDIAN,
                        ))
                        .fill(ACCENT_CYAN)
                        .min_size(Vec2::new(130.0, 34.0));
                        if ui.add(submit).clicked() {
                            let text = std::mem::take(&mut state.import_text);
                            actions.push(UiAction::ImportLinksText(text));
                            state.show_import_modal = false;
                        }
                    });
                }
                ImportTab::SubscriptionUrl => {
                    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                        ui.label(
                            RichText::new(fa("نام دلخواه اشتراک (اختیاری):"))
                                .size(12.0)
                                .color(TEXT_MUTED),
                        );
                    });
                    ui.add(
                        egui::TextEdit::singleline(&mut state.sub_name_input)
                            .desired_width(f32::INFINITY)
                            .hint_text("My Subscription"),
                    );
                    ui.add_space(8.0);
                    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                        ui.label(
                            RichText::new(fa("آدرس اشتراک (HTTP / HTTPS):"))
                                .size(12.0)
                                .color(TEXT_MUTED),
                        );
                    });
                    ui.add(
                        egui::TextEdit::singleline(&mut state.sub_url_input)
                            .desired_width(f32::INFINITY)
                            .hint_text("https://example.com/sub/..."),
                    );
                    ui.add_space(12.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let btn_text = if state.busy_subscription {
                            fa("در حال دریافت...")
                        } else {
                            fa("دریافت اشتراک")
                        };
                        let submit = egui::Button::new(bold_text(btn_text, 13.0, BG_OBSIDIAN))
                            .fill(ACCENT_GOLD)
                            .min_size(Vec2::new(130.0, 34.0));
                        if ui
                            .add_enabled(!state.busy_subscription, submit)
                            .clicked()
                        {
                            let url = state.sub_url_input.trim().to_string();
                            let name = state.sub_name_input.trim().to_string();
                            if !url.is_empty() {
                                actions.push(UiAction::ImportSubscription { url, name });
                            }
                        }
                    });
                }
            }
        });
}
