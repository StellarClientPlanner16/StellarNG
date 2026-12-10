#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod models;
mod parser;
mod persian;
mod pinger;
mod sysproxy;
mod tray;
mod ui;
mod xray;

use crate::models::{AppData, PingState, RoutingMode, ServerConfig, Subscription};
use crate::pinger::{measure_proxy_real_delay, sort_servers_by_latency, spawn_test_all, PingUpdate};
use crate::tray::{hide_to_tray, init_tray, show_from_tray, TrayCommand, TrayHandle};
use crate::ui::{GroupFilter, UiAction, UiState};
use crate::xray::XrayManager;
use eframe::egui::{self, ViewportCommand};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::runtime::Runtime;
use tokio::sync::mpsc as tokio_mpsc;

enum BgEvent {
    SubscriptionImported(Result<(Subscription, Vec<ServerConfig>), String>),
    AllSubscriptionsRefreshed(Vec<Result<(Subscription, Vec<ServerConfig>), String>>),
    ActiveProxyDelay(PingState),
}

struct StellarApp {
    rt: Runtime,
    data: AppData,
    xray: XrayManager,
    ui_state: UiState,
    hwnd_raw: isize,
    minimized_flag: Arc<AtomicBool>,
    tray: TrayHandle,
    ping_tx: tokio_mpsc::UnboundedSender<PingUpdate>,
    ping_rx: tokio_mpsc::UnboundedReceiver<PingUpdate>,
    bg_tx: tokio_mpsc::UnboundedSender<BgEvent>,
    bg_rx: tokio_mpsc::UnboundedReceiver<BgEvent>,
    pending_pings: usize,
    last_delay_check: Instant,
}

impl StellarApp {
    fn new(cc: &eframe::CreationContext<'_>, rt: Runtime) -> Self {
        ui::configure_fonts_and_theme(&cc.egui_ctx);

        let hwnd_raw = cc
            .window_handle()
            .ok()
            .and_then(|wh| match wh.as_raw() {
                RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
                _ => None,
            })
            .unwrap_or(0);

        let minimized_flag = Arc::new(AtomicBool::new(false));
        let tray = init_tray(&cc.egui_ctx, hwnd_raw, Arc::clone(&minimized_flag));

        let (ping_tx, ping_rx) = tokio_mpsc::unbounded_channel();
        let (bg_tx, bg_rx) = tokio_mpsc::unbounded_channel();

        let mut data = AppData::load();
        if data.active_server_id.is_none() {
            data.active_server_id = data.servers.first().map(|s| s.id.clone());
        }

        let ui_state = UiState {
            xray_present: XrayManager::xray_exists(),
            geo_present: XrayManager::geo_assets_exist(),
            ..Default::default()
        };

        Self {
            rt,
            data,
            xray: XrayManager::new(),
            ui_state,
            hwnd_raw,
            minimized_flag,
            tray,
            ping_tx,
            ping_rx,
            bg_tx,
            bg_rx,
            pending_pings: 0,
            last_delay_check: Instant::now(),
        }
    }

    fn selected_server(&self) -> Option<&ServerConfig> {
        self.data
            .active_server_id
            .as_ref()
            .and_then(|id| self.data.servers.iter().find(|s| &s.id == id))
    }

    fn disconnect(&mut self) {
        self.xray.stop();
        if self.data.auto_sysproxy {
            let _ = sysproxy::disable_system_proxy();
        }
        self.ui_state.connected = false;
        self.ui_state.active_proxy_ping = PingState::Untested;
    }

    fn connect_selected(&mut self, ctx: &egui::Context) {
        let Some(srv) = self.selected_server().cloned() else {
            self.ui_state.banner = Some(("لطفاً ابتدا یک سرور انتخاب کنید.".to_string(), true));
            return;
        };

        self.ui_state.xray_present = XrayManager::xray_exists();
        self.ui_state.geo_present = XrayManager::geo_assets_exist();

        match self.xray.start(
            &srv,
            self.data.routing_mode,
            self.data.socks_port,
            self.data.http_port,
        ) {
            Ok(()) => {
                if self.data.auto_sysproxy {
                    if let Err(err) = sysproxy::enable_system_proxy(self.data.http_port) {
                        self.ui_state.banner = Some((err, true));
                    } else {
                        self.ui_state.banner = None;
                    }
                } else {
                    self.ui_state.banner = None;
                }
                self.ui_state.connected = true;
                self.ui_state.active_proxy_ping = PingState::Testing;
                self.last_delay_check = Instant::now();
                self.spawn_active_delay_check(ctx);
                let _ = self.data.save();
            }
            Err(err) => {
                self.disconnect();
                self.ui_state.banner = Some((err, true));
            }
        }
    }

    fn toggle_connect(&mut self, ctx: &egui::Context) {
        if self.ui_state.connected {
            self.disconnect();
        } else {
            self.connect_selected(ctx);
        }
    }

    fn spawn_active_delay_check(&self, ctx: &egui::Context) {
        let http_port = self.data.http_port;
        let tx = self.bg_tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let state = measure_proxy_real_delay(http_port).await;
            let _ = tx.send(BgEvent::ActiveProxyDelay(state));
            ctx.request_repaint();
        });
    }

    fn import_text_configs(&mut self, text: &str) {
        let parsed = parser::parse_configs_from_text(text, None, "دستی");
        if parsed.is_empty() {
            self.ui_state.banner = Some((
                "هیچ لینک معتبری (vless / vmess / trojan / ss) یافت نشد.".to_string(),
                true,
            ));
            return;
        }
        let count = parsed.len();
        self.data.servers.extend(parsed);
        if self.data.active_server_id.is_none() {
            self.data.active_server_id = self.data.servers.first().map(|s| s.id.clone());
        }
        let _ = self.data.save();
        self.ui_state.banner = Some((format!("{count} سرور جدید با موفقیت اضافه شد."), false));
    }

    fn spawn_subscription_import(&mut self, url: String, name: String, ctx: &egui::Context) {
        if self.ui_state.busy_subscription {
            return;
        }
        let existing_id = self
            .data
            .subscriptions
            .iter()
            .find(|s| s.url.eq_ignore_ascii_case(url.trim()))
            .map(|s| s.id.clone());
        let preferred_name = if name.trim().is_empty() {
            None
        } else {
            Some(name.trim().to_string())
        };

        self.ui_state.busy_subscription = true;
        let tx = self.bg_tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let res = parser::fetch_subscription(&url, existing_id, preferred_name).await;
            let _ = tx.send(BgEvent::SubscriptionImported(res));
            ctx.request_repaint();
        });
    }

    fn spawn_refresh_all_subscriptions(&mut self, ctx: &egui::Context) {
        if self.ui_state.busy_subscription || self.data.subscriptions.is_empty() {
            return;
        }
        self.ui_state.busy_subscription = true;
        let subs = self.data.subscriptions.clone();
        let tx = self.bg_tx.clone();
        let ctx = ctx.clone();

        self.rt.spawn(async move {
            let mut results = Vec::with_capacity(subs.len());
            for sub in subs {
                let res =
                    parser::fetch_subscription(&sub.url, Some(sub.id), Some(sub.name)).await;
                results.push(res);
            }
            let _ = tx.send(BgEvent::AllSubscriptionsRefreshed(results));
            ctx.request_repaint();
        });
    }

    fn apply_subscription_result(&mut self, sub: Subscription, servers: Vec<ServerConfig>) {
        // Remove previous servers belonging to this subscription and update metadata
        self.data
            .servers
            .retain(|s| s.subscription_id.as_deref() != Some(sub.id.as_str()));

        if let Some(existing) = self.data.subscriptions.iter_mut().find(|s| s.id == sub.id) {
            *existing = sub.clone();
        } else {
            self.data.subscriptions.push(sub.clone());
        }

        self.data.servers.extend(servers);
        if self
            .data
            .active_server_id
            .as_ref()
            .is_none_or(|id| !self.data.servers.iter().any(|s| &s.id == id))
        {
            self.data.active_server_id = self.data.servers.first().map(|s| s.id.clone());
        }
        let _ = self.data.save();
    }

    fn start_test_all(&mut self, ctx: &egui::Context) {
        if self.data.servers.is_empty() || self.ui_state.testing_pings {
            return;
        }
        for srv in &mut self.data.servers {
            srv.ping = PingState::Testing;
        }
        self.ui_state.testing_pings = true;
        self.pending_pings =
            spawn_test_all(self.rt.handle(), &self.data.servers, self.ping_tx.clone(), ctx.clone());
    }

    fn drain_events(&mut self, ctx: &egui::Context) {
        while let Ok(cmd) = self.tray.rx.try_recv() {
            match cmd {
                TrayCommand::Show => {
                    show_from_tray(self.hwnd_raw, &self.minimized_flag, ctx);
                }
                TrayCommand::QuickConnect => {
                    self.toggle_connect(ctx);
                }
                TrayCommand::Quit => {
                    self.disconnect();
                    let _ = self.data.save();
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }

        while let Ok(update) = self.ping_rx.try_recv() {
            if let Some(srv) = self
                .data
                .servers
                .iter_mut()
                .find(|s| s.id == update.server_id)
            {
                srv.ping = update.state;
            }
            self.pending_pings = self.pending_pings.saturating_sub(1);
            if self.pending_pings == 0 && self.ui_state.testing_pings {
                self.ui_state.testing_pings = false;
                sort_servers_by_latency(&mut self.data.servers);
                let _ = self.data.save();
                self.ui_state.banner = Some((
                    "تست پینگ پایان یافت و سرورها بر اساس کمترین تاخیر مرتب شدند.".to_string(),
                    false,
                ));
            }
        }

        while let Ok(ev) = self.bg_rx.try_recv() {
            match ev {
                BgEvent::SubscriptionImported(res) => {
                    self.ui_state.busy_subscription = false;
                    match res {
                        Ok((sub, servers)) => {
                            let count = servers.len();
                            let name = sub.name.clone();
                            self.apply_subscription_result(sub, servers);
                            self.ui_state.show_import_modal = false;
                            self.ui_state.sub_url_input.clear();
                            self.ui_state.sub_name_input.clear();
                            self.ui_state.banner = Some((
                                format!("اشتراک «{name}» با {count} سرور دریافت شد."),
                                false,
                            ));
                        }
                        Err(err) => {
                            self.ui_state.banner = Some((err, true));
                        }
                    }
                }
                BgEvent::AllSubscriptionsRefreshed(results) => {
                    self.ui_state.busy_subscription = false;
                    let mut total_servers = 0usize;
                    let mut errors = Vec::new();
                    for res in results {
                        match res {
                            Ok((sub, servers)) => {
                                total_servers += servers.len();
                                self.apply_subscription_result(sub, servers);
                            }
                            Err(e) => errors.push(e),
                        }
                    }
                    if errors.is_empty() {
                        self.ui_state.banner = Some((
                            format!("تمام اشتراک‌ها با {total_servers} سرور به‌روزرسانی شدند."),
                            false,
                        ));
                    } else {
                        self.ui_state.banner = Some((errors.join(" | "), true));
                    }
                }
                BgEvent::ActiveProxyDelay(ping) => {
                    if self.ui_state.connected {
                        self.ui_state.active_proxy_ping = ping;
                    }
                }
            }
        }
    }

    fn handle_actions(&mut self, actions: Vec<UiAction>, ctx: &egui::Context) {
        for action in actions {
            match action {
                UiAction::ToggleConnect => self.toggle_connect(ctx),
                UiAction::SelectServer(id) => {
                    self.data.active_server_id = Some(id);
                    let _ = self.data.save();
                }
                UiAction::ConnectServer(id) => {
                    self.data.active_server_id = Some(id);
                    self.connect_selected(ctx);
                }
                UiAction::DeleteServer(id) => {
                    if self.ui_state.connected
                        && self.data.active_server_id.as_deref() == Some(id.as_str())
                    {
                        self.disconnect();
                    }
                    self.data.servers.retain(|s| s.id != id);
                    if self.data.active_server_id.as_deref() == Some(id.as_str()) {
                        self.data.active_server_id =
                            self.data.servers.first().map(|s| s.id.clone());
                    }
                    let _ = self.data.save();
                }
                UiAction::DeleteSubscription(sub_id) => {
                    let active_belongs = self
                        .selected_server()
                        .and_then(|s| s.subscription_id.as_deref())
                        == Some(sub_id.as_str());
                    if self.ui_state.connected && active_belongs {
                        self.disconnect();
                    }
                    self.data.subscriptions.retain(|s| s.id != sub_id);
                    self.data
                        .servers
                        .retain(|s| s.subscription_id.as_deref() != Some(sub_id.as_str()));
                    if self.ui_state.filter == GroupFilter::Subscription(sub_id) {
                        self.ui_state.filter = GroupFilter::All;
                    }
                    if self
                        .data
                        .active_server_id
                        .as_ref()
                        .is_none_or(|id| !self.data.servers.iter().any(|s| &s.id == id))
                    {
                        self.data.active_server_id =
                            self.data.servers.first().map(|s| s.id.clone());
                    }
                    let _ = self.data.save();
                }
                UiAction::SetRoutingMode(mode) => {
                    if self.data.routing_mode != mode {
                        self.data.routing_mode = mode;
                        let _ = self.data.save();
                        if self.ui_state.connected {
                            self.connect_selected(ctx);
                        }
                    }
                }
                UiAction::ToggleAutoSysproxy(enabled) => {
                    self.data.auto_sysproxy = enabled;
                    let _ = self.data.save();
                    if self.ui_state.connected {
                        if enabled {
                            if let Err(e) = sysproxy::enable_system_proxy(self.data.http_port) {
                                self.ui_state.banner = Some((e, true));
                            }
                        } else if let Err(e) = sysproxy::disable_system_proxy() {
                            self.ui_state.banner = Some((e, true));
                        }
                    }
                }
                UiAction::ImportClipboard => match parser::read_clipboard_text() {
                    Ok(text) => {
                        let trimmed = text.trim();
                        if !trimmed.contains('\n')
                            && (trimmed.starts_with("http://") || trimmed.starts_with("https://"))
                        {
                            self.spawn_subscription_import(
                                trimmed.to_string(),
                                String::new(),
                                ctx,
                            );
                        } else {
                            self.import_text_configs(trimmed);
                        }
                    }
                    Err(err) => {
                        self.ui_state.banner = Some((err, true));
                    }
                },
                UiAction::ImportLinksText(text) => self.import_text_configs(&text),
                UiAction::ImportSubscription { url, name } => {
                    self.spawn_subscription_import(url, name, ctx);
                }
                UiAction::RefreshAllSubscriptions => {
                    self.spawn_refresh_all_subscriptions(ctx);
                }
                UiAction::TestAllPings => self.start_test_all(ctx),
                UiAction::MinimizeToTray => {
                    hide_to_tray(self.hwnd_raw, &self.minimized_flag);
                }
                UiAction::MinimizeTaskbar => {
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                }
                UiAction::QuitApp => {
                    self.disconnect();
                    let _ = self.data.save();
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }
    }
}

impl eframe::App for StellarApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_events(ctx);

        // Pause egui rendering completely when minimized to system tray (~0% CPU)
        if self.minimized_flag.load(Ordering::SeqCst) {
            return;
        }

        if self.ui_state.connected {
            if !self.xray.is_running() {
                self.disconnect();
                self.ui_state.banner = Some((
                    "ارتباط با هسته xray.exe قطع شد.".to_string(),
                    true,
                ));
            } else if self.last_delay_check.elapsed() >= Duration::from_secs(20) {
                self.last_delay_check = Instant::now();
                self.spawn_active_delay_check(ctx);
            }
            ctx.request_repaint_after(Duration::from_secs(5));
        }

        let actions = ui::render_root_ui(ctx, &self.data, &mut self.ui_state);
        self.handle_actions(actions, ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.xray.stop();
        let _ = sysproxy::disable_system_proxy();
        let _ = self.data.save();
    }
}

fn main() -> eframe::Result<()> {
    let _ = rustls::crypto::ring::default_provider().install_default();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("Failed to initialize Tokio runtime");

    let (rgba, width, height) = tray::build_window_icon_rgba();
    let viewport = egui::ViewportBuilder::default()
        .with_title("StellarNG")
        .with_inner_size([560.0, 720.0])
        .with_min_inner_size([480.0, 560.0])
        .with_decorations(false)
        .with_icon(Arc::new(egui::IconData {
            rgba,
            width,
            height,
        }));

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "StellarNG",
        native_options,
        Box::new(move |cc| Ok(Box::new(StellarApp::new(cc, rt)))),
    )
}
