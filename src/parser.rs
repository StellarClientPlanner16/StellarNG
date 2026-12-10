use crate::models::{Protocol, ServerConfig, Subscription};
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use url::Url;

static ID_COUNTER: AtomicU64 = AtomicU64::new(1);

pub fn next_id(prefix: &str) -> String {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let seq = ID_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}_{ts}_{seq}")
}

pub fn read_clipboard_text() -> Result<String, String> {
    let mut cb = arboard::Clipboard::new().map_err(|e| format!("خطا در دسترسی به کلیپ‌بورد: {e}"))?;
    cb.get_text()
        .map_err(|e| format!("متنی در کلیپ‌بورد یافت نشد: {e}"))
}

pub fn decode_base64_flexible(input: &str) -> Option<Vec<u8>> {
    let cleaned: String = input.trim().chars().filter(|c| !c.is_whitespace()).collect();
    if cleaned.is_empty() {
        return None;
    }
    let stripped = cleaned.trim_end_matches('=');
    STANDARD
        .decode(&cleaned)
        .or_else(|_| STANDARD_NO_PAD.decode(stripped))
        .or_else(|_| URL_SAFE.decode(&cleaned))
        .or_else(|_| URL_SAFE_NO_PAD.decode(stripped))
        .ok()
}

fn decode_base64_str(input: &str) -> Option<String> {
    let bytes = decode_base64_flexible(input)?;
    String::from_utf8(bytes).ok()
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((h << 4) | l);
                i += 3;
                continue;
            }
        }
        if bytes[i] == b'+' {
            out.push(b' ');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn non_empty(s: Option<&String>) -> Option<String> {
    s.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

fn json_str(v: &Value, keys: &[&str]) -> Option<String> {
    for k in keys {
        if let Some(val) = v.get(*k) {
            if let Some(s) = val.as_str() {
                let t = s.trim();
                if !t.is_empty() {
                    return Some(t.to_string());
                }
            } else if let Some(n) = val.as_u64() {
                return Some(n.to_string());
            } else if let Some(n) = val.as_i64() {
                return Some(n.to_string());
            }
        }
    }
    None
}

fn json_port(v: &Value) -> Option<u16> {
    let p = v.get("port")?;
    if let Some(n) = p.as_u64() {
        u16::try_from(n).ok()
    } else if let Some(s) = p.as_str() {
        s.trim().parse::<u16>().ok()
    } else {
        None
    }
}

pub fn parse_configs_from_text(
    input: &str,
    sub_id: Option<&str>,
    sub_name: &str,
) -> Vec<ServerConfig> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    // If the payload doesn't already contain explicit proxy scheme lines, try base64 decoding first.
    let decoded_payload;
    let body = if trimmed.contains("vless://")
        || trimmed.contains("vmess://")
        || trimmed.contains("trojan://")
        || trimmed.contains("ss://")
    {
        trimmed
    } else if let Some(dec) = decode_base64_str(trimmed) {
        decoded_payload = dec;
        decoded_payload.as_str()
    } else {
        trimmed
    };

    let mut servers = Vec::new();
    for raw_line in body.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        if let Some(srv) = parse_single_link(line, sub_id, sub_name) {
            servers.push(srv);
        }
    }
    servers
}

pub fn parse_single_link(
    link: &str,
    sub_id: Option<&str>,
    sub_name: &str,
) -> Option<ServerConfig> {
    let link = link.trim();
    if link.starts_with("vless://") {
        parse_vless_or_trojan(link, Protocol::Vless, sub_id, sub_name)
    } else if link.starts_with("trojan://") {
        parse_vless_or_trojan(link, Protocol::Trojan, sub_id, sub_name)
    } else if link.starts_with("vmess://") {
        parse_vmess(link, sub_id, sub_name)
    } else if link.starts_with("ss://") {
        parse_ss(link, sub_id, sub_name)
    } else {
        None
    }
}

fn parse_vless_or_trojan(
    link: &str,
    protocol: Protocol,
    sub_id: Option<&str>,
    sub_name: &str,
) -> Option<ServerConfig> {
    let url = Url::parse(link).ok()?;
    let address = url.host_str()?.trim_matches(['[', ']']).to_string();
    let port = url.port().unwrap_or(443);
    let uuid_or_password = percent_decode(url.username());
    if address.is_empty() || uuid_or_password.is_empty() {
        return None;
    }

    let params: HashMap<String, String> = url
        .query_pairs()
        .map(|(k, v)| (k.to_lowercase(), v.into_owned()))
        .collect();

    let remark = url
        .fragment()
        .map(percent_decode)
        .filter(|r| !r.trim().is_empty())
        .unwrap_or_else(|| format!("{address}:{port}"));

    let network = params
        .get("type")
        .map(|s| s.to_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "tcp".to_string());

    let default_sec = if protocol == Protocol::Trojan {
        "tls"
    } else {
        "none"
    };
    let security = params
        .get("security")
        .map(|s| s.to_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| default_sec.to_string());

    let allow_insecure = params
        .get("allowinsecure")
        .or_else(|| params.get("insecure"))
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);

    let alpn = non_empty(params.get("alpn")).map(|a| {
        a.split(',')
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty())
            .collect::<Vec<_>>()
    });

    Some(ServerConfig {
        id: next_id("srv"),
        subscription_id: sub_id.map(str::to_string),
        subscription_name: sub_name.to_string(),
        protocol,
        remark,
        address,
        port,
        uuid_or_password,
        flow: non_empty(params.get("flow")),
        encryption: non_empty(params.get("encryption")),
        method: None,
        network,
        security,
        sni: non_empty(params.get("sni")).or_else(|| non_empty(params.get("servername"))),
        alpn,
        fingerprint: non_empty(params.get("fp")),
        allow_insecure,
        host: non_empty(params.get("host")),
        path: non_empty(params.get("path")),
        service_name: non_empty(params.get("servicename")),
        header_type: non_empty(params.get("headertype")),
        pbk: non_empty(params.get("pbk")),
        sid: non_empty(params.get("sid")),
        spx: non_empty(params.get("spx")),
        xhttp_mode: non_empty(params.get("mode")),
        xhttp_extra: non_empty(params.get("extra")),
        ping: Default::default(),
    })
}

fn parse_vmess(link: &str, sub_id: Option<&str>, sub_name: &str) -> Option<ServerConfig> {
    let encoded = link.strip_prefix("vmess://")?.trim();
    // Handle standard base64 JSON format used by v2rayN
    if let Some(json_text) = decode_base64_str(encoded) {
        if let Ok(v) = serde_json::from_str::<Value>(&json_text) {
            let address = json_str(&v, &["add", "address"])?;
            let port = json_port(&v).unwrap_or(443);
            let uuid = json_str(&v, &["id"])?;
            let remark = json_str(&v, &["ps", "remark"]).unwrap_or_else(|| format!("{address}:{port}"));
            let network = json_str(&v, &["net"])
                .map(|s| s.to_lowercase())
                .unwrap_or_else(|| "tcp".to_string());
            let security = json_str(&v, &["tls"])
                .map(|s| {
                    if s.eq_ignore_ascii_case("tls") {
                        "tls".to_string()
                    } else {
                        "none".to_string()
                    }
                })
                .unwrap_or_else(|| "none".to_string());

            let alpn = json_str(&v, &["alpn"]).map(|a| {
                a.split(',')
                    .map(|p| p.trim().to_string())
                    .filter(|p| !p.is_empty())
                    .collect()
            });

            let allow_insecure = v
                .get("allowInsecure")
                .or_else(|| v.get("skip-cert-verify"))
                .map(|val| val.as_bool().unwrap_or(false) || val.as_u64() == Some(1))
                .unwrap_or(false);

            return Some(ServerConfig {
                id: next_id("srv"),
                subscription_id: sub_id.map(str::to_string),
                subscription_name: sub_name.to_string(),
                protocol: Protocol::Vmess,
                remark,
                address,
                port,
                uuid_or_password: uuid,
                flow: None,
                encryption: json_str(&v, &["scy", "security"]).or_else(|| Some("auto".to_string())),
                method: None,
                network,
                security,
                sni: json_str(&v, &["sni"]).or_else(|| json_str(&v, &["host"])),
                alpn,
                fingerprint: json_str(&v, &["fp"]),
                allow_insecure,
                host: json_str(&v, &["host"]),
                path: json_str(&v, &["path"]),
                service_name: json_str(&v, &["path"]),
                header_type: json_str(&v, &["type"]),
                pbk: None,
                sid: None,
                spx: None,
                xhttp_mode: None,
                xhttp_extra: None,
                ping: Default::default(),
            });
        }
    }

    // Fallback: URL-style vmess://uuid@host:port?...#remark
    parse_vless_or_trojan(link, Protocol::Vmess, sub_id, sub_name)
}

fn parse_ss(link: &str, sub_id: Option<&str>, sub_name: &str) -> Option<ServerConfig> {
    let rest = link.strip_prefix("ss://")?.trim();
    let (main_part, remark_raw) = match rest.split_once('#') {
        Some((m, r)) => (m, Some(r)),
        None => (rest, None),
    };

    // Strip optional plugin query (?plugin=...)
    let main_no_query = main_part.split_once('?').map(|(a, _)| a).unwrap_or(main_part);

    let (method, password, address, port) = if let Some((userinfo, hostport)) = main_no_query.split_once('@') {
        // SIP002: base64(method:password)@host:port or plain method:password@host:port
        let creds = decode_base64_str(userinfo).unwrap_or_else(|| percent_decode(userinfo));
        let (m, p) = creds.split_once(':')?;
        let (host, port) = split_host_port(hostport)?;
        (m.to_string(), p.to_string(), host, port)
    } else {
        // Legacy: base64(method:password@host:port)
        let decoded = decode_base64_str(main_no_query)?;
        let (creds, hostport) = decoded.rsplit_once('@')?;
        let (m, p) = creds.split_once(':')?;
        let (host, port) = split_host_port(hostport)?;
        (m.to_string(), p.to_string(), host, port)
    };

    let remark = remark_raw
        .map(percent_decode)
        .filter(|r| !r.trim().is_empty())
        .unwrap_or_else(|| format!("{address}:{port}"));

    Some(ServerConfig {
        id: next_id("srv"),
        subscription_id: sub_id.map(str::to_string),
        subscription_name: sub_name.to_string(),
        protocol: Protocol::Shadowsocks,
        remark,
        address,
        port,
        uuid_or_password: password,
        flow: None,
        encryption: None,
        method: Some(method),
        network: "tcp".to_string(),
        security: "none".to_string(),
        sni: None,
        alpn: None,
        fingerprint: None,
        allow_insecure: false,
        host: None,
        path: None,
        service_name: None,
        header_type: None,
        pbk: None,
        sid: None,
        spx: None,
        xhttp_mode: None,
        xhttp_extra: None,
        ping: Default::default(),
    })
}

fn split_host_port(hostport: &str) -> Option<(String, u16)> {
    let s = hostport.trim().trim_end_matches('/');
    if let Some(after_bracket) = s.strip_prefix('[') {
        let (host, rest) = after_bracket.split_once(']')?;
        let port = rest.strip_prefix(':')?.parse::<u16>().ok()?;
        Some((host.to_string(), port))
    } else {
        let (host, port_str) = s.rsplit_once(':')?;
        let port = port_str.parse::<u16>().ok()?;
        Some((host.to_string(), port))
    }
}

pub async fn fetch_subscription(
    url: &str,
    existing_id: Option<String>,
    preferred_name: Option<String>,
) -> Result<(Subscription, Vec<ServerConfig>), String> {
    let parsed = Url::parse(url.trim()).map_err(|_| "آدرس اشتراک معتبر نیست.".to_string())?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return Err("لینک اشتراک باید با http:// یا https:// شروع شود.".to_string());
    }

    let client = reqwest::Client::builder()
        .user_agent("v2rayN/6.50 StellarNG/0.1")
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| format!("خطا در ساخت کلاینت شبکه: {e}"))?;

    let resp = client
        .get(parsed.clone())
        .send()
        .await
        .map_err(|e| format!("خطا در دریافت اشتراک: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("سرور اشتراک کد خطای {} برگرداند.", resp.status()));
    }

    let header_title = resp
        .headers()
        .get("profile-title")
        .and_then(|v| v.to_str().ok())
        .and_then(|raw| {
            let trimmed = raw.trim();
            if let Some(b64) = trimmed.strip_prefix("base64:") {
                decode_base64_str(b64)
            } else {
                Some(percent_decode(trimmed))
            }
        })
        .filter(|s| !s.trim().is_empty());

    let sub_name = preferred_name
        .filter(|s| !s.trim().is_empty())
        .or(header_title)
        .or_else(|| parsed.host_str().map(str::to_string))
        .unwrap_or_else(|| "اشتراک".to_string());

    let body = resp
        .text()
        .await
        .map_err(|e| format!("خطا در خواندن پاسخ اشتراک: {e}"))?;

    let sub_id = existing_id.unwrap_or_else(|| next_id("sub"));
    let servers = parse_configs_from_text(&body, Some(&sub_id), &sub_name);
    if servers.is_empty() {
        return Err("هیچ سرور معتبری در لینک اشتراک یافت نشد.".to_string());
    }

    let sub = Subscription {
        id: sub_id,
        name: sub_name,
        url: parsed.to_string(),
        updated_at: Some(format!("{} سرور", servers.len())),
    };

    Ok((sub, servers))
}
