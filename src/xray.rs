use crate::models::{app_dir, Protocol, RoutingMode, ServerConfig};
use serde_json::{json, Value};
use std::path::PathBuf;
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

        let config_json = build_xray_config(server, routing_mode, socks_port, http_port);
        let config_path = Self::config_path();
        let pretty = serde_json::to_string_pretty(&config_json)
            .map_err(|e| format!("خطا در ساخت config.json: {e}"))?;
        std::fs::write(&config_path, pretty)
            .map_err(|e| format!("خطا در ذخیره config.json: {e}"))?;

        let mut cmd = Command::new(&xray_path);
        cmd.arg("-config")
            .arg(&config_path)
            .current_dir(app_dir())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("خطا در اجرای xray.exe: {e}"))?;

        // Give xray a moment to bind ports or fail early on invalid config
        std::thread::sleep(std::time::Duration::from_millis(120));
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!(
                "هسته xray.exe بلافاصله بسته شد (کد خروج: {status}). تنظیمات سرور را بررسی کنید."
            ));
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

pub fn build_xray_config(
    server: &ServerConfig,
    routing_mode: RoutingMode,
    socks_port: u16,
    http_port: u16,
) -> Value {
    let outbound = build_proxy_outbound(server);
    let (has_geoip, has_geosite) = XrayManager::geo_assets_exist();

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

    if has_geoip {
        rules.push(json!({
            "type": "field",
            "ip": ["geoip:private"],
            "outboundTag": "direct"
        }));
    }

    if routing_mode == RoutingMode::BypassIran {
        // Always bypass .ir domains even if geosite.dat is absent
        rules.push(json!({
            "type": "field",
            "domain": ["regexp:.*\\.ir$"],
            "outboundTag": "direct"
        }));

        if has_geosite {
            rules.push(json!({
                "type": "field",
                "domain": ["geosite:ir", "geosite:private"],
                "outboundTag": "direct"
            }));
        }
        if has_geoip {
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
            if let Some(flow) = &s.flow {
                if !flow.is_empty() {
                    user["flow"] = json!(flow);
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
                "path": s.path.clone().unwrap_or_else(|| "/".to_string())
            });
            if let Some(host) = &s.host {
                if !host.is_empty() {
                    xh["host"] = json!(host);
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
