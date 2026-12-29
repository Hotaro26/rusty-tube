use gpui_kit::RenderImage;
use smallvec::smallvec;
use image::{Frame, RgbaImage};
use libmpv_sys::{
    mpv_command, mpv_create, mpv_destroy, mpv_end_file_reason_MPV_END_FILE_REASON_EOF,
    mpv_end_file_reason_MPV_END_FILE_REASON_ERROR,
    mpv_error_string, mpv_event_end_file, mpv_event_id_MPV_EVENT_END_FILE,
    mpv_event_id_MPV_EVENT_FILE_LOADED, mpv_event_id_MPV_EVENT_LOG_MESSAGE,
    mpv_event_id_MPV_EVENT_NONE, mpv_event_log_message, mpv_format_MPV_FORMAT_DOUBLE,
    mpv_format_MPV_FORMAT_FLAG, mpv_format_MPV_FORMAT_INT64, mpv_format_MPV_FORMAT_NODE,
    mpv_format_MPV_FORMAT_NODE_ARRAY,
    mpv_format_MPV_FORMAT_STRING, mpv_get_property, mpv_handle, mpv_initialize, mpv_node,
    mpv_node__bindgen_ty_1, mpv_node_list, mpv_render_context,
    mpv_render_context_create, mpv_render_context_free, mpv_render_context_render,
    mpv_render_context_set_update_callback, mpv_render_context_update, mpv_render_param,
    mpv_render_param_type, mpv_render_param_type_MPV_RENDER_PARAM_API_TYPE,
    mpv_render_param_type_MPV_RENDER_PARAM_INVALID, mpv_request_log_messages,
    mpv_set_option_string, mpv_set_property, mpv_set_property_string, mpv_wait_event,
};

const MPV_RENDER_PARAM_SW_SIZE: mpv_render_param_type = 17;
const MPV_RENDER_PARAM_SW_FORMAT: mpv_render_param_type = 18;
const MPV_RENDER_PARAM_SW_STRIDE: mpv_render_param_type = 19;
const MPV_RENDER_PARAM_SW_POINTER: mpv_render_param_type = 20;
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::net::TcpListener;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicI8, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, RwLock, mpsc};
use std::thread;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader as TokioBufReader};

const RENDER_WIDTH: u32 = 1280;
const RENDER_HEIGHT: u32 = 720;

#[derive(Debug, Clone)]
pub struct PlayerSnapshot {
    pub frame: Option<Arc<RenderImage>>,
    pub frame_seq: u64,
    pub is_playing: bool,
    pub is_loading: bool,
    pub is_buffering: bool,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub buffered_secs: f64,
    pub volume: f64,
    pub muted: bool,
    pub speed: f64,
    pub error: Option<String>,
    pub eof_seq: u64,
}

impl Default for PlayerSnapshot {
    fn default() -> Self {
        Self {
            frame: None,
            frame_seq: 0,
            is_playing: false,
            is_loading: false,
            is_buffering: false,
            position_secs: 0.0,
            duration_secs: 0.0,
            buffered_secs: 0.0,
            volume: 85.0,
            muted: false,
            speed: 1.0,
            error: None,
            eof_seq: 0,
        }
    }
}

enum PlayerCommand {
    Load {
        epoch: u64,
        video_url: String,
        audio_url: Option<String>,
        seek_secs: Option<f64>,
    },
    SetPaused(bool),
    Seek(f64),
    SetVolume(f64),
    SetMute(bool),
    SetSpeed(f64),
    SetLoop(bool),
    SetAudioUrl(String),
    Stop,
    Shutdown,
}

#[derive(Clone)]
struct PrefetchedHead {
    bytes: Arc<Vec<u8>>,
    content_type: Option<String>,
    total_len: Option<u64>,
}

#[derive(Clone)]
enum HeadEntry {
    Pending(tokio::sync::watch::Receiver<bool>),
    Ready(PrefetchedHead),
}

const STREAM_HEAD_BYTES: u64 = 524_288;
const STREAM_CHUNK_BYTES: u64 = 1_572_864;

struct StreamProxy {
    port: u16,
    urls: Arc<RwLock<HashMap<u64, String>>>,
    heads: Arc<RwLock<HashMap<String, HeadEntry>>>,
    rt: Arc<tokio::runtime::Runtime>,
    http: reqwest::Client,
    next_id: AtomicU64,
}

impl StreamProxy {
    fn start() -> Option<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").ok()?;
        let port = listener.local_addr().ok()?.port();
        listener.set_nonblocking(true).ok()?;
        let urls: Arc<RwLock<HashMap<u64, String>>> = Arc::new(RwLock::new(HashMap::new()));
        let heads: Arc<RwLock<HashMap<String, HeadEntry>>> = Arc::new(RwLock::new(HashMap::new()));
        let urls_bg = urls.clone();
        let heads_bg = heads.clone();

        let rt = Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .worker_threads(2)
                .build()
                .ok()?,
        );
        let http = reqwest::Client::builder()
            .pool_max_idle_per_host(6)
            .pool_idle_timeout(std::time::Duration::from_secs(10))
            .tcp_keepalive(Some(std::time::Duration::from_secs(10)))
            .tcp_nodelay(true)
            .connect_timeout(std::time::Duration::from_secs(4))
            .read_timeout(std::time::Duration::from_secs(8))
            .build()
            .ok()?;

        let rt_accept = rt.clone();
        let http_accept = http.clone();
        rt.spawn(async move {
            let Ok(tokio_listener) = tokio::net::TcpListener::from_std(listener) else {
                return;
            };
            loop {
                let Ok((stream, _)) = tokio_listener.accept().await else {
                    continue;
                };
                let urls_c = urls_bg.clone();
                let heads_c = heads_bg.clone();
                let http_c = http_accept.clone();
                rt_accept.spawn(async move {
                    handle_proxy_conn(stream, urls_c, heads_c, http_c).await;
                });
            }
        });

        Some(Self {
            port,
            urls,
            heads,
            rt,
            http,
            next_id: AtomicU64::new(1),
        })
    }

    fn prewarm(&self, url: &str) {
        if (!url.starts_with("http://") && !url.starts_with("https://")) || url.contains(".m3u8") {
            return;
        }
        let tx = {
            let Ok(mut hmap) = self.heads.write() else {
                return;
            };
            if hmap.contains_key(url) {
                return;
            }
            if hmap.len() >= 48 {
                let evict: Vec<String> = hmap.keys().take(16).cloned().collect();
                for k in evict {
                    hmap.remove(&k);
                }
            }
            let (tx, rx) = tokio::sync::watch::channel(false);
            hmap.insert(url.to_string(), HeadEntry::Pending(rx));
            tx
        };

        let url_owned = url.to_string();
        let heads_c = self.heads.clone();
        let http_c = self.http.clone();
        self.rt.spawn(async move {
            let ua = user_agent_for_stream_url(&url_owned);
            let mut inserted = false;
            if let Ok(resp) = http_c
                .get(&url_owned)
                .header("User-Agent", ua)
                .header("Range", format!("bytes=0-{}", STREAM_HEAD_BYTES - 1))
                .timeout(Duration::from_secs(8))
                .send()
                .await
            {
                if resp.status().is_success()
                    || resp.status() == reqwest::StatusCode::PARTIAL_CONTENT
                {
                    let content_type = resp
                        .headers()
                        .get("content-type")
                        .and_then(|v| v.to_str().ok())
                        .map(|s| s.to_string());
                    let total_len = resp
                        .headers()
                        .get("content-range")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|s| s.rsplit('/').next())
                        .and_then(|s| s.parse::<u64>().ok());
                    if let Ok(bytes) = resp.bytes().await {
                        if !bytes.is_empty() {
                            if let Ok(mut hmap) = heads_c.write() {
                                hmap.insert(
                                    url_owned.clone(),
                                    HeadEntry::Ready(PrefetchedHead {
                                        bytes: Arc::new(bytes.to_vec()),
                                        content_type,
                                        total_len,
                                    }),
                                );
                                inserted = true;
                            }
                        }
                    }
                }
            }
            if !inserted {
                if let Ok(mut hmap) = heads_c.write() {
                    if matches!(hmap.get(&url_owned), Some(HeadEntry::Pending(_))) {
                        hmap.remove(&url_owned);
                    }
                }
            }
            let _ = tx.send(true);
        });
    }

    fn register(&self, url: String) -> String {
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return url;
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut map) = self.urls.write() {
            if map.len() > 32 {
                let cutoff = id.saturating_sub(24);
                map.retain(|k, _| *k >= cutoff);
            }
            map.insert(id, url.clone());
        }
        self.prewarm(&url);
        format!("http://127.0.0.1:{}/{}", self.port, id)
    }
}

fn parse_byte_range(hdr: Option<&str>) -> Option<(u64, Option<u64>)> {
    let raw = hdr?.strip_prefix("bytes=")?;
    let (start_s, end_s) = raw.split_once('-')?;
    let start = start_s.trim().parse::<u64>().ok()?;
    let end = if end_s.trim().is_empty() {
        None
    } else {
        Some(end_s.trim().parse::<u64>().ok()?)
    };
    Some((start, end))
}

async fn send_upstream_with_retry(
    http: &reqwest::Client,
    url: &str,
    ua: &str,
    range: Option<&str>,
) -> Option<reqwest::Response> {
    let mut last_err: Option<String> = None;
    for attempt in 0..3 {
        let mut req = http
            .get(url)
            .header("User-Agent", ua)
            .timeout(Duration::from_secs(8));
        if let Some(r) = range {
            req = req.header("Range", r);
        }
        // Force a fresh socket on retries in case a pooled TLS socket to googlevideo stalled.
        if attempt > 0 {
            req = req.header("Connection", "close");
        }
        match req.send().await {
            Ok(resp) if resp.status().is_server_error() && attempt < 2 => {
                last_err = Some(format!("HTTP {}", resp.status().as_u16()));
                tokio::time::sleep(Duration::from_millis(80 * (attempt as u64 + 1))).await;
            }
            Ok(resp) => return Some(resp),
            Err(e) if attempt < 2 => {
                last_err = Some(format!("{e:?}"));
                tokio::time::sleep(Duration::from_millis(80 * (attempt as u64 + 1))).await;
            }
            Err(e) => {
                last_err = Some(format!("{e:?}"));
            }
        }
    }
    if let Some(err) = last_err {
        tracing::warn!(error = %err, "StreamProxy upstream request failed after retries");
    }
    None
}

async fn stream_pipelined_chunks(
    write_half: &mut tokio::net::tcp::OwnedWriteHalf,
    http: &reqwest::Client,
    real_url: &str,
    ua: &str,
    first_resp: reqwest::Response,
    first_start: u64,
    first_end_inclusive: u64,
    total_len: u64,
) {
    let mut current_resp = first_resp;
    let mut current_start = first_start;
    let mut current_end = first_end_inclusive;
    let mut next_offset = first_end_inclusive.saturating_add(1);

    loop {
        let mut next_task = if next_offset < total_len {
            let n_start = next_offset;
            let n_end = (n_start + STREAM_CHUNK_BYTES - 1).min(total_len - 1);
            let next_range = format!("bytes={n_start}-{n_end}");
            let http_c = http.clone();
            let url_c = real_url.to_string();
            let ua_c = ua.to_string();
            next_offset = n_end + 1;
            Some((
                n_start,
                n_end,
                tokio::spawn(async move {
                    send_upstream_with_retry(&http_c, &url_c, &ua_c, Some(&next_range)).await
                }),
            ))
        } else {
            None
        };

        let expected = current_end.saturating_sub(current_start).saturating_add(1);
        let mut written: u64 = 0;

        'drain: loop {
            while let Some(chunk_res) = current_resp.chunk().await.transpose() {
                let Ok(chunk) = chunk_res else {
                    break;
                };
                let remaining = (expected - written) as usize;
                if remaining == 0 {
                    break 'drain;
                }
                let slice = &chunk[..chunk.len().min(remaining)];
                if write_half.write_all(slice).await.is_err() {
                    if let Some((_, _, t)) = next_task.take() {
                        t.abort();
                    }
                    return;
                }
                written += slice.len() as u64;
                if written >= expected {
                    break 'drain;
                }
            }
            if written >= expected {
                break;
            }
            // Recover exact remaining bytes of the current chunk instead of skipping ahead
            // to `next_offset`, which would misalign MP4/H.264 NAL framing.
            let resume_start = current_start + written;
            let retry_range = format!("bytes={resume_start}-{current_end}");
            let Some(retry_resp) =
                send_upstream_with_retry(http, real_url, ua, Some(&retry_range)).await
            else {
                if let Some((_, _, t)) = next_task.take() {
                    t.abort();
                }
                return;
            };
            if !(retry_resp.status().is_success()
                || retry_resp.status() == reqwest::StatusCode::PARTIAL_CONTENT)
            {
                if let Some((_, _, t)) = next_task.take() {
                    t.abort();
                }
                return;
            }
            current_resp = retry_resp;
        }

        let Some((n_start, n_end, task)) = next_task else {
            break;
        };
        let Ok(Some(next_resp)) = task.await else {
            break;
        };
        if !(next_resp.status().is_success()
            || next_resp.status() == reqwest::StatusCode::PARTIAL_CONTENT)
        {
            break;
        }
        current_resp = next_resp;
        current_start = n_start;
        current_end = n_end;
    }
}

fn parse_total_from_content_range(resp: &reqwest::Response) -> Option<u64> {
    resp.headers()
        .get("content-range")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.rsplit('/').next())
        .and_then(|s| s.parse::<u64>().ok())
}

async fn handle_proxy_conn(
    stream: tokio::net::TcpStream,
    urls: Arc<RwLock<HashMap<u64, String>>>,
    heads: Arc<RwLock<HashMap<String, HeadEntry>>>,
    http: reqwest::Client,
) {
    let _ = stream.set_nodelay(true);
    let (read_half, mut write_half) = stream.into_split();
    let mut reader = TokioBufReader::new(read_half);
    let mut req_line = String::new();
    if reader.read_line(&mut req_line).await.is_err() {
        return;
    }
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let is_head = method.eq_ignore_ascii_case("HEAD");
    let id: Option<u64> = parts
        .next()
        .and_then(|p| p.trim_start_matches('/').parse().ok());
    let mut range_hdr: Option<String> = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).await.is_err() || line.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("range") {
                range_hdr = Some(v.trim().to_string());
            }
        }
    }

    let Some(id_val) = id else {
        let _ = write_half
            .write_all(b"HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n")
            .await;
        return;
    };
    let Some(real_url) = urls.read().ok().and_then(|m| m.get(&id_val).cloned()) else {
        let _ = write_half
            .write_all(b"HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n")
            .await;
        return;
    };

    let parsed_range = parse_byte_range(range_hdr.as_deref());
    let pending_rx = match heads.read().ok().and_then(|m| m.get(&real_url).cloned()) {
        Some(HeadEntry::Pending(rx)) => Some(rx),
        _ => None,
    };
    if let Some(mut rx) = pending_rx {
        if !is_head && matches!(parsed_range.or(Some((0, None))), Some((0, _))) {
            let _ = tokio::time::timeout(Duration::from_millis(900), rx.wait_for(|&done| done))
                .await;
        }
    }
    let cached_head = match heads.read().ok().and_then(|m| m.get(&real_url).cloned()) {
        Some(HeadEntry::Ready(head)) => Some(head),
        _ => None,
    };

    // Fast path: serve from prefetched 512 KB head cache + pipelined 1.5 MB read-ahead chunks.
    if !is_head {
        if let Some(head) = cached_head.as_ref() {
            if let Some((0, maybe_end)) = parsed_range.or(Some((0, None))) {
                let head_len = head.bytes.len() as u64;
                if let Some(req_end) = maybe_end {
                    if req_end < head_len {
                        let slice = &head.bytes[..=(req_end as usize)];
                        let mut hdrs = format!(
                            "HTTP/1.1 206 Partial Content\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\n",
                            slice.len()
                        );
                        if let Some(total) = head.total_len {
                            hdrs.push_str(&format!("Content-Range: bytes 0-{req_end}/{total}\r\n"));
                        }
                        if let Some(ct) = &head.content_type {
                            hdrs.push_str(&format!("content-type: {ct}\r\n"));
                        }
                        hdrs.push_str("Connection: close\r\n\r\n");
                        if write_half.write_all(hdrs.as_bytes()).await.is_ok() {
                            let _ = write_half.write_all(slice).await;
                        }
                        return;
                    }
                } else if let Some(total) = head.total_len {
                    if total > head_len {
                        let ua = user_agent_for_stream_url(&real_url);
                        let first_end = (head_len + STREAM_CHUNK_BYTES - 1).min(total - 1);
                        let tail_range = format!("bytes={head_len}-{first_end}");
                        if let Some(resp) =
                            send_upstream_with_retry(&http, &real_url, ua, Some(&tail_range)).await
                        {
                            if resp.status().is_success()
                                || resp.status() == reqwest::StatusCode::PARTIAL_CONTENT
                            {
                                let mut hdrs = if range_hdr.is_some() {
                                    format!(
                                        "HTTP/1.1 206 Partial Content\r\nAccept-Ranges: bytes\r\nContent-Range: bytes 0-{}/{total}\r\nContent-Length: {total}\r\n",
                                        total - 1
                                    )
                                } else {
                                    format!(
                                        "HTTP/1.1 200 OK\r\nAccept-Ranges: bytes\r\nContent-Length: {total}\r\n"
                                    )
                                };
                                if let Some(ct) = &head.content_type {
                                    hdrs.push_str(&format!("content-type: {ct}\r\n"));
                                }
                                hdrs.push_str("Connection: close\r\n\r\n");
                                if write_half.write_all(hdrs.as_bytes()).await.is_err() {
                                    return;
                                }
                                if write_half.write_all(&head.bytes).await.is_err() {
                                    return;
                                }
                                stream_pipelined_chunks(
                                    &mut write_half,
                                    &http,
                                    &real_url,
                                    ua,
                                    resp,
                                    head_len,
                                    first_end,
                                    total,
                                )
                                .await;
                                return;
                            } else {
                                let status = resp.status();
                                let reason = status.canonical_reason().unwrap_or("Forbidden");
                                let err_hdr = format!(
                                    "HTTP/1.1 {} {}\r\nConnection: close\r\n\r\n",
                                    status.as_u16(),
                                    reason
                                );
                                let _ = write_half.write_all(err_hdr.as_bytes()).await;
                                return;
                            }
                        }
                        let _ = write_half
                            .write_all(b"HTTP/1.1 502 Bad Gateway\r\nConnection: close\r\n\r\n")
                            .await;
                        return;
                    }
                }
            } else if let Some((start, None)) = parsed_range {
                if let Some(total) = head.total_len {
                    if start < total && (total - start) > STREAM_CHUNK_BYTES {
                        let ua = user_agent_for_stream_url(&real_url);
                        let first_end = (start + STREAM_CHUNK_BYTES - 1).min(total - 1);
                        let chunk_range = format!("bytes={start}-{first_end}");
                        if let Some(resp) =
                            send_upstream_with_retry(&http, &real_url, ua, Some(&chunk_range))
                                .await
                        {
                            if resp.status().is_success()
                                || resp.status() == reqwest::StatusCode::PARTIAL_CONTENT
                            {
                                let content_len = total - start;
                                let mut hdrs = format!(
                                    "HTTP/1.1 206 Partial Content\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {start}-{}/{total}\r\nContent-Length: {content_len}\r\nConnection: close\r\n",
                                    total - 1
                                );
                                if let Some(ct) = &head.content_type {
                                    hdrs.push_str(&format!("content-type: {ct}\r\n"));
                                }
                                hdrs.push_str("\r\n");
                                if write_half.write_all(hdrs.as_bytes()).await.is_err() {
                                    return;
                                }
                                stream_pipelined_chunks(
                                    &mut write_half,
                                    &http,
                                    &real_url,
                                    ua,
                                    resp,
                                    start,
                                    first_end,
                                    total,
                                )
                                .await;
                                return;
                            } else {
                                let status = resp.status();
                                let reason = status.canonical_reason().unwrap_or("Forbidden");
                                let err_hdr = format!(
                                    "HTTP/1.1 {} {}\r\nConnection: close\r\n\r\n",
                                    status.as_u16(),
                                    reason
                                );
                                let _ = write_half.write_all(err_hdr.as_bytes()).await;
                                return;
                            }
                        }
                    }
                }
            }
        }
    }

    let ua = user_agent_for_stream_url(&real_url);
    if is_head {
        let Some(resp) = send_upstream_with_retry(&http, &real_url, ua, Some("bytes=0-8191")).await
        else {
            let _ = write_half
                .write_all(b"HTTP/1.1 502 Bad Gateway\r\nConnection: close\r\n\r\n")
                .await;
            return;
        };
        let status = resp.status();
        let reason = status.canonical_reason().unwrap_or("OK");
        let mut hdrs = format!(
            "HTTP/1.1 {} {}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n",
            if status == reqwest::StatusCode::PARTIAL_CONTENT {
                200
            } else {
                status.as_u16()
            },
            if status == reqwest::StatusCode::PARTIAL_CONTENT {
                "OK"
            } else {
                reason
            }
        );
        if let Some(total) = parse_total_from_content_range(&resp) {
            hdrs.push_str(&format!("content-length: {total}\r\n"));
        } else if let Some(cl) = resp.headers().get("content-length").and_then(|v| v.to_str().ok()) {
            hdrs.push_str(&format!("content-length: {cl}\r\n"));
        }
        if let Some(ct) = resp.headers().get("content-type").and_then(|v| v.to_str().ok()) {
            hdrs.push_str(&format!("content-type: {ct}\r\n"));
        }
        hdrs.push_str("\r\n");
        let _ = write_half.write_all(hdrs.as_bytes()).await;
        return;
    }

    // Never send unbounded `Range: bytes=0-` or no Range upstream (googlevideo returns 403).
    // Always fetch bounded chunks and stream pipelined continuations.
    let (req_start, req_end_opt) = parsed_range.unwrap_or((0, None));
    let chunk_end = req_end_opt
        .map(|e| e.min(req_start + STREAM_CHUNK_BYTES - 1))
        .unwrap_or(req_start + STREAM_CHUNK_BYTES - 1);
    let bounded_range = format!("bytes={req_start}-{chunk_end}");
    let Some(mut resp) =
        send_upstream_with_retry(&http, &real_url, ua, Some(&bounded_range)).await
    else {
        let _ = write_half
            .write_all(b"HTTP/1.1 502 Bad Gateway\r\nConnection: close\r\n\r\n")
            .await;
        return;
    };

    let status = resp.status();
    if !(status.is_success() || status == reqwest::StatusCode::PARTIAL_CONTENT) {
        let reason = status.canonical_reason().unwrap_or("Forbidden");
        let err_hdr = format!(
            "HTTP/1.1 {} {}\r\nConnection: close\r\n\r\n",
            status.as_u16(),
            reason
        );
        let _ = write_half.write_all(err_hdr.as_bytes()).await;
        return;
    }

    if let Some(total) = parse_total_from_content_range(&resp) {
        let target_limit = req_end_opt.map_or(total, |e| (e + 1).min(total));
        let reply_len = target_limit.saturating_sub(req_start);
        let mut hdrs = if parsed_range.is_none() {
            format!(
                "HTTP/1.1 200 OK\r\nAccept-Ranges: bytes\r\nContent-Length: {reply_len}\r\nConnection: close\r\n"
            )
        } else {
            let reply_end = target_limit.saturating_sub(1);
            format!(
                "HTTP/1.1 206 Partial Content\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {req_start}-{reply_end}/{total}\r\nContent-Length: {reply_len}\r\nConnection: close\r\n"
            )
        };
        if let Some(ct) = resp.headers().get("content-type").and_then(|v| v.to_str().ok()) {
            hdrs.push_str(&format!("content-type: {ct}\r\n"));
        }
        hdrs.push_str("\r\n");
        if write_half.write_all(hdrs.as_bytes()).await.is_err() {
            return;
        }
        let first_end = chunk_end.min(target_limit.saturating_sub(1));
        stream_pipelined_chunks(
            &mut write_half,
            &http,
            &real_url,
            ua,
            resp,
            req_start,
            first_end,
            target_limit,
        )
        .await;
        return;
    }

    let reason = status.canonical_reason().unwrap_or("OK");
    let mut hdrs = format!(
        "HTTP/1.1 {} {}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n",
        status.as_u16(),
        reason
    );
    for name in ["content-type", "content-length", "content-range"] {
        if let Some(val) = resp.headers().get(name).and_then(|v| v.to_str().ok()) {
            hdrs.push_str(&format!("{name}: {val}\r\n"));
        }
    }
    hdrs.push_str("\r\n");
    if write_half.write_all(hdrs.as_bytes()).await.is_err() {
        return;
    }
    while let Ok(Some(chunk)) = resp.chunk().await {
        if write_half.write_all(&chunk).await.is_err() {
            break;
        }
    }
}

pub struct MpvPlayer {
    tx: mpsc::Sender<PlayerCommand>,
    snapshot: Arc<Mutex<PlayerSnapshot>>,
    playback_epoch: Arc<AtomicU64>,
    pending_pause: Arc<AtomicI8>,
    proxy: Option<StreamProxy>,
    _worker: Option<thread::JoinHandle<()>>,
}

impl MpvPlayer {
    pub fn new_with_volume(initial_volume: f64, initial_muted: bool) -> Self {
        let initial_volume = initial_volume.clamp(0.0, 100.0);
        let (tx, rx) = mpsc::channel();
        let mut init_snap = PlayerSnapshot::default();
        init_snap.volume = initial_volume;
        init_snap.muted = initial_muted;
        let snapshot = Arc::new(Mutex::new(init_snap));
        let playback_epoch = Arc::new(AtomicU64::new(0));
        let pending_pause = Arc::new(AtomicI8::new(-1));
        let snapshot_clone = snapshot.clone();
        let epoch_clone = playback_epoch.clone();
        let pending_pause_clone = pending_pause.clone();

        let worker = thread::Builder::new()
            .name("mpv-worker".to_string())
            .spawn(move || {
                run_mpv_worker(
                    rx,
                    snapshot_clone,
                    epoch_clone,
                    pending_pause_clone,
                    initial_volume,
                    initial_muted,
                )
            })
            .ok();

        let proxy = StreamProxy::start();

        Self {
            tx,
            snapshot,
            playback_epoch,
            pending_pause,
            proxy,
            _worker: worker,
        }
    }

    pub fn snapshot(&self) -> PlayerSnapshot {
        self.snapshot
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn clear_error_for_retry(&self) {
        if let Ok(mut guard) = self.snapshot.lock() {
            guard.error = None;
            guard.is_loading = true;
        }
    }

    pub fn set_error(&self, msg: String) {
        if let Ok(mut guard) = self.snapshot.lock() {
            guard.error = Some(msg);
            guard.is_loading = false;
            guard.is_buffering = false;
            guard.is_playing = false;
        }
    }

    pub fn prewarm_stream(&self, url: &str) {
        if let Some(proxy) = &self.proxy {
            proxy.prewarm(url);
        }
    }

    pub fn load(&self, video_url: String, audio_url: Option<String>, seek_secs: Option<f64>) {
        let epoch = self.playback_epoch.fetch_add(1, Ordering::AcqRel) + 1;
        self.pending_pause.store(-1, Ordering::Release);
        if let Ok(mut guard) = self.snapshot.lock() {
            guard.frame = None;
            guard.is_playing = false;
            guard.is_loading = true;
            guard.is_buffering = false;
            guard.error = None;
            guard.duration_secs = 0.0;
            guard.buffered_secs = 0.0;
            guard.position_secs = seek_secs.unwrap_or(0.0);
        }
        let is_hls = video_url.contains(".m3u8")
            || video_url.contains("hls_playlist")
            || video_url.contains("manifest/hls");
        let proxied_video = if is_hls {
            video_url
        } else {
            self.proxy
                .as_ref()
                .map(|p| p.register(video_url.clone()))
                .unwrap_or(video_url)
        };
        let proxied_audio = audio_url.map(|u| {
            self.proxy
                .as_ref()
                .map(|p| p.register(u.clone()))
                .unwrap_or(u)
        });
        let _ = self.tx.send(PlayerCommand::Load {
            epoch,
            video_url: proxied_video,
            audio_url: proxied_audio,
            seek_secs,
        });
    }

    pub fn toggle_play(&self) {
        if let Ok(mut guard) = self.snapshot.lock() {
            let want_playing = !guard.is_playing;
            guard.is_playing = want_playing;
            let pause_val = !want_playing;
            self.pending_pause
                .store(if pause_val { 1 } else { 0 }, Ordering::Release);
            let _ = self.tx.send(PlayerCommand::SetPaused(pause_val));
        }
    }

    pub fn set_paused(&self, paused: bool) {
        self.pending_pause
            .store(if paused { 1 } else { 0 }, Ordering::Release);
        if let Ok(mut guard) = self.snapshot.lock() {
            guard.is_playing = !paused;
        }
        let _ = self.tx.send(PlayerCommand::SetPaused(paused));
    }

    pub fn seek(&self, seconds: f64) {
        let target = seconds.max(0.0);
        if let Ok(mut guard) = self.snapshot.lock() {
            guard.position_secs = target;
            guard.is_buffering = true;
        }
        let _ = self.tx.send(PlayerCommand::Seek(target));
    }

    pub fn set_volume(&self, volume: f64) {
        let clamped = volume.clamp(0.0, 100.0);
        if let Ok(mut guard) = self.snapshot.lock() {
            guard.volume = clamped;
        }
        let _ = self.tx.send(PlayerCommand::SetVolume(clamped));
    }

    pub fn set_mute(&self, muted: bool) {
        if let Ok(mut guard) = self.snapshot.lock() {
            guard.muted = muted;
        }
        let _ = self.tx.send(PlayerCommand::SetMute(muted));
    }

    pub fn set_speed(&self, speed: f64) {
        let clamped = speed.clamp(0.25, 2.0);
        if let Ok(mut guard) = self.snapshot.lock() {
            guard.speed = clamped;
        }
        let _ = self.tx.send(PlayerCommand::SetSpeed(clamped));
    }

    pub fn set_loop(&self, enabled: bool) {
        let _ = self.tx.send(PlayerCommand::SetLoop(enabled));
    }

    pub fn set_audio_url(&self, url: String) {
        let proxied = self
            .proxy
            .as_ref()
            .map(|p| p.register(url.clone()))
            .unwrap_or(url);
        let _ = self.tx.send(PlayerCommand::SetAudioUrl(proxied));
    }

    pub fn stop(&self) {
        self.playback_epoch.fetch_add(1, Ordering::AcqRel);
        self.pending_pause.store(-1, Ordering::Release);
        if let Ok(mut guard) = self.snapshot.lock() {
            guard.frame = None;
            guard.is_playing = false;
            guard.is_loading = false;
            guard.is_buffering = false;
            guard.position_secs = 0.0;
            guard.duration_secs = 0.0;
            guard.buffered_secs = 0.0;
            guard.error = None;
        }
        let _ = self.tx.send(PlayerCommand::Stop);
    }
}

impl Drop for MpvPlayer {
    fn drop(&mut self) {
        let _ = self.tx.send(PlayerCommand::Shutdown);
    }
}

struct RenderWake {
    flag: AtomicBool,
    lock: Mutex<()>,
    cvar: Condvar,
}

impl RenderWake {
    fn new() -> Self {
        Self {
            flag: AtomicBool::new(false),
            lock: Mutex::new(()),
            cvar: Condvar::new(),
        }
    }

    fn signal(&self) {
        self.flag.store(true, Ordering::Release);
        self.cvar.notify_one();
    }

    fn wait_timeout(&self, timeout: Duration) {
        if self.flag.load(Ordering::Acquire) {
            return;
        }
        if let Ok(guard) = self.lock.lock() {
            if !self.flag.load(Ordering::Acquire) {
                let _ = self.cvar.wait_timeout(guard, timeout);
            }
        }
    }
}

unsafe extern "C" fn on_mpv_render_update(ctx: *mut c_void) {
    if !ctx.is_null() {
        let wake = unsafe { &*(ctx as *const RenderWake) };
        wake.signal();
    }
}

fn run_mpv_worker(
    rx: mpsc::Receiver<PlayerCommand>,
    snapshot: Arc<Mutex<PlayerSnapshot>>,
    playback_epoch: Arc<AtomicU64>,
    pending_pause: Arc<AtomicI8>,
    initial_volume: f64,
    initial_muted: bool,
) {
    unsafe {
        let mpv = mpv_create();
        if mpv.is_null() {
            if let Ok(mut g) = snapshot.lock() {
                g.error = Some("Failed to create libmpv handle".to_string());
            }
            return;
        }

        set_opt(mpv, "vo", "libmpv");
        if let Some(ao) = default_mpv_audio_output() {
            set_opt(mpv, "ao", ao);
        }
        set_opt(mpv, "profile", "fast");
        set_opt(mpv, "hwdec", "auto-copy");
        set_opt(mpv, "framedrop", "vo");
        set_opt(mpv, "ytdl", "no");
        set_opt(mpv, "keep-open", "yes");
        set_opt(mpv, "cache", "yes");
        set_opt(mpv, "cache-pause", "yes");
        set_opt(mpv, "cache-pause-initial", "yes");
        set_opt(mpv, "cache-pause-wait", "0.35");
        set_opt(mpv, "initial-audio-sync", "yes");
        set_opt(mpv, "demuxer-max-bytes", "128M");
        set_opt(mpv, "demuxer-max-back-bytes", "32M");
        set_opt(mpv, "demuxer-readahead-secs", "15");
        set_opt(mpv, "demuxer-seekable-cache", "yes");
        set_opt(mpv, "hr-seek", "yes");
        set_opt(mpv, "video-sync", "audio");
        set_opt(mpv, "audio-buffer", "0.08");
        set_opt(mpv, "network-timeout", "10");
        set_opt(mpv, "vd-lavc-threads", "0");
        let vol_opt = format!("{:.0}", initial_volume.clamp(0.0, 100.0));
        set_opt(mpv, "volume", &vol_opt);
        set_opt(mpv, "mute", if initial_muted { "yes" } else { "no" });
        set_opt(
            mpv,
            "user-agent",
            innertube_rs::constants::clients::VISIONOS_USER_AGENT,
        );

        if mpv_initialize(mpv) < 0 {
            if let Ok(mut g) = snapshot.lock() {
                g.error = Some("Failed to initialize libmpv".to_string());
            }
            mpv_destroy(mpv);
            return;
        }
        mpv_request_log_messages(mpv, c"warn".as_ptr());

        let api_type = CString::new("sw").unwrap();
        let mut render_params = [
            mpv_render_param {
                type_: mpv_render_param_type_MPV_RENDER_PARAM_API_TYPE,
                data: api_type.as_ptr() as *mut c_void,
            },
            mpv_render_param {
                type_: mpv_render_param_type_MPV_RENDER_PARAM_INVALID,
                data: ptr::null_mut(),
            },
        ];

        let mut render_ctx: *mut mpv_render_context = ptr::null_mut();
        let rc = mpv_render_context_create(&mut render_ctx, mpv, render_params.as_mut_ptr());
        if rc < 0 || render_ctx.is_null() {
            if let Ok(mut g) = snapshot.lock() {
                g.error = Some(format!("Failed to create mpv software render context ({rc})"));
            }
            mpv_destroy(mpv);
            return;
        }

        let render_wake = Arc::new(RenderWake::new());
        let callback_ctx = Arc::as_ptr(&render_wake) as *mut c_void;
        mpv_render_context_set_update_callback(
            render_ctx,
            Some(on_mpv_render_update),
            callback_ctx,
        );

        let sw_format = CString::new("bgra").unwrap();
        let frame_byte_len = (RENDER_WIDTH * RENDER_HEIGHT * 4) as usize;
        let mut frame_buf: Vec<u8> = vec![0u8; frame_byte_len];
        let stride: usize = (RENDER_WIDTH * 4) as usize;
        let mut size_arr: [c_int; 2] = [RENDER_WIDTH as c_int, RENDER_HEIGHT as c_int];
        let mut pending_audio_url: Option<String> = None;
        let mut pending_seek_secs: Option<f64> = None;
        let mut active_seek_target: Option<(f64, std::time::Instant)> = None;
        let mut active_epoch: u64 = 0;
        let mut file_loaded = false;
        let mut file_loaded_at: Option<std::time::Instant> = None;
        let mut stall_logged = false;
        let mut user_muted = initial_muted;
        let mut temp_muted_for_frame = false;
        let mut is_live_stream = false;
        let mut expected_external_audio = false;
        let mut frames_rendered_since_load: u32 = 0;
        let mut frames_since_unbuffer: u32 = 0;

        'main: loop {
            while let Ok(cmd) = rx.try_recv() {
                match cmd {
                    PlayerCommand::Load {
                        epoch,
                        video_url,
                        audio_url,
                        seek_secs,
                    } => {
                        active_epoch = epoch;
                        file_loaded = false;
                        file_loaded_at = None;
                        stall_logged = false;
                        is_live_stream = video_url.contains(".m3u8")
                            || video_url.contains("hls_playlist")
                            || video_url.contains("manifest/hls");
                        expected_external_audio = audio_url.is_some();
                        temp_muted_for_frame = true;
                        frames_rendered_since_load = 0;
                        frames_since_unbuffer = 0;
                        pending_audio_url = None;
                        pending_seek_secs = seek_secs;
                        active_seek_target = None;
                        tracing::info!(
                            epoch,
                            has_audio = audio_url.is_some(),
                            is_live = is_live_stream,
                            "mpv load requested"
                        );
                        let ua = user_agent_for_stream_url(&video_url);
                        set_opt(mpv, "user-agent", ua);
                        set_prop_str(mpv, "user-agent", ua);
                        if let Some(ref au) = audio_url {
                            set_prop_string_list(mpv, "audio-files", &[au.as_str()]);
                        } else {
                            set_prop_string_list(mpv, "audio-files", &[]);
                        }
                        set_prop_flag(mpv, "mute", true);
                        set_prop_flag(mpv, "pause", true);
                        run_cmd(mpv, &["loadfile", &video_url, "replace"]);
                    }
                    PlayerCommand::SetPaused(paused) => {
                        if !paused {
                            let pos = get_prop_double(mpv, "time-pos").unwrap_or(0.0);
                            let dur = get_prop_double(mpv, "duration").unwrap_or(0.0);
                            if dur > 1.0 && pos >= dur - 1.0 {
                                run_cmd(mpv, &["seek", "0", "absolute"]);
                            }
                        }
                        set_prop_flag(mpv, "pause", paused);
                        pending_pause.store(-1, Ordering::Release);
                    }
                    PlayerCommand::Seek(secs) => {
                        active_seek_target = Some((secs, std::time::Instant::now()));
                        let target = format!("{secs:.3}");
                        run_cmd(mpv, &["seek", &target, "absolute"]);
                    }
                    PlayerCommand::SetVolume(vol) => {
                        set_prop_double(mpv, "volume", vol);
                    }
                    PlayerCommand::SetMute(muted) => {
                        user_muted = muted;
                        if !temp_muted_for_frame {
                            set_prop_flag(mpv, "mute", muted);
                        }
                    }
                    PlayerCommand::SetSpeed(speed) => {
                        set_prop_double(mpv, "speed", speed);
                    }
                    PlayerCommand::SetLoop(enabled) => {
                        set_prop_str(mpv, "loop-file", if enabled { "inf" } else { "no" });
                    }
                    PlayerCommand::SetAudioUrl(url) => {
                        expected_external_audio = true;
                        run_cmd(mpv, &["audio-add", &url, "select"]);
                    }
                    PlayerCommand::Stop => {
                        file_loaded = false;
                        file_loaded_at = None;
                        stall_logged = false;
                        expected_external_audio = false;
                        temp_muted_for_frame = false;
                        frames_rendered_since_load = 0;
                        frames_since_unbuffer = 0;
                        pending_audio_url = None;
                        pending_seek_secs = None;
                        active_seek_target = None;
                        run_cmd(mpv, &["stop"]);
                    }
                    PlayerCommand::Shutdown => break 'main,
                }
            }

            loop {
                let ev = mpv_wait_event(mpv, 0.0);
                if ev.is_null() {
                    break;
                }
                let ev_ref = &*ev;
                if ev_ref.event_id == mpv_event_id_MPV_EVENT_NONE {
                    break;
                }
                if ev_ref.event_id == mpv_event_id_MPV_EVENT_FILE_LOADED {
                    tracing::info!("mpv file loaded");
                    file_loaded = active_epoch == playback_epoch.load(Ordering::Acquire);
                    if file_loaded {
                        if expected_external_audio
                            && get_prop_int64(mpv, "aid").is_none_or(|id| id <= 0)
                        {
                            fail_missing_external_audio(
                                mpv,
                                &snapshot,
                                &mut file_loaded,
                                "External audio stream missing after file load; triggering fallback",
                            );
                            continue;
                        }
                        file_loaded_at = Some(std::time::Instant::now());
                        stall_logged = false;
                        if let Some(audio) = pending_audio_url.take() {
                            run_cmd(mpv, &["audio-add", &audio, "select"]);
                        }
                        if let Some(secs) = pending_seek_secs.take() {
                            let dur = get_prop_double(mpv, "duration").unwrap_or(0.0);
                            let safe_to_resume =
                                secs > 0.5 && (dur <= 15.0 || secs < (dur - 5.0).max(0.0));
                            if safe_to_resume {
                                let target = format!("{secs:.3}");
                                run_cmd(mpv, &["seek", &target, "absolute"]);
                            }
                        }
                        if pending_pause.load(Ordering::Acquire) == -1 {
                            set_prop_flag(mpv, "pause", false);
                        }
                        if let Ok(mut g) = snapshot.lock() {
                            g.error = None;
                        }
                    }
                } else if ev_ref.event_id == mpv_event_id_MPV_EVENT_END_FILE {
                    file_loaded = false;
                    let mut err_msg: Option<String> = None;
                    let mut end_reason: Option<i32> = None;
                    if !ev_ref.data.is_null() {
                        let end = &*(ev_ref.data as *const mpv_event_end_file);
                        end_reason = Some(end.reason);
                        let err_c = mpv_error_string(end.error);
                        let err_str = if err_c.is_null() {
                            "unknown".to_string()
                        } else {
                            CStr::from_ptr(err_c).to_string_lossy().into_owned()
                        };
                        tracing::warn!(reason = end.reason, error = end.error, err_str = %err_str, "mpv end file");
                        if end.reason == mpv_end_file_reason_MPV_END_FILE_REASON_ERROR as i32 || end.error < 0 {
                            err_msg = Some(format!("Playback error: {err_str}"));
                        }
                    }
                    if active_epoch == playback_epoch.load(Ordering::Acquire) {
                        if let Ok(mut g) = snapshot.lock() {
                            g.is_loading = false;
                            g.is_playing = false;
                            if let Some(e) = err_msg {
                                g.error = Some(e);
                            } else if end_reason == Some(mpv_end_file_reason_MPV_END_FILE_REASON_EOF as i32) {
                                g.eof_seq = g.eof_seq.wrapping_add(1);
                            }
                        }
                    }
                } else if ev_ref.event_id == mpv_event_id_MPV_EVENT_LOG_MESSAGE && !ev_ref.data.is_null() {
                    let log = &*(ev_ref.data as *const mpv_event_log_message);
                    let prefix = if log.prefix.is_null() {
                        String::new()
                    } else {
                        CStr::from_ptr(log.prefix).to_string_lossy().into_owned()
                    };
                    let text = if log.text.is_null() {
                        String::new()
                    } else {
                        CStr::from_ptr(log.text).to_string_lossy().trim().to_string()
                    };
                    tracing::warn!(prefix = %prefix, "mpv: {text}");
                    if expected_external_audio
                        && active_epoch == playback_epoch.load(Ordering::Acquire)
                        && prefix == "cplayer"
                        && text.contains("Can not open external file")
                    {
                        fail_missing_external_audio(
                            mpv,
                            &snapshot,
                            &mut file_loaded,
                            "External audio stream failed to open; triggering fallback",
                        );
                    }
                }
            }

            if render_wake.flag.swap(false, Ordering::AcqRel) {
                let flags = mpv_render_context_update(render_ctx);
                if flags != 0 {
                    if frame_buf.len() != frame_byte_len {
                        frame_buf.resize(frame_byte_len, 0);
                    }
                    let mut params = [
                        mpv_render_param {
                            type_: MPV_RENDER_PARAM_SW_SIZE,
                            data: size_arr.as_mut_ptr() as *mut c_void,
                        },
                        mpv_render_param {
                            type_: MPV_RENDER_PARAM_SW_FORMAT,
                            data: sw_format.as_ptr() as *mut c_void,
                        },
                        mpv_render_param {
                            type_: MPV_RENDER_PARAM_SW_STRIDE,
                            data: (&stride as *const usize) as *mut c_void,
                        },
                        mpv_render_param {
                            type_: MPV_RENDER_PARAM_SW_POINTER,
                            data: frame_buf.as_mut_ptr() as *mut c_void,
                        },
                        mpv_render_param {
                            type_: mpv_render_param_type_MPV_RENDER_PARAM_INVALID,
                            data: ptr::null_mut(),
                        },
                    ];

                    if mpv_render_context_render(render_ctx, params.as_mut_ptr()) >= 0
                        && file_loaded
                        && active_epoch == playback_epoch.load(Ordering::Acquire)
                    {
                        let raw = std::mem::replace(&mut frame_buf, Vec::with_capacity(frame_byte_len));
                        if let Some(rgba) = RgbaImage::from_raw(RENDER_WIDTH, RENDER_HEIGHT, raw) {
                            let img = Arc::new(RenderImage::new(smallvec![Frame::new(rgba)]));
                            if let Ok(mut g) = snapshot.lock() {
                                g.frame = Some(img);
                                g.frame_seq = g.frame_seq.wrapping_add(1);
                                g.is_loading = false;
                            }
                            frames_rendered_since_load = frames_rendered_since_load.saturating_add(1);
                            frames_since_unbuffer = frames_since_unbuffer.saturating_add(1);
                        }
                    }
                }
            }

            let paused = get_prop_flag(mpv, "pause").unwrap_or(true);
            let paused_for_cache = get_prop_flag(mpv, "paused-for-cache").unwrap_or(false);
            let seeking = get_prop_flag(mpv, "seeking").unwrap_or(false);
            let pos = get_prop_double(mpv, "time-pos").unwrap_or(0.0);
            let dur = get_prop_double(mpv, "duration").unwrap_or(0.0);
            let buffered = get_prop_double(mpv, "demuxer-cache-time").unwrap_or(0.0);
            let vol = get_prop_double(mpv, "volume").unwrap_or(85.0);
            let speed = get_prop_double(mpv, "speed").unwrap_or(1.0);

            let buffer_ahead = (buffered - pos).max(0.0);
            let loaded_elapsed = file_loaded_at
                .map(|t| t.elapsed())
                .unwrap_or(Duration::ZERO);
            if file_loaded
                && temp_muted_for_frame
                && !stall_logged
                && loaded_elapsed >= Duration::from_secs(4)
            {
                stall_logged = true;
                tracing::warn!(
                    paused,
                    paused_for_cache,
                    seeking,
                    pos,
                    dur,
                    buffered,
                    buffer_ahead,
                    frames = frames_rendered_since_load,
                    frames_since_unbuffer,
                    "mpv stalled before unmute"
                );
                if paused && pending_pause.load(Ordering::Acquire) == -1 {
                    set_prop_flag(mpv, "pause", false);
                }
            }
            if (paused_for_cache || seeking) && file_loaded && !temp_muted_for_frame {
                tracing::info!(
                    paused_for_cache,
                    seeking,
                    pos,
                    buffered,
                    buffer_ahead,
                    frames = frames_rendered_since_load,
                    "mpv re-muting audio while buffering/seeking"
                );
                temp_muted_for_frame = true;
                frames_since_unbuffer = 0;
                set_prop_flag(mpv, "mute", true);
            } else if temp_muted_for_frame
                && file_loaded
                && active_epoch == playback_epoch.load(Ordering::Acquire)
                && ((frames_rendered_since_load >= if is_live_stream { 2 } else { 3 }
                    && frames_since_unbuffer >= 2
                    && !paused_for_cache
                    && !seeking
                    && !paused
                    && (is_live_stream || pos > 0.03)
                    && (is_live_stream || buffer_ahead >= 0.15 || (dur > 0.0 && pos + 0.6 >= dur)))
                    || (loaded_elapsed >= Duration::from_secs(2)
                        && frames_rendered_since_load >= 1
                        && !paused_for_cache
                        && !seeking
                        && !paused))
            {
                tracing::info!(
                    pos,
                    dur,
                    buffered,
                    buffer_ahead,
                    frames = frames_rendered_since_load,
                    frames_since_unbuffer,
                    user_muted,
                    "mpv unmuting audio after video frames and buffer ready"
                );
                temp_muted_for_frame = false;
                set_prop_flag(mpv, "mute", user_muted);
            }

            if let Ok(mut g) = snapshot.lock() {
                if file_loaded && active_epoch == playback_epoch.load(Ordering::Acquire) {
                    if pending_pause.load(Ordering::Acquire) == -1 {
                        g.is_playing = !paused
                            && (dur > 0.0 || is_live_stream)
                            && frames_rendered_since_load > 0
                            && !paused_for_cache
                            && !seeking;
                    }
                    g.is_loading = frames_rendered_since_load == 0;
                    g.is_buffering = paused_for_cache || seeking;
                    if let Some((target_secs, started)) = active_seek_target {
                        if (!seeking && (pos - target_secs).abs() < 2.0)
                            || started.elapsed() >= Duration::from_millis(1200)
                        {
                            active_seek_target = None;
                            g.position_secs = pos;
                        } else {
                            g.position_secs = target_secs;
                        }
                    } else {
                        g.position_secs = pos;
                    }
                    g.duration_secs = dur;
                    g.buffered_secs = buffered.max(pos);
                }
                g.volume = vol;
                g.muted = user_muted;
                g.speed = speed;
            }

            let wait_dur = if !file_loaded || (paused && !seeking && !paused_for_cache) {
                Duration::from_millis(60)
            } else {
                Duration::from_millis(16)
            };
            render_wake.wait_timeout(wait_dur);
        }

        mpv_render_context_set_update_callback(render_ctx, None, ptr::null_mut());
        mpv_render_context_free(render_ctx);
        mpv_destroy(mpv);
    }
}

unsafe fn set_opt(mpv: *mut mpv_handle, key: &str, val: &str) {
    if let (Ok(k), Ok(v)) = (CString::new(key), CString::new(val)) {
        unsafe {
            mpv_set_option_string(mpv, k.as_ptr(), v.as_ptr());
        }
    }
}

unsafe fn set_prop_str(mpv: *mut mpv_handle, key: &str, val: &str) {
    if let (Ok(k), Ok(v)) = (CString::new(key), CString::new(val)) {
        unsafe {
            mpv_set_property_string(mpv, k.as_ptr(), v.as_ptr());
        }
    }
}

unsafe fn set_prop_string_list(mpv: *mut mpv_handle, key: &str, items: &[&str]) -> c_int {
    let Ok(k) = CString::new(key) else {
        return -1;
    };
    let c_items: Vec<CString> = items.iter().filter_map(|s| CString::new(*s).ok()).collect();
    let mut nodes: Vec<mpv_node> = c_items
        .iter()
        .map(|cs| mpv_node {
            u: mpv_node__bindgen_ty_1 {
                string: cs.as_ptr() as *mut c_char,
            },
            format: mpv_format_MPV_FORMAT_STRING,
        })
        .collect();
    let mut list = mpv_node_list {
        num: nodes.len() as c_int,
        values: if nodes.is_empty() {
            ptr::null_mut()
        } else {
            nodes.as_mut_ptr()
        },
        keys: ptr::null_mut(),
    };
    let mut root = mpv_node {
        u: mpv_node__bindgen_ty_1 { list: &mut list },
        format: mpv_format_MPV_FORMAT_NODE_ARRAY,
    };
    unsafe {
        mpv_set_property(
            mpv,
            k.as_ptr(),
            mpv_format_MPV_FORMAT_NODE,
            (&mut root as *mut mpv_node) as *mut c_void,
        )
    }
}

unsafe fn set_prop_flag(mpv: *mut mpv_handle, key: &str, val: bool) {
    if let Ok(k) = CString::new(key) {
        let mut flag: c_int = if val { 1 } else { 0 };
        unsafe {
            mpv_set_property(
                mpv,
                k.as_ptr(),
                mpv_format_MPV_FORMAT_FLAG,
                (&mut flag as *mut c_int) as *mut c_void,
            );
        }
    }
}

unsafe fn set_prop_double(mpv: *mut mpv_handle, key: &str, mut val: f64) {
    if let Ok(k) = CString::new(key) {
        unsafe {
            mpv_set_property(
                mpv,
                k.as_ptr(),
                mpv_format_MPV_FORMAT_DOUBLE,
                (&mut val as *mut f64) as *mut c_void,
            );
        }
    }
}

unsafe fn get_prop_flag(mpv: *mut mpv_handle, key: &str) -> Option<bool> {
    let k = CString::new(key).ok()?;
    let mut flag: c_int = 0;
    let rc = unsafe {
        mpv_get_property(
            mpv,
            k.as_ptr(),
            mpv_format_MPV_FORMAT_FLAG,
            (&mut flag as *mut c_int) as *mut c_void,
        )
    };
    if rc >= 0 { Some(flag != 0) } else { None }
}

unsafe fn get_prop_double(mpv: *mut mpv_handle, key: &str) -> Option<f64> {
    let k = CString::new(key).ok()?;
    let mut val: f64 = 0.0;
    let rc = unsafe {
        mpv_get_property(
            mpv,
            k.as_ptr(),
            mpv_format_MPV_FORMAT_DOUBLE,
            (&mut val as *mut f64) as *mut c_void,
        )
    };
    if rc >= 0 { Some(val) } else { None }
}

unsafe fn fail_missing_external_audio(
    mpv: *mut mpv_handle,
    snapshot: &Arc<Mutex<PlayerSnapshot>>,
    file_loaded: &mut bool,
    reason: &'static str,
) {
    tracing::warn!("{reason}");
    *file_loaded = false;
    if let Ok(mut g) = snapshot.lock() {
        g.is_loading = false;
        g.is_playing = false;
        g.error = Some("Audio stream failed to load".to_string());
    }
    unsafe {
        run_cmd(mpv, &["stop"]);
    }
}

unsafe fn get_prop_int64(mpv: *mut mpv_handle, key: &str) -> Option<i64> {
    let k = CString::new(key).ok()?;
    let mut val: i64 = 0;
    let rc = unsafe {
        mpv_get_property(
            mpv,
            k.as_ptr(),
            mpv_format_MPV_FORMAT_INT64,
            (&mut val as *mut i64) as *mut c_void,
        )
    };
    if rc >= 0 { Some(val) } else { None }
}

unsafe fn run_cmd(mpv: *mut mpv_handle, args: &[&str]) {
    let cstrings: Vec<CString> = args
        .iter()
        .filter_map(|s| CString::new(*s).ok())
        .collect();
    if cstrings.len() != args.len() {
        return;
    }
    let mut ptrs: Vec<*const std::os::raw::c_char> =
        cstrings.iter().map(|s| s.as_ptr()).collect();
    ptrs.push(ptr::null());
    unsafe {
        mpv_command(mpv, ptrs.as_mut_ptr());
    }
}

pub(crate) fn user_agent_for_stream_url(url: &str) -> &'static str {
    use innertube_rs::constants::clients;
    if url.contains("c=VISIONOS") {
        clients::VISIONOS_USER_AGENT
    } else if url.contains("c=ANDROID_VR") {
        clients::ANDROID_VR_USER_AGENT
    } else if url.contains("c=IOS") {
        clients::IOS_USER_AGENT
    } else if url.contains("c=ANDROID") {
        clients::ANDROID_USER_AGENT
    } else {
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
    }
}

pub fn format_duration(secs: f64) -> String {
    let total = secs.max(0.0).floor() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[allow(dead_code)]
fn _cstr_unused(_c: &CStr) {}

#[cfg(test)]
mod tests {
    use super::*;
    use libmpv_sys::mpv_free_node_contents;

    #[test]
    fn formats_seconds_and_hours() {
        assert_eq!(format_duration(0.0), "0:00");
        assert_eq!(format_duration(65.0), "1:05");
        assert_eq!(format_duration(3661.0), "1:01:01");
    }

    #[test]
    fn audio_files_preserves_http_url_without_colon_splitting() {
        unsafe {
            let mpv = mpv_create();
            assert!(!mpv.is_null());
            assert!(mpv_initialize(mpv) >= 0);

            let url = "http://127.0.0.1:45939/4";
            let rc = set_prop_string_list(mpv, "audio-files", &[url]);
            assert!(rc >= 0, "set_prop_string_list failed with {rc}");

            let mut node = mpv_node {
                u: mpv_node__bindgen_ty_1 { int64: 0 },
                format: 0,
            };
            let rc_get = mpv_get_property(
                mpv,
                c"audio-files".as_ptr(),
                mpv_format_MPV_FORMAT_NODE,
                (&mut node as *mut mpv_node) as *mut c_void,
            );
            assert!(rc_get >= 0);
            assert_eq!(node.format, mpv_format_MPV_FORMAT_NODE_ARRAY);
            let list = &*node.u.list;
            assert_eq!(list.num, 1);
            let first = &*list.values;
            assert_eq!(first.format, mpv_format_MPV_FORMAT_STRING);
            assert_eq!(CStr::from_ptr(first.u.string).to_str().unwrap(), url);

            mpv_free_node_contents(&mut node);

            let rc_clr = set_prop_string_list(mpv, "audio-files", &[]);
            assert!(rc_clr >= 0);
            let mut node2 = mpv_node {
                u: mpv_node__bindgen_ty_1 { int64: 0 },
                format: 0,
            };
            assert!(
                mpv_get_property(
                    mpv,
                    c"audio-files".as_ptr(),
                    mpv_format_MPV_FORMAT_NODE,
                    (&mut node2 as *mut mpv_node) as *mut c_void,
                ) >= 0
            );
            assert_eq!((*node2.u.list).num, 0);
            mpv_free_node_contents(&mut node2);

            mpv_destroy(mpv);
        }
    }

    #[test]
    fn stream_proxy_serves_pipelined_chunks_and_403_cleanly() {
        use std::io::{Read, Write};
        use std::net::{TcpListener, TcpStream};

        let payload_len = (STREAM_HEAD_BYTES as usize) + (STREAM_CHUNK_BYTES as usize) + 65_536;
        let payload: Arc<Vec<u8>> = Arc::new((0..payload_len).map(|i| (i % 251) as u8).collect());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let running = Arc::new(AtomicBool::new(true));
        let running_c = running.clone();
        let payload_c = payload.clone();
        let srv = thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            while running_c.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut sock, _)) => {
                        let data = payload_c.clone();
                        thread::spawn(move || {
                            let mut buf = [0u8; 2048];
                            let n = sock.read(&mut buf).unwrap_or(0);
                            let req = String::from_utf8_lossy(&buf[..n]);
                            let path = req
                                .lines()
                                .next()
                                .and_then(|l| l.split_whitespace().nth(1))
                                .unwrap_or("/");
                            if path.contains("forbidden") {
                                let _ = sock.write_all(
                                    b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                                );
                                return;
                            }
                            let total = data.len();
                            let spec = req
                                .lines()
                                .find(|l| l.to_ascii_lowercase().starts_with("range:"))
                                .and_then(|l| l.split_once(':'))
                                .map(|(_, v)| v.trim());
                            let (s, e) = parse_byte_range(spec).unwrap_or((0, None));
                            let end = e.unwrap_or((total - 1) as u64).min((total - 1) as u64);
                            let slice = &data[s as usize..=end as usize];
                            let hdr = format!(
                                "HTTP/1.1 206 Partial Content\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {s}-{end}/{total}\r\nContent-Length: {}\r\nContent-Type: video/mp4\r\nConnection: close\r\n\r\n",
                                slice.len()
                            );
                            let _ = sock.write_all(hdr.as_bytes());
                            let _ = sock.write_all(slice);
                        });
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });

        let proxy = StreamProxy::start().expect("proxy start");
        let ok_url = proxy.register(format!("http://127.0.0.1:{port}/video.mp4"));
        let bad_url = proxy.register(format!("http://127.0.0.1:{port}/forbidden.mp4"));

        // Allow prewarm to finish, then read full stream via proxy
        thread::sleep(Duration::from_millis(120));
        let ok_path = ok_url.rsplit('/').next().unwrap();
        let mut s = TcpStream::connect(format!("127.0.0.1:{}", proxy.port)).unwrap();
        s.write_all(format!("GET /{ok_path} HTTP/1.1\r\nHost: 127.0.0.1\r\nRange: bytes=0-\r\n\r\n").as_bytes())
            .unwrap();
        let mut raw = Vec::new();
        s.read_to_end(&mut raw).unwrap();
        let split = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let hdr = String::from_utf8_lossy(&raw[..split]);
        assert!(hdr.contains("206 Partial Content"), "unexpected hdr: {hdr}");
        assert_eq!(&raw[split + 4..], payload.as_slice());

        let bad_path = bad_url.rsplit('/').next().unwrap();
        let mut s2 = TcpStream::connect(format!("127.0.0.1:{}", proxy.port)).unwrap();
        s2.write_all(format!("GET /{bad_path} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").as_bytes())
            .unwrap();
        let mut raw2 = Vec::new();
        s2.read_to_end(&mut raw2).unwrap();
        let hdr2 = String::from_utf8_lossy(&raw2);
        assert!(hdr2.starts_with("HTTP/1.1 403 Forbidden"), "unexpected 403 hdr: {hdr2}");

        running.store(false, Ordering::Relaxed);
        let _ = srv.join();
    }

    #[test]
    fn stream_proxy_recovers_truncated_chunk_without_offset_drift() {
        use std::io::{Read, Write};
        use std::net::{TcpListener, TcpStream};

        let payload_len = (STREAM_CHUNK_BYTES as usize) + 128_000;
        let payload: Arc<Vec<u8>> = Arc::new((0..payload_len).map(|i| ((i * 7 + 3) % 251) as u8).collect());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let running = Arc::new(AtomicBool::new(true));
        let running_c = running.clone();
        let payload_c = payload.clone();
        let first_chunk_served = Arc::new(AtomicBool::new(false));
        let first_chunk_c = first_chunk_served.clone();
        let srv = thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            while running_c.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut sock, _)) => {
                        let data = payload_c.clone();
                        let fc = first_chunk_c.clone();
                        thread::spawn(move || {
                            let mut buf = [0u8; 2048];
                            let n = sock.read(&mut buf).unwrap_or(0);
                            let req = String::from_utf8_lossy(&buf[..n]);
                            let spec = req
                                .lines()
                                .find(|l| l.to_ascii_lowercase().starts_with("range:"))
                                .and_then(|l| l.split_once(':'))
                                .map(|(_, v)| v.trim());
                            let (s, e) = parse_byte_range(spec).unwrap_or((0, None));
                            let total = data.len();
                            let end = e.unwrap_or((total - 1) as u64).min((total - 1) as u64);
                            let full_slice = &data[s as usize..=end as usize];
                            // Truncate body mid-chunk on the very first 0.. request to verify exact resume!
                            let body_slice = if s == 0 && !fc.swap(true, Ordering::AcqRel) {
                                &full_slice[..full_slice.len() / 2]
                            } else {
                                full_slice
                            };
                            let hdr = format!(
                                "HTTP/1.1 206 Partial Content\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {s}-{end}/{total}\r\nContent-Length: {}\r\nContent-Type: video/mp4\r\nConnection: close\r\n\r\n",
                                full_slice.len()
                            );
                            let _ = sock.write_all(hdr.as_bytes());
                            let _ = sock.write_all(body_slice);
                        });
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });

        let proxy = StreamProxy::start().expect("proxy start");
        let id = 77u64;
        proxy
            .urls
            .write()
            .unwrap()
            .insert(id, format!("http://127.0.0.1:{port}/video.mp4"));

        let mut s = TcpStream::connect(format!("127.0.0.1:{}", proxy.port)).unwrap();
        s.write_all(format!("GET /{id} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").as_bytes())
            .unwrap();
        let mut raw = Vec::new();
        s.read_to_end(&mut raw).unwrap();
        let split = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        assert_eq!(&raw[split + 4..], payload.as_slice());

        running.store(false, Ordering::Relaxed);
        let _ = srv.join();
    }

    #[test]
    fn stream_proxy_forces_bounded_ranges_without_prewarm() {
        use std::io::{Read, Write};
        use std::net::{TcpListener, TcpStream};

        let payload_len = (STREAM_CHUNK_BYTES as usize) + 32_768;
        let payload: Arc<Vec<u8>> = Arc::new((0..payload_len).map(|i| (i % 199) as u8).collect());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let running = Arc::new(AtomicBool::new(true));
        let running_c = running.clone();
        let payload_c = payload.clone();
        let srv = thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            while running_c.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut sock, _)) => {
                        let data = payload_c.clone();
                        thread::spawn(move || {
                            let mut buf = [0u8; 2048];
                            let n = sock.read(&mut buf).unwrap_or(0);
                            let req = String::from_utf8_lossy(&buf[..n]);
                            let spec = req
                                .lines()
                                .find(|l| l.to_ascii_lowercase().starts_with("range:"))
                                .and_then(|l| l.split_once(':'))
                                .map(|(_, v)| v.trim());
                            let Some((s, Some(e))) = parse_byte_range(spec) else {
                                // Simulate googlevideo rejecting unbounded Range / no Range with 403.
                                let _ = sock.write_all(
                                    b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                                );
                                return;
                            };
                            let total = data.len();
                            let end = e.min((total - 1) as u64);
                            let slice = &data[s as usize..=end as usize];
                            let hdr = format!(
                                "HTTP/1.1 206 Partial Content\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {s}-{end}/{total}\r\nContent-Length: {}\r\nContent-Type: video/mp4\r\nConnection: close\r\n\r\n",
                                slice.len()
                            );
                            let _ = sock.write_all(hdr.as_bytes());
                            let _ = sock.write_all(slice);
                        });
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });

        let proxy = StreamProxy::start().expect("proxy start");
        let id = 42u64;
        proxy
            .urls
            .write()
            .unwrap()
            .insert(id, format!("http://127.0.0.1:{port}/video.mp4"));

        // Issue a request with no Range header (mirrors mpv fallback / initial GET when un-prewarmed).
        let mut s = TcpStream::connect(format!("127.0.0.1:{}", proxy.port)).unwrap();
        s.write_all(format!("GET /{id} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").as_bytes())
            .unwrap();
        let mut raw = Vec::new();
        s.read_to_end(&mut raw).unwrap();
        let split = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let hdr = String::from_utf8_lossy(&raw[..split]);
        assert!(hdr.starts_with("HTTP/1.1 200 OK"), "unexpected hdr: {hdr}");
        assert_eq!(&raw[split + 4..], payload.as_slice());

        running.store(false, Ordering::Relaxed);
        let _ = srv.join();
    }

    #[test]
    fn mpv_audio_output_avoids_literal_auto_and_linux_drivers_on_non_linux() {
        let ao = default_mpv_audio_output();
        if cfg!(target_os = "linux") {
            assert_eq!(ao, Some("pipewire,pulse,alsa"));
        } else {
            assert_eq!(ao, None);
        }
        if let Some(val) = ao {
            assert!(!val.split(',').any(|d| d == "auto"));
        }
    }
}

/// Returns explicit `ao` driver preference for platforms that need one (Linux),
/// or `None` on macOS/Windows so libmpv uses its native default probe (`coreaudio`, `wasapi`, etc.).
fn default_mpv_audio_output() -> Option<&'static str> {
    #[cfg(target_os = "linux")]
    {
        Some("pipewire,pulse,alsa")
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}
