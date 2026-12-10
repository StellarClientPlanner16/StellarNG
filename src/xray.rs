use crate::models::{app_dir, Protocol, RoutingMode, ServerConfig};
use serde_json::{json, Value};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

#[cfg(windows)]
use std::os::windows::io::AsRawHandle;
#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct XrayManager {
    child: Mutex<Option<Child>>,
    #[cfg(windows)]
    job_handle: Mutex<Option<isize>>,
}

impl Default for XrayManager {
    fn default() -> Self {
        Self::new()
    }
}

impl XrayManager {
    pub fn new() -> Self {
        Self {
            child: Mutex::new(None),
            #[cfg(windows)]
            job_handle: Mutex::new(None),
        }
    }

    pub fn xray_exe_path() -> PathBuf {
        app_dir().join("xray.exe")
    }

    pub fn config_path() -> PathBuf {
        app_dir().join("config.json")
    }

    pub fn log_path() -> PathBuf {
        app_dir().join("xray.log")
    }

    pub fn xray_exists() -> bool {
        Self::xray_exe_path().is_file()
    }

    pub fn geo_assets_exist() -> (bool, bool) {
        let dir = app_dir();
        (dir.join("geoip.dat").is_file(), dir.join("geosite.dat").is_file())
    }

    pub fn is_running(&self) -> bool {
        if let Ok(mut guard) = self.child.lock() {
            if let Some(child) = guard.as_mut() {
                match child.try_wait() {
                    Ok(None) => return true,
                    Ok(Some(_)) | Err(_) => {
                        *guard = None;
                        return false;
                    }
                }
            }
        }
        false
    }

    pub fn start(
        &self,
        server: &ServerConfig,
        routing_mode: RoutingMode,
        socks_port: u16,
        http_port: u16,
    ) -> Result<(), String> {
        self.stop();

        let xray_path = Self::xray_exe_path();
        if !xray_path.is_file() {
            return Err(format!(
                "فایل xray.exe در کنار برنامه پیدا نشد:\n{}",
                xray_path.display()
            ));
        }

        let config_path = Self::config_path();
        let config_json = build_xray_config(server, routing_mode, socks_port, http_port, true);
        write_config_file(&config_path, &config_json)?;

        // Pre-validate config with `xray.exe run -test`; if geo files fail to load,
        // automatically retry without geoip/geosite tags so connection still succeeds.
        if let Err(test_err) = test_xray_config(&xray_path, &config_path) {
            if test_err.contains("geosite") || test_err.contains("geoip") {
                let fallback_json =
                    build_xray_config(server, routing_mode, socks_port, http_port, false);
                write_config_file(&config_path, &fallback_json)?;
                test_xray_config(&xray_path, &config_path)?;
            } else {
                return Err(format!("خطا در پیکربندی Xray: {test_err}"));
            }
        }

        let log_path = Self::log_path();
        let log_file = File::create(&log_path).ok();
        let stdout_stdio = log_file
            .as_ref()
            .and_then(|f| f.try_clone().ok())
            .map(Stdio::from)
            .unwrap_or_else(Stdio::null);
        let stderr_stdio = log_file.map(Stdio::from).unwrap_or_else(Stdio::null);

        let mut cmd = Command::new(&xray_path);
        cmd.arg("run")
            .arg("-config")
            .arg(&config_path)
            .current_dir(app_dir())
            .env("XRAY_LOCATION_ASSET", app_dir())
            .stdin(Stdio::null())
            .stdout(stdout_stdio)
            .stderr(stderr_stdio);

        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("خطا در اجرای xray.exe: {e}"))?;

        std::thread::sleep(std::time::Duration::from_millis(160));
        if let Ok(Some(status)) = child.try_wait() {
            let reason = read_last_log_line(&log_path);
            let detail = if reason.is_empty() {
                format!("کد خروج: {}", status.code().unwrap_or(-1))
            } else {
                reason
            };
            return Err(format!("هسته xray.exe بسته شد ({detail})"));
        }

        #[cfg(windows)]
        self.attach_to_kill_job(&child);

        if let Ok(mut guard) = self.child.lock() {
            *guard = Some(child);
        }

        Ok(())
    }

    pub fn stop(&self) {
        if let Ok(mut guard) = self.child.lock() {
            if let Some(mut child) = guard.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }

    #[cfg(windows)]
    fn attach_to_kill_job(&self, child: &Child) {
        use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
        use windows_sys::Win32::System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
            SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };

        unsafe {
            let Ok(mut job_guard) = self.job_handle.lock() else {
                return;
            };
            let job: HANDLE = if let Some(existing) = *job_guard {
                existing as HANDLE
            } else {
                let created = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if created.is_null() {
                    return;
                }
                let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                let ok = SetInformationJobObject(
                    created,
                    JobObjectExtendedLimitInformation,
                    &info as *const _ as *const std::ffi::c_void,
                    std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                );
                if ok == 0 {
                    CloseHandle(created);
                    return;
                }
                *job_guard = Some(created as isize);
                created
            };

            let child_handle = child.as_raw_handle() as HANDLE;
            let _ = AssignProcessToJobObject(job, child_handle);
        }
    }
}

impl Drop for XrayManager {
    fn drop(&mut self) {
        self.stop();
        #[cfg(windows)]
        if let Ok(mut guard) = self.job_handle.lock() {
            if let Some(h) = guard.take() {
                unsafe {
                    windows_sys::Win32::Foundation::CloseHandle(
                        h as windows_sys::Win32::Foundation::HANDLE,
                    );
                }
            }
        }
    }
}

fn write_config_file(path: &Path, config: &Value) -> Result<(), String> {
    let pretty = serde_json::to_string_pretty(config)
        .map_err(|e| format!("خطا در ساخت config.json: {e}"))?;
    std::fs::write(path, pretty).map_err(|e| format!("خطا در ذخیره config.json: {e}"))
}

fn test_xray_config(xray_path: &Path, config_path: &Path) -> Result<(), String> {
    let mut cmd = Command::new(xray_path);
    cmd.arg("run")
        .arg("-test")
        .arg("-config")
        .arg(config_path)
        .current_dir(app_dir())
        .env("XRAY_LOCATION_ASSET", app_dir())
        .stdin(Stdio::null());

    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd
        .output()
        .map_err(|e| format!("خطا در تست xray.exe: {e}"))?;

    if out.status.success() {
        return Ok(());
    }

    let stderr = String::from_utf8_lossy(&out.stderr);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let combined = format!("{stderr}\n{stdout}");
    let last_err = combined
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .map(|l| l.trim().to_string())
        .unwrap_or_else(|| format!("کد خطا: {}", out.status.code().unwrap_or(-1)));
    Err(last_err)
}

fn read_last_log_line(path: &Path) -> String {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|txt| {
            txt.lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .map(|l| l.trim().to_string())
        })
        .unwrap_or_default()
}

/// Checks whether a compiled Xray `.dat` protobuf file contains a given uppercase category tag
/// (field 1 string wire format: `0x0A <len> <ASCII>`).
fn dat_contains_tag(path: &Path, tag_upper: &str) -> bool {
    let Ok(bytes) = std::fs::read(path) else {
        return false;
    };
    let tag_bytes = tag_upper.as_bytes();
    if tag_bytes.is_empty() || tag_bytes.len() > 64 {
        return false;
    }
    let mut needle = Vec::with_capacity(2 + tag_bytes.len());
    needle.push(0x0A);
    needle.push(tag_bytes.len() as u8);
    needle.extend_from_slice(tag_bytes);

    bytes.windows(needle.len()).any(|w| w == needle.as_slice())
}

pub fn build_xray_config(
    server: &ServerConfig,
    routing_mode: RoutingMode,
    socks_port: u16,
    http_port: u16,
    use_geo_assets: bool,
) -> Value {
    let outbound = build_proxy_outbound(server);
    let dir = app_dir();
    let geoip_path = dir.join("geoip.dat");
    let geosite_path = dir.join("geosite.dat");
    let has_geoip = use_geo_assets && geoip_path.is_file();
    let has_geosite = use_geo_assets && geosite_path.is_file();

    let mut rules: Vec<Value> = vec![json!({
        "type": "field",
        "ip": [
            "127.0.0.0/8",
            "10.0.0.0/8",
            "172.16.0.0/12",
            "192.168.0.0/16",
            "::1/128",
            "fc00::/7",
            "fe80::/10"
        ],
        "outboundTag": "direct"
    })];

    if has_geoip && dat_contains_tag(&geoip_path, "PRIVATE") {
        rules.push(json!({
            "type": "field",
            "ip": ["geoip:private"],
            "outboundTag": "direct"
        }));
    }

    if routing_mode == RoutingMode::BypassIran {
        rules.push(json!({
            "type": "field",
            "domain": ["regexp:.*\\.ir$"],
            "outboundTag": "direct"
        }));

        if has_geosite {
            let mut site_tags: Vec<&'static str> = Vec::new();
            // Official XTLS/Xray-core geosite.dat uses `category-ir`; Iran-specific dats use `ir`.
            if dat_contains_tag(&geosite_path, "IR") {
                site_tags.push("geosite:ir");
            }
            if dat_contains_tag(&geosite_path, "CATEGORY-IR") {
                site_tags.push("geosite:category-ir");
            }
            if dat_contains_tag(&geosite_path, "PRIVATE") {
                site_tags.push("geosite:private");
            }
            if !site_tags.is_empty() {
                rules.push(json!({
                    "type": "field",
                    "domain": site_tags,
                    "outboundTag": "direct"
                }));
            }
        }

        if has_geoip && dat_contains_tag(&geoip_path, "IR") {
            rules.push(json!({
                "type": "field",
                "ip": ["geoip:ir"],
                "outboundTag": "direct"
            }));
        }
    }

    json!({
        "log": {
            "loglevel": "warning"
        },
        "inbounds": [
            {
                "tag": "socks-in",
                "listen": "127.0.0.1",
                "port": socks_port,
                "protocol": "socks",
                "settings": {
                    "auth": "noauth",
                    "udp": true
                },
                "sniffing": {
                    "enabled": true,
                    "destOverride": ["http", "tls", "quic"]
                }
            },
            {
                "tag": "http-in",
                "listen": "127.0.0.1",
                "port": http_port,
                "protocol": "http",
                "sniffing": {
                    "enabled": true,
                    "destOverride": ["http", "tls", "quic"]
                }
            }
        ],
        "outbounds": [
            outbound,
            {
                "tag": "direct",
                "protocol": "freedom"
            },
            {
                "tag": "block",
                "protocol": "blackhole"
            }
        ],
        "routing": {
            "domainStrategy": "IPIfNonMatch",
            "rules": rules
        }
    })
}

fn build_proxy_outbound(s: &ServerConfig) -> Value {
    let stream_settings = build_stream_settings(s);

    match s.protocol {
        Protocol::Vless => {
            let mut user = json!({
                "id": s.uuid_or_password,
                "encryption": s.encryption.clone().unwrap_or_else(|| "none".to_string()),
            });
            // Xray rejects `flow` on non-TCP transports (e.g. xhttp, ws, grpc).
            let allow_flow = matches!(s.network.as_str(), "tcp" | "raw");
            if allow_flow {
                if let Some(flow) = &s.flow {
                    if !flow.is_empty() {
                        user["flow"] = json!(flow);
                    }
                }
            }
            json!({
                "tag": "proxy",
                "protocol": "vless",
                "settings": {
                    "vnext": [{
                        "address": s.address,
                        "port": s.port,
                        "users": [user]
                    }]
                },
                "streamSettings": stream_settings
            })
        }
        Protocol::Vmess => json!({
            "tag": "proxy",
            "protocol": "vmess",
            "settings": {
                "vnext": [{
                    "address": s.address,
                    "port": s.port,
                    "users": [{
                        "id": s.uuid_or_password,
                        "alterId": 0,
                        "security": s.encryption.clone().unwrap_or_else(|| "auto".to_string())
                    }]
                }]
            },
            "streamSettings": stream_settings
        }),
        Protocol::Trojan => json!({
            "tag": "proxy",
            "protocol": "trojan",
            "settings": {
                "servers": [{
                    "address": s.address,
                    "port": s.port,
                    "password": s.uuid_or_password
                }]
            },
            "streamSettings": stream_settings
        }),
        Protocol::Shadowsocks => json!({
            "tag": "proxy",
            "protocol": "shadowsocks",
            "settings": {
                "servers": [{
                    "address": s.address,
                    "port": s.port,
                    "method": s.method.clone().unwrap_or_else(|| "aes-256-gcm".to_string()),
                    "password": s.uuid_or_password
                }]
            },
            "streamSettings": stream_settings
        }),
    }
}

fn build_stream_settings(s: &ServerConfig) -> Value {
    let net = s.network.as_str();
    let mut stream = json!({
        "network": net,
        "security": s.security,
    });

    match net {
        "ws" => {
            let mut ws = json!({
                "path": s.path.clone().unwrap_or_else(|| "/".to_string())
            });
            if let Some(host) = &s.host {
                if !host.is_empty() {
                    ws["headers"] = json!({ "Host": host });
                }
            }
            stream["wsSettings"] = ws;
        }
        "grpc" => {
            stream["grpcSettings"] = json!({
                "serviceName": s.service_name.clone().unwrap_or_default()
            });
        }
        "httpupgrade" => {
            let mut hu = json!({
                "path": s.path.clone().unwrap_or_else(|| "/".to_string())
            });
            if let Some(host) = &s.host {
                if !host.is_empty() {
                    hu["host"] = json!(host);
                }
            }
            stream["httpupgradeSettings"] = hu;
        }
        "xhttp" | "splithttp" => {
            let mut xh = json!({
                "path": s.path.clone().unwrap_or_else(|| "/".to_string()),
                "mode": s.xhttp_mode.clone().unwrap_or_else(|| "auto".to_string()),
            });
            if let Some(host) = &s.host {
                if !host.is_empty() {
                    xh["host"] = json!(host);
                }
            }
            if let Some(extra_raw) = &s.xhttp_extra {
                if let Ok(extra_val) = serde_json::from_str::<Value>(extra_raw) {
                    xh["extra"] = extra_val;
                }
            }
            stream["xhttpSettings"] = xh;
        }
        "h2" | "http" => {
            let mut h2 = json!({
                "path": s.path.clone().unwrap_or_else(|| "/".to_string())
            });
            if let Some(host) = &s.host {
                if !host.is_empty() {
                    h2["host"] = json!([host]);
                }
            }
            stream["httpSettings"] = h2;
        }
        _ => {
            if s.header_type.as_deref() == Some("http") {
                let host = s.host.clone().unwrap_or_default();
                let path = s.path.clone().unwrap_or_else(|| "/".to_string());
                stream["tcpSettings"] = json!({
                    "header": {
                        "type": "http",
                        "request": {
                            "path": [path],
                            "headers": {
                                "Host": [host]
                            }
                        }
                    }
                });
            }
        }
    }

    if s.security == "tls" {
        let mut tls = json!({
            "allowInsecure": s.allow_insecure
        });
        if let Some(sni) = s.sni.as_ref().or(s.host.as_ref()) {
            if !sni.is_empty() {
                tls["serverName"] = json!(sni);
            }
        }
        if let Some(alpn) = &s.alpn {
            if !alpn.is_empty() {
                tls["alpn"] = json!(alpn);
            }
        }
        if let Some(fp) = &s.fingerprint {
            if !fp.is_empty() {
                tls["fingerprint"] = json!(fp);
            }
        }
        stream["tlsSettings"] = tls;
    } else if s.security == "reality" {
        let mut reality = json!({
            "fingerprint": s.fingerprint.clone().unwrap_or_else(|| "chrome".to_string()),
            "publicKey": s.pbk.clone().unwrap_or_default(),
            "shortId": s.sid.clone().unwrap_or_default(),
            "spiderX": s.spx.clone().unwrap_or_else(|| "/".to_string()),
        });
        if let Some(sni) = &s.sni {
            if !sni.is_empty() {
                reality["serverName"] = json!(sni);
            }
        }
        stream["realitySettings"] = reality;
    }

    stream
}

#[cfg(test)]
mod tests {
    use super::build_xray_config;
    use crate::models::RoutingMode;
    use crate::parser::parse_single_link;

    #[test]
    fn vless_xhttp_omits_flow_and_sets_xhttp_settings() {
        let link = "vless://11111111-1111-1111-1111-111111111111@example.com:443?type=xhttp&security=tls&sni=example.com&host=cdn.example.com&path=%2Fws&mode=packet-up&flow=xtls-rprx-vision#Test";
        let srv = parse_single_link(link, None, "دستی").expect("valid link");
        let cfg = build_xray_config(&srv, RoutingMode::BypassIran, 10808, 10809, false);
        let outbound = &cfg["outbounds"][0];
        assert!(outbound["settings"]["vnext"][0]["users"][0].get("flow").is_none());
        assert_eq!(outbound["streamSettings"]["xhttpSettings"]["mode"], "packet-up");
        assert_eq!(outbound["streamSettings"]["xhttpSettings"]["path"], "/ws");
    }
}
