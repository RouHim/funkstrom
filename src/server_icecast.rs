use crate::fanout_buffer::SharedFanoutBuffer;
use crate::playback_director::TimelineSnapshot;
use crate::server_swagger;
use bytes::Bytes;

use crate::format::Format;
use crate::icy::{IcyWriter, METADATA_INTERVAL};
use crate::listener_session::{ListenerSession, LISTENER_IDLE_TIMEOUT};
use crate::listeners::Listeners;
use crate::log_text::log_safe;
use futures_core::Stream;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Instant;
use tokio::sync::mpsc::Receiver;
use tokio::sync::{mpsc, watch};
use warp::{http::HeaderMap, Filter, Reply};

pub(crate) use crate::icy::{
    extract_cover_from_file, render_info_page, InfoPageContext, StatusResponse, StreamLink,
    StreamStatus,
};

// JSON response structures for serialization
const VERSION: &str = include_str!(concat!(env!("OUT_DIR"), "/version.txt"));

/// How many audio blocks may wait for one listener's socket before the writer
/// waits for the client. Bounds the memory a stalled connection can pin.
const STREAM_QUEUE_DEPTH: usize = 32;

/// Headers every station response carries: browsers read the page and the JSON
/// endpoints, so no content sniffing, no referrer leakage, no framing by
/// another site, and a policy that forbids loading anything remote.
const SECURITY_HEADERS: [(&str, &str); 4] = [
    ("X-Content-Type-Options", "nosniff"),
    ("Referrer-Policy", "no-referrer"),
    ("X-Frame-Options", "SAMEORIGIN"),
    (
        "Content-Security-Policy",
        "default-src 'none'; img-src 'self' data:; media-src 'self'; font-src 'self'; \
         style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'; \
         base-uri 'none'; form-action 'none'; frame-ancestors 'self'",
    ),
];

/// Attach the station's security headers to a reply.
fn with_security_headers(reply: impl Reply) -> warp::reply::Response {
    let mut response = reply.into_response();
    let headers = response.headers_mut();
    for (name, value) in SECURITY_HEADERS {
        headers.insert(name, warp::http::HeaderValue::from_static(value));
    }
    response
}

/// Station identity: the same for every stream and every page.
#[derive(Clone)]
pub struct Station {
    pub name: String,
    pub description: String,
    pub genre: String,
}

impl Station {
    pub fn new(name: String, description: String, genre: String) -> Self {
        Self {
            name,
            description,
            genre,
        }
    }
}

/// One configured stream: its audio ring, its encoder settings and its
/// listenership. Built once per pipeline and shared with the routes.
#[derive(Clone)]
pub struct StreamEndpoint {
    name: String,
    buffer: SharedFanoutBuffer,
    bitrate: u32,
    format: Format,
    listeners: Listeners,
    is_paused: Arc<AtomicBool>,
}

impl StreamEndpoint {
    pub fn new(
        name: String,
        buffer: SharedFanoutBuffer,
        bitrate: u32,
        format: Format,
        listeners: Listeners,
        is_paused: Arc<AtomicBool>,
    ) -> Self {
        Self {
            name,
            buffer,
            bitrate,
            format,
            listeners,
            is_paused,
        }
    }
}

/// Artwork of the track currently rendered: its path, and the bytes plus MIME
/// type read from that path (`None` when the file carries no artwork).
type CoverCache = Arc<Mutex<Option<(String, Option<(Bytes, String)>)>>>;

#[derive(Clone)]
pub struct IcecastServer {
    streams: Arc<Vec<StreamEndpoint>>,
    station: Station,
    timeline_rx: watch::Receiver<TimelineSnapshot>,
    public_url: Option<String>,
    /// Absolute base for stream and page URLs, resolved once at construction so
    /// a request never has to guess the address it is served from.
    base_url: String,
    port: u16,
    start_time: Instant,
    /// Artwork of the track currently rendered, keyed by path so repeated page
    /// and cover requests do not re-read the file's tags.
    cover_cache: CoverCache,
}

fn split_hms(total_secs: u64) -> (u64, u64, u64) {
    (
        (total_secs / 3600),
        (total_secs % 3600) / 60,
        total_secs % 60,
    )
}

/// Inline replacement for `tokio_stream::wrappers::ReceiverStream`.
struct ReceiverStream<T> {
    rx: Mutex<Receiver<T>>,
}

impl<T> ReceiverStream<T> {
    fn new(rx: Receiver<T>) -> Self {
        Self { rx: Mutex::new(rx) }
    }
}

impl<T> Stream for ReceiverStream<T> {
    type Item = T;
    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<T>> {
        // A poisoned receiver means the producing side panicked, so the stream is
        // already dead. Ending it cleanly beats unwinding inside a connection task.
        match self.get_mut().rx.lock() {
            Ok(mut rx) => rx.poll_recv(cx),
            Err(_) => Poll::Ready(None),
        }
    }
}

impl IcecastServer {
    pub fn new(
        streams: Vec<StreamEndpoint>,
        station: Station,
        timeline_rx: watch::Receiver<TimelineSnapshot>,
        public_url: Option<String>,
        port: u16,
    ) -> Self {
        let base_url = public_url
            .clone()
            .unwrap_or_else(|| format!("http://localhost:{port}"));

        Self {
            streams: Arc::new(streams),
            station,
            timeline_rx,
            public_url,
            base_url,
            port,
            start_time: Instant::now(),
            cover_cache: Arc::new(Mutex::new(None)),
        }
    }

    /// The endpoint for `name`, or `None` when no such stream is configured.
    fn endpoint(&self, name: &str) -> Option<&StreamEndpoint> {
        self.streams.iter().find(|stream| stream.name == name)
    }

    /// Absolute URL of the artwork endpoint, only when the station advertises
    /// a public address clients outside this host could reach.
    fn cover_url(&self) -> Option<String> {
        self.public_url
            .as_ref()
            .map(|url| format!("{}/cover.jpg", url))
    }

    pub async fn start_server(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        if self.public_url.is_none() {
            log::warn!(
                "No public_url configured - album art and stream URLs will not be accessible from external clients"
            );
        }

        let server = Arc::new(self.clone());

        // Dynamic stream route handler: exactly `/stream`, never `/stream/x`.
        let stream_route = warp::path::param::<String>()
            .and(warp::path::end())
            .and(warp::get())
            .and(warp::header::headers_cloned())
            .and_then({
                let server = Arc::clone(&server);
                move |stream_name: String, headers: HeaderMap| {
                    let server = Arc::clone(&server);
                    async move { server.handle_stream_request(stream_name, headers).await }
                }
            });

        let status_route = warp::path("status".to_owned()).and(warp::get()).and_then({
            let server = Arc::clone(&server);
            move || {
                let server = Arc::clone(&server);
                async move { server.handle_status_request().await }
            }
        });

        let info_route = warp::path::end().and(warp::get()).and_then({
            let server = Arc::clone(&server);
            move || {
                let server = Arc::clone(&server);
                async move { server.handle_info_request().await }
            }
        });

        let favicon_bytes: Vec<u8> = include_bytes!("../favicon.ico").to_vec();
        let favicon_route = warp::path("favicon.ico".to_owned())
            .and(warp::get())
            .map(move || {
                warp::reply::with_header(favicon_bytes.clone(), "Content-Type", "image/x-icon")
            });

        // The page's typeface ships inside the binary: no third-party font host,
        // and the immutable cache header means listeners download it once.
        let font_bytes: Vec<u8> = include_bytes!("../archivo.woff2").to_vec();
        let font_route = warp::path("archivo.woff2".to_owned())
            .and(warp::get())
            .map(move || {
                warp::reply::with_header(
                    warp::reply::with_header(font_bytes.clone(), "Content-Type", "font/woff2"),
                    "Cache-Control",
                    "public, max-age=31536000, immutable",
                )
            });

        let current_route = warp::path("current".to_owned()).and(warp::get()).and_then({
            let server = Arc::clone(&server);
            move || {
                let server = Arc::clone(&server);
                async move { server.handle_current_request().await }
            }
        });

        let cover_route = warp::path("cover.jpg".to_owned())
            .and(warp::get())
            .and_then({
                let server = Arc::clone(&server);
                move || {
                    let server = Arc::clone(&server);
                    async move { server.handle_cover_request().await }
                }
            });

        // Swagger API documentation routes
        let swagger_ui_route = server_swagger::swagger_ui();
        let swagger_css_route = server_swagger::swagger_css();
        let swagger_js_route = server_swagger::swagger_bundle_js();
        let openapi_spec_route = server_swagger::openapi_spec();

        let routes = stream_route
            .or(status_route)
            .or(current_route)
            .or(cover_route)
            .or(swagger_ui_route)
            .or(swagger_css_route)
            .or(swagger_js_route)
            .or(openapi_spec_route)
            .or(info_route)
            .or(favicon_route)
            .or(font_route);
        let bind_addr = "0.0.0.0";
        if let Some(ref url) = self.public_url {
            log::info!("Starting Funkstrom server on {}", url);
            log::info!("API Docs: {}/api-docs", url);
        } else {
            log::info!("Starting Funkstrom server on {}:{}", bind_addr, self.port);
        }

        let addr: std::net::SocketAddr = format!("{}:{}", bind_addr, self.port).parse()?;
        warp::serve(routes).run(addr).await;
        Ok(())
    }

    async fn handle_stream_request(
        &self,
        stream_name: String,
        headers: HeaderMap,
    ) -> Result<impl Reply, warp::Rejection> {
        let endpoint = self
            .endpoint(&stream_name)
            .ok_or_else(warp::reject::not_found)?;

        log::info!(
            "New client connected for stream '{}'",
            log_safe(&stream_name)
        );

        let user_agent = headers
            .get("user-agent")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("Unknown");

        log::info!("Client User-Agent: {}", log_safe(user_agent));

        // Check for Range header - we don't support seeking in live streams
        if headers.contains_key("range") {
            log::warn!("Client attempted to seek on live stream, ignoring Range header");
        }

        // Detect ICY metadata support
        let icy_metadata_requested = headers
            .get("Icy-MetaData")
            .or_else(|| headers.get("icy-metadata"))
            .and_then(|v| v.to_str().ok())
            .map(|v| v.trim() == "1")
            .unwrap_or(false);

        let icy_metadata_supported = endpoint.format.supports_icy();
        let do_icy_metadata = icy_metadata_requested && icy_metadata_supported;

        if icy_metadata_requested && !icy_metadata_supported {
            log::debug!(
                "Client requested ICY metadata but format '{}' does not support it",
                endpoint.format
            );
        }

        // A listener that stops reading must not be able to grow the server: the
        // queue is bounded, so a stalled socket applies backpressure instead of
        // hoarding audio, and a send that makes no progress for the listener
        // timeout drops the connection.
        let (tx, rx) = mpsc::channel::<Result<Bytes, warp::Error>>(STREAM_QUEUE_DEPTH);
        let icy = do_icy_metadata.then(|| IcyWriter::new(METADATA_INTERVAL, self.cover_url()));

        let mut session = ListenerSession::new(
            endpoint.buffer.clone(),
            &endpoint.listeners,
            self.timeline_rx.clone(),
            icy,
            LISTENER_IDLE_TIMEOUT,
        )
        .map_err(|e| {
            log::error!("Failed to start listener session: {}", e);
            warp::reject::reject()
        })?;

        tokio::spawn(async move {
            while let Some(blocks) = session.next_blocks().await {
                for block in blocks {
                    match tokio::time::timeout(LISTENER_IDLE_TIMEOUT, tx.send(Ok(block))).await {
                        Ok(Ok(())) => {}
                        Ok(Err(_)) => {
                            log::info!("Client disconnected");
                            return;
                        }
                        Err(_) => {
                            log::warn!("Client stopped reading, dropping the connection");
                            return;
                        }
                    }
                }
            }
        });

        let stream = ReceiverStream::new(rx);

        let server_version = format!("{}/{}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));

        let mut response_builder = warp::http::Response::builder()
            .header("Content-Type", endpoint.format.mime())
            .header("Cache-Control", "no-cache, no-store")
            .header("Connection", "close")
            .header("Pragma", "no-cache")
            .header("Accept-Ranges", "none")
            .header("Access-Control-Allow-Origin", "*")
            .header("icy-name", &self.station.name)
            .header("icy-description", &self.station.description)
            .header("icy-genre", &self.station.genre)
            .header("icy-br", endpoint.bitrate.to_string())
            .header("Server", &server_version)
            .header("X-Content-Type-Options", "nosniff");

        if do_icy_metadata {
            response_builder =
                response_builder.header("icy-metaint", format!("{}", METADATA_INTERVAL));
        }

        let response = response_builder
            .body(warp::reply::stream(stream).into_response().into_body())
            .map_err(|e| {
                log::error!("Failed to build HTTP response: {}", e);
                warp::reject::reject()
            })?;

        Ok(response)
    }

    async fn handle_status_request(&self) -> Result<impl Reply, warp::Rejection> {
        let streams = self
            .streams
            .iter()
            .map(|stream| {
                let (chunks, bytes, is_running) = match stream.buffer.read() {
                    Ok(guard) => (guard.ring.len(), guard.current_bytes, true),
                    Err(e) => {
                        log::error!("Failed to read buffer status: {}", e);
                        (0, 0, false)
                    }
                };
                let is_paused = stream.is_paused.load(Ordering::SeqCst);
                let listeners = stream.listeners.count();

                let status = if is_running && is_paused {
                    "idle".to_string()
                } else if is_running {
                    "online".to_string()
                } else {
                    "offline".to_string()
                };

                StreamStatus {
                    name: stream.name.clone(),
                    bitrate: stream.bitrate,
                    status,
                    buffer_chunks: chunks,
                    buffer_bytes: bytes,
                    listeners,
                }
            })
            .collect();

        let response = StatusResponse {
            station_name: self.station.name.clone(),
            station_description: self.station.description.clone(),
            station_genre: self.station.genre.clone(),
            streams,
            uptime: {
                let (h, m, s) = split_hms(self.start_time.elapsed().as_secs());
                format!("{}h {}m {}s", h, m, s)
            },
            version: VERSION.to_string(),
        };

        let json = serde_json::to_string(&response).map_err(|e| {
            log::error!("Failed to serialize status response: {}", e);
            warp::reject::reject()
        })?;

        Ok(with_security_headers(warp::reply::with_header(
            json,
            "Content-Type",
            "application/json",
        )))
    }

    async fn handle_current_request(&self) -> Result<impl Reply, warp::Rejection> {
        let snapshot = self.timeline_rx.borrow().clone();
        let json = snapshot.current_metadata.to_json();

        Ok(with_security_headers(warp::reply::with_header(
            json,
            "Content-Type",
            "application/json",
        )))
    }

    async fn handle_cover_request(&self) -> Result<impl Reply, warp::Rejection> {
        let snapshot = self.timeline_rx.borrow().clone();

        match self.cover_for(&snapshot.current_metadata.file_path).await {
            Some((data, mime)) => {
                let response = warp::http::Response::builder()
                    .header("Content-Type", mime)
                    .header("Cache-Control", "public, max-age=60")
                    .header("X-Content-Type-Options", "nosniff")
                    .body(data)
                    .map_err(|_| warp::reject::reject())?;
                Ok(response)
            }
            None => Ok(warp::http::Response::builder()
                .status(warp::http::StatusCode::NO_CONTENT)
                .body(Bytes::new())
                .map_err(|_| warp::reject::reject())?),
        }
    }

    /// Artwork for the track at `file_path`, or `None` when it carries none.
    ///
    /// Read once per track on a blocking worker and answered from memory
    /// afterwards: a request flood must not become a stream of disk reads, and
    /// tag parsing must not occupy an async worker.
    async fn cover_for(&self, file_path: &str) -> Option<(Bytes, String)> {
        if file_path.is_empty() {
            return None;
        }

        if let Ok(cache) = self.cover_cache.lock() {
            if let Some((cached_path, cover)) = cache.as_ref() {
                if cached_path == file_path {
                    return cover.clone();
                }
            }
        }

        let path = std::path::PathBuf::from(file_path);
        let cover = tokio::task::spawn_blocking(move || {
            extract_cover_from_file(&path).map(|(data, mime)| (Bytes::from(data), mime))
        })
        .await
        .ok()
        .flatten();

        if let Ok(mut cache) = self.cover_cache.lock() {
            *cache = Some((file_path.to_string(), cover.clone()));
        }

        cover
    }

    async fn handle_info_request(&self) -> Result<impl Reply, warp::Rejection> {
        let snapshot = self.timeline_rx.borrow().clone();
        let metadata = &snapshot.current_metadata;

        let base_url = self.base_url.clone();

        // Build streams list for template context
        let streams: Vec<StreamLink> = self
            .streams
            .iter()
            .enumerate()
            .map(|(index, stream)| StreamLink {
                name: stream.name.clone(),
                bitrate: stream.bitrate,
                url: format!("{}/{}", base_url, stream.name),
                mime: stream.format.mime().to_string(),
                format: stream.format.to_string(),
                listeners: stream.listeners.count(),
                is_active: index == 0,
            })
            .collect();

        // Use the first stream for the audio player
        let first = self.streams.first();
        let first_stream = first
            .map(|s| s.name.clone())
            .unwrap_or_else(|| "stream".to_string());
        let first_bitrate = first.map(|s| s.bitrate).unwrap_or(128);
        let first_mime = first.map(|s| s.format.mime()).unwrap_or("audio/mpeg");
        let total_listeners: usize = streams.iter().map(|s| s.listeners).sum();

        let uptime = {
            let (h, m, s) = split_hms(self.start_time.elapsed().as_secs());
            format!("{h:02}:{m:02}:{s:02}")
        };

        // The page decides between artwork and the station ident before it
        // ships: a no-script visitor never gets a broken image for a track
        // without embedded art. The answer is cached per track path.
        const NO_COVER: &str =
            "data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";
        let cover_src = if self
            .cover_for(&snapshot.current_metadata.file_path)
            .await
            .is_some()
        {
            "/cover.jpg".to_string()
        } else {
            NO_COVER.to_string()
        };

        let context = InfoPageContext {
            station_name: self.station.name.clone(),
            track_title: metadata.title.clone(),
            track_artist: metadata.artist.clone(),
            album: metadata.album.clone(),
            station_description: self.station.description.clone(),
            station_genre: self.station.genre.clone(),
            bitrate: first_bitrate,
            public_url: base_url.clone(),
            streams,
            first_stream,
            first_mime: first_mime.to_string(),
            version: VERSION.to_string(),
            listeners: total_listeners,
            uptime,
            cover_src,
        };

        const TEMPLATE_STR: &str = include_str!("../templates/info.html");
        let rendered = render_info_page(&context, TEMPLATE_STR);

        Ok(with_security_headers(warp::reply::with_header(
            rendered,
            "Content-Type",
            "text/html; charset=utf-8",
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fanout_buffer::FanoutBuffer;

    #[test]
    fn given_endpoints_when_reporting_status_then_each_reports_its_own_listeners() {
        let quiet = StreamEndpoint::new(
            "quiet".to_string(),
            FanoutBuffer::new(10, 1024).shared(),
            128,
            Format::Mp3,
            Listeners::new(),
            Arc::new(AtomicBool::new(false)),
        );
        let busy = StreamEndpoint::new(
            "busy".to_string(),
            FanoutBuffer::new(10, 1024).shared(),
            320,
            Format::Mp3,
            Listeners::new(),
            Arc::new(AtomicBool::new(false)),
        );
        let _listener = busy.listeners.acquire();

        assert_eq!(quiet.listeners.count(), 0);
        assert_eq!(busy.listeners.count(), 1);
    }

    #[test]
    fn given_stream_status_with_listeners_when_serialized_then_json_contains_listeners() {
        let status = StreamStatus {
            name: "test_stream".to_string(),
            bitrate: 128,
            status: "online".to_string(),
            buffer_chunks: 10,
            buffer_bytes: 4096,
            listeners: 5,
        };

        let json = serde_json::to_string(&status).expect("serialization failed");
        assert!(json.contains("\"listeners\":5"));
    }
}
