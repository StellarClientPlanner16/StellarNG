use crate::models::{PingState, ServerConfig};
use eframe::egui;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::runtime::Handle;
use tokio::sync::{mpsc, Semaphore};
use tokio::time::timeout;

#[derive(Debug, Clone)]
pub struct PingUpdate {
    pub server_id: String,
    pub state: PingState,
}

const MAX_CONCURRENT_PINGS: usize = 24;
const TCP_PING_TIMEOUT: Duration = Duration::from_secs(3);

pub fn spawn_test_all(
    rt: &Handle,
    servers: &[ServerConfig],
    tx: mpsc::UnboundedSender<PingUpdate>,
    ctx: egui::Context,
) -> usize {
    let total = servers.len();
    if total == 0 {
        return 0;
    }

    let sem = Arc::new(Semaphore::new(MAX_CONCURRENT_PINGS));
    for srv in servers {
        let id = srv.id.clone();
        let addr = srv.address.clone();
        let port = srv.port;
        let tx = tx.clone();
        let ctx = ctx.clone();
        let sem = Arc::clone(&sem);

        rt.spawn(async move {
            let Ok(_permit) = sem.acquire().await else {
                return;
            };
            let state = tcp_ping(&addr, port).await;
            let _ = tx.send(PingUpdate {
                server_id: id,
                state,
            });
            ctx.request_repaint();
        });
    }

    total
}

pub async fn tcp_ping(host: &str, port: u16) -> PingState {
    let target = if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    };

    let start = Instant::now();
    match timeout(TCP_PING_TIMEOUT, TcpStream::connect(&target)).await {
        Ok(Ok(stream)) => {
            drop(stream);
            let ms = start.elapsed().as_millis().max(1) as u32;
            PingState::Ok(ms)
        }
        _ => PingState::Failed,
    }
}

pub async fn measure_proxy_real_delay(http_port: u16) -> PingState {
    let start = Instant::now();
    let fut = async {
        let mut stream = TcpStream::connect(("127.0.0.1", http_port)).await.ok()?;
        let req = b"GET http://cp.cloudflare.com/generate_204 HTTP/1.1\r\nHost: cp.cloudflare.com\r\nConnection: close\r\n\r\n";
        stream.write_all(req).await.ok()?;
        let mut buf = [0u8; 64];
        let n = stream.read(&mut buf).await.ok()?;
        if n == 0 {
            return None;
        }
        let head = std::str::from_utf8(&buf[..n]).ok()?;
        if head.starts_with("HTTP/1.1 204") || head.starts_with("HTTP/1.0 204") || head.starts_with("HTTP/1.1 200") {
            Some(start.elapsed().as_millis().max(1) as u32)
        } else {
            None
        }
    };

    match timeout(Duration::from_secs(5), fut).await {
        Ok(Some(ms)) => PingState::Ok(ms),
        _ => PingState::Failed,
    }
}

pub fn sort_servers_by_latency(servers: &mut [ServerConfig]) {
    servers.sort_by_key(|s| s.ping.sort_key());
}
