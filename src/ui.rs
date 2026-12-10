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
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(34, 44, 66); // #222C42
pub const ACCENT_GOLD: Color32 = Color32::from_rgb(212, 175, 55); // #D4AF37
pub const ACCENT_CYAN: Color32 = Color32::from_rgb(0, 229, 255); // #00E5FF
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(232, 238, 245);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(139, 152, 172);
pub const STATUS_GREEN: Color32 = Color32::from_rgb(56, 211, 153);
pub const STATUS_RED: Color32 = Color32::from_rgb(248, 81, 73);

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
        "vazirmatn".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/Vazirmatn-Regular.ttf"
        ))),
    );
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "vazirmatn".to_owned());
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .push("vazirmatn".to_owned());
    ctx.set_fonts(fonts);

    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = BG_OBSIDIAN;
    visuals.panel_fill = BG_OBSIDIAN;
    visuals.faint_bg_color = CARD_SLATE;
    visuals.extreme_bg_color = Color32::from_rgb(7, 10, 18);
    visuals.widgets.noninteractive.bg_fill = CARD_SLATE;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.inactive.bg_fill = CARD_SLATE;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.hovered.bg_fill = CARD_HOVER;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, ACCENT_CYAN);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT_CYAN);
    visuals.widgets.active.bg_fill = Color32::from_rgb(30, 42, 64);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, ACCENT_GOLD);
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(0, 229, 255, 45);
    visuals.selection.stroke = Stroke::new(1.0, ACCENT_CYAN);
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
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(0));

    egui::CentralPanel::default()
        .frame(root_frame)
        .show(ctx, |ui| {
            render_title_bar(ui, ctx, state, &mut actions);

            let content_frame = Frame::new().inner_margin(Margin::symmetric(14, 10));
            content_frame.show(ui, |ui| {
                if !state.xray_present {
                    render_alert_banner(
                        ui,
                        "هشدار: فایل xray.exe در کنار StellarNG.exe یافت نشد. لطفاً xray.exe و geoip.dat / geosite.dat را در پوشه برنامه قرار دهید.",
                        true,
                        None,
                    );
                    ui.add_space(8.0);
                } else if let Some((msg, is_err)) = state.banner.clone() {
                    let mut dismiss = false;
                    render_alert_banner(ui, &msg, is_err, Some(&mut dismiss));
                    if dismiss {
                        state.banner = None;
                    }
                    ui.add_space(8.0);
                }

                render_connection_card(ui, data, state, &mut actions);
                ui.add_space(10.0);
                render_toolbar(ui, data, state, &mut actions);
                ui.add_space(10.0);
                render_group_tabs(ui, data, state, &mut actions);
                ui.add_space(8.0);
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
    let bar_height = 42.0;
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
        Stroke::new(1.0, BORDER_SUBTLE),
    );

    // Drag region excludes the right-side window control buttons
    let buttons_width = 112.0;
    let drag_rect = Rect::from_min_max(
        rect.min,
        Pos2::new((rect.right() - buttons_width).max(rect.left()), rect.bottom()),
    );
    let drag_resp = ui.interact(drag_rect, ui.id().with("titlebar_drag"), Sense::click_and_drag());
    if drag_resp.is_pointer_button_down_on() {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }

    // Custom painted StellarNG emblem on the left
    let icon_center = Pos2::new(rect.left() + 22.0, rect.center().y);
    painter.circle_stroke(icon_center, 9.0, Stroke::new(1.6, ACCENT_GOLD));
    painter.circle_filled(icon_center, 3.5, ACCENT_CYAN);

    painter.text(
        Pos2::new(rect.left() + 38.0, rect.center().y),
        Align2::LEFT_CENTER,
        "StellarNG",
        FontId::proportional(15.5),
        TEXT_PRIMARY,
    );

    let status_dot_color = if state.connected {
        STATUS_GREEN
    } else if state.xray_present {
        ACCENT_GOLD
    } else {
        STATUS_RED
    };
    let status_label = if state.connected {
        fa("متصل")
    } else {
        fa("آماده")
    };
    painter.circle_filled(
        Pos2::new(rect.left() + 124.0, rect.center().y),
        4.0,
        status_dot_color,
    );
    painter.text(
        Pos2::new(rect.left() + 133.0, rect.center().y),
        Align2::LEFT_CENTER,
        status_label,
        FontId::proportional(11.5),
        TEXT_MUTED,
    );

    // Window controls on the right
    let btn_rect = Rect::from_min_max(
        Pos2::new(rect.right() - buttons_width, rect.top() + 6.0),
        Pos2::new(rect.right() - 8.0, rect.bottom() - 6.0),
    );
    let mut btn_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(btn_rect)
            .layout(Layout::right_to_left(Align::Center)),
    );
    {
        let ui = &mut btn_ui;
        let close_btn = egui::Button::new(RichText::new("×").size(16.0).color(TEXT_PRIMARY))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE)
            .min_size(Vec2::new(30.0, 28.0));
        if ui
            .add(close_btn)
            .on_hover_text(fa("خروج کامل"))
            .clicked()
        {
            actions.push(UiAction::QuitApp);
        }

        let tray_btn = egui::Button::new(RichText::new("▾").size(14.0).color(ACCENT_CYAN))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE)
            .min_size(Vec2::new(30.0, 28.0));
        if ui
            .add(tray_btn)
            .on_hover_text(fa("کوچک‌کردن در سینی سیستم"))
            .clicked()
        {
            actions.push(UiAction::MinimizeToTray);
        }

        let min_btn = egui::Button::new(RichText::new("—").size(13.0).color(TEXT_MUTED))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE)
            .min_size(Vec2::new(30.0, 28.0));
        if ui
            .add(min_btn)
            .on_hover_text(fa("کوچک‌کردن پنجره"))
            .clicked()
        {
            actions.push(UiAction::MinimizeTaskbar);
        }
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
            Color32::from_rgb(255, 168, 162),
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
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if let Some(d) = dismiss {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("×").size(13.0).color(fg))
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE),
                        )
                        .clicked()
                    {
                        *d = true;
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(fa(msg)).size(12.5).color(fg));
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
        .stroke(Stroke::new(1.2, border_color))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                // Connect / Disconnect button on the left
                let (btn_text, btn_fill, btn_stroke, text_col) = if state.connected {
                    (
                        fa("قطع اتصال"),
                        Color32::from_rgba_unmultiplied(0, 229, 255, 32),
                        ACCENT_CYAN,
                        ACCENT_CYAN,
                    )
                } else {
                    (
                        fa("اتصال"),
                        Color32::from_rgba_unmultiplied(212, 175, 55, 34),
                        ACCENT_GOLD,
                        ACCENT_GOLD,
                    )
                };

                let enabled = state.xray_present && (state.connected || active_server.is_some());
                let connect_btn = egui::Button::new(
                    RichText::new(btn_text).size(15.0).strong().color(text_col),
                )
                .fill(btn_fill)
                .stroke(Stroke::new(1.5, btn_stroke))
                .corner_radius(CornerRadius::same(10))
                .min_size(Vec2::new(124.0, 52.0));

                if ui.add_enabled(enabled, connect_btn).clicked() {
                    actions.push(UiAction::ToggleConnect);
                }

                ui.add_space(12.0);

                // Active server summary & live status (right aligned RTL feel)
                ui.vertical(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let status_badge = if state.connected {
                            RichText::new(fa("متصل به شبکه آزاد"))
                                .size(13.5)
                                .strong()
                                .color(STATUS_GREEN)
                        } else {
                            RichText::new(fa("در انتظار اتصال"))
                                .size(13.5)
                                .strong()
                                .color(ACCENT_GOLD)
                        };
                        ui.label(status_badge);

                        if state.connected {
                            ui.add_space(8.0);
                            let delay_str = match state.active_proxy_ping {
                                PingState::Ok(ms) => format!("{ms} ms"),
                                PingState::Testing => "...".to_string(),
                                PingState::Failed => fa("ناموفق"),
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

                    ui.add_space(4.0);

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some(srv) = active_server {
                            ui.label(
                                RichText::new(fa(&srv.remark))
                                    .size(13.5)
                                    .color(TEXT_PRIMARY),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "[{} · {}:{}]",
                                    srv.protocol.badge(),
                                    srv.address,
                                    srv.port
                                ))
                                .size(11.5)
                                .color(TEXT_MUTED),
                            );
                        } else {
                            ui.label(
                                RichText::new(fa("هنوز سروری انتخاب نشده است"))
                                    .size(12.5)
                                    .color(TEXT_MUTED),
                            );
                        }
                    });
                });
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(8.0);

            // Routing mode + Windows system proxy row
            ui.horizontal_wrapped(|ui| {
                let mut auto_proxy = data.auto_sysproxy;
                if ui
                    .checkbox(
                        &mut auto_proxy,
                        RichText::new(fa(&format!(
                            "پراکسی سیستم ویندوز ({}:{})",
                            "127.0.0.1", data.http_port
                        )))
                        .size(12.0)
                        .color(TEXT_PRIMARY),
                    )
                    .changed()
                {
                    actions.push(UiAction::ToggleAutoSysproxy(auto_proxy));
                }

                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("SOCKS5: {}", data.socks_port))
                        .size(11.5)
                        .color(TEXT_MUTED),
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    for mode in [RoutingMode::BypassIran, RoutingMode::Global] {
                        let selected = data.routing_mode == mode;
                        let fill = if selected {
                            Color32::from_rgba_unmultiplied(0, 229, 255, 28)
                        } else {
                            BG_OBSIDIAN
                        };
                        let stroke = if selected { ACCENT_CYAN } else { BORDER_SUBTLE };
                        let fg = if selected { ACCENT_CYAN } else { TEXT_MUTED };

                        let btn = egui::Button::new(
                            RichText::new(fa(mode.label_fa())).size(11.5).color(fg),
                        )
                        .fill(fill)
                        .stroke(Stroke::new(1.0, stroke))
                        .corner_radius(CornerRadius::same(7));

                        if ui.add(btn).clicked() && !selected {
                            actions.push(UiAction::SetRoutingMode(mode));
                        }
                    }
                });
            });

            if data.routing_mode == RoutingMode::BypassIran && (!state.geo_present.0 || !state.geo_present.1) {
                ui.add_space(4.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(fa(
                            "نکته: فایل‌های geoip.dat یا geosite.dat یافت نشدند؛ فقط دامنه‌های .ir دور زده می‌شوند.",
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
    ui.horizontal_wrapped(|ui| {
        let clip_btn = egui::Button::new(
            RichText::new(fa("خواندن از کلیپ‌بورد"))
                .size(12.5)
                .color(ACCENT_GOLD),
        )
        .fill(CARD_SLATE)
        .stroke(Stroke::new(1.0, ACCENT_GOLD))
        .min_size(Vec2::new(0.0, 32.0));
        if ui.add(clip_btn).clicked() {
            actions.push(UiAction::ImportClipboard);
        }

        let add_btn = egui::Button::new(
            RichText::new(fa("افزودن لینک / اشتراک"))
                .size(12.5)
                .color(ACCENT_CYAN),
        )
        .fill(CARD_SLATE)
        .stroke(Stroke::new(1.0, ACCENT_CYAN))
        .min_size(Vec2::new(0.0, 32.0));
        if ui.add(add_btn).clicked() {
            state.show_import_modal = true;
        }

        let ping_label = if state.testing_pings {
            fa("در حال تست پینگ...")
        } else {
            fa("تست پینگ همه و مرتب‌سازی")
        };
        let ping_btn = egui::Button::new(RichText::new(ping_label).size(12.5).color(TEXT_PRIMARY))
            .fill(CARD_SLATE)
            .stroke(Stroke::new(1.0, BORDER_SUBTLE))
            .min_size(Vec2::new(0.0, 32.0));
        if ui
            .add_enabled(!data.servers.is_empty() && !state.testing_pings, ping_btn)
            .clicked()
        {
            actions.push(UiAction::TestAllPings);
        }

        if !data.subscriptions.is_empty() {
            let sub_label = if state.busy_subscription {
                fa("در حال به‌روزرسانی...")
            } else {
                fa("به‌روزرسانی اشتراک‌ها")
            };
            let sub_btn =
                egui::Button::new(RichText::new(sub_label).size(12.5).color(TEXT_PRIMARY))
                    .fill(CARD_SLATE)
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .min_size(Vec2::new(0.0, 32.0));
            if ui.add_enabled(!state.busy_subscription, sub_btn).clicked() {
                actions.push(UiAction::RefreshAllSubscriptions);
            }
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(fa(&format!("تعداد سرورها: {}", data.servers.len())))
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
                            RichText::new("×").size(12.0).color(STATUS_RED),
                        )
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE);
                        if ui
                            .add(del_sub)
                            .on_hover_text(fa("حذف این اشتراک و سرورهایش"))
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
        .stroke(Stroke::new(1.0, stroke))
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
            .stroke(Stroke::new(1.0, BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(28))
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(fa("هنوز هیچ سروری اضافه نشده است"))
                            .size(15.0)
                            .color(TEXT_PRIMARY),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(fa(
                            "یک لینک vless / vmess / trojan / ss را کپی کرده و روی «خواندن از کلیپ‌بورد» کلیک کنید، یا لینک اشتراک خود را اضافه نمایید.",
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
        .stroke(Stroke::new(if is_selected { 1.3 } else { 1.0 }, border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                // Delete button on the far left (separate non-overlapping hit area)
                let del_btn = egui::Button::new(RichText::new("×").size(14.0).color(TEXT_MUTED))
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::NONE)
                    .min_size(Vec2::new(22.0, 24.0));
                if ui
                    .add(del_btn)
                    .on_hover_text(fa("حذف سرور"))
                    .clicked()
                {
                    delete_clicked = true;
                }

                // Protocol badge
                let proto_col = protocol_color(srv.protocol);
                Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(
                        proto_col.r(),
                        proto_col.g(),
                        proto_col.b(),
                        28,
                    ))
                    .stroke(Stroke::new(1.0, proto_col))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(7, 3))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(srv.protocol.badge())
                                .size(10.5)
                                .strong()
                                .color(proto_col),
                        );
                    });

                ui.add_space(6.0);

                // Ping latency badge
                let (ping_txt, ping_col) = match srv.ping {
                    PingState::Ok(ms) if ms < 200 => (format!("{ms} ms"), STATUS_GREEN),
                    PingState::Ok(ms) if ms < 500 => (format!("{ms} ms"), ACCENT_GOLD),
                    PingState::Ok(ms) => (format!("{ms} ms"), Color32::from_rgb(255, 140, 80)),
                    PingState::Testing => ("...".to_string(), ACCENT_CYAN),
                    PingState::Failed => (fa("خطا"), STATUS_RED),
                    PingState::Untested => ("—".to_string(), TEXT_MUTED),
                };
                ui.label(RichText::new(ping_txt).size(12.0).strong().color(ping_col));

                // Right-aligned remark & host:port
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.vertical(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(fa(&srv.remark))
                                    .size(13.5)
                                    .strong()
                                    .color(if is_selected { ACCENT_GOLD } else { TEXT_PRIMARY }),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{}:{}  •  {}",
                                    srv.address, srv.port, srv.network
                                ))
                                .size(11.0)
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
        Pos2::new(resp.rect.left() + 36.0, resp.rect.top()),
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
            Stroke::new(1.0, ACCENT_CYAN),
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
        .fixed_size(Vec2::new(470.0, 290.0))
        .frame(
            Frame::new()
                .fill(CARD_SLATE)
                .stroke(Stroke::new(1.2, ACCENT_GOLD))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(16)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("×").size(16.0).color(TEXT_MUTED))
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE),
                    )
                    .clicked()
                    && !state.busy_subscription
                {
                    state.show_import_modal = false;
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(fa("افزودن کانفیگ یا اشتراک"))
                            .size(15.0)
                            .strong()
                            .color(ACCENT_GOLD),
                    );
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
                                "لینک‌های vless://, vmess://, trojan://, ss:// را وارد کنید:",
                            ))
                            .size(12.0)
                            .color(TEXT_MUTED),
                        );
                    });
                    ui.add_space(6.0);
                    ScrollArea::vertical()
                        .max_height(135.0)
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
                        let submit = egui::Button::new(
                            RichText::new(fa("افزودن سرورها"))
                                .size(13.0)
                                .strong()
                                .color(BG_OBSIDIAN),
                        )
                        .fill(ACCENT_CYAN)
                        .min_size(Vec2::new(120.0, 32.0));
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
                        let submit = egui::Button::new(
                            RichText::new(btn_text)
                                .size(13.0)
                                .strong()
                                .color(BG_OBSIDIAN),
                        )
                        .fill(ACCENT_GOLD)
                        .min_size(Vec2::new(130.0, 32.0));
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
