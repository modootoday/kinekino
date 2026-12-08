use super::sandbox::PluginSandboxMode;
use super::worker::{self, PluginWorker};
use super::{PluginManifest, wire};
use kinekino_core::source::{
    EpisodeAdjacency, SourceCapability, SourceError, SourceItem, SourceItemKind, SourceManifest,
    SourcePage, SourceProvider, SourceRef, StreamCandidate, ThumbnailImage,
};
use std::io::Cursor;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const MAX_THUMBNAIL_BYTES: usize = 2 * 1024 * 1024;
const MAX_THUMBNAIL_DIM: u32 = 512;

pub struct ProcessSource {
    plugin: PluginManifest,
    worker: Arc<Mutex<PluginWorker>>,
}

impl ProcessSource {
    pub fn new(plugin: PluginManifest) -> Self {
        Self::new_with_sandbox_mode(plugin, PluginSandboxMode::Enforced)
    }

    /// Creates a source worker with an explicit sandbox mode (default [`PluginSandboxMode::Enforced`]).
    pub fn new_with_sandbox_mode(plugin: PluginManifest, sandbox_mode: PluginSandboxMode) -> Self {
        let worker = PluginWorker::new(
            plugin.clone(),
            worker::DEFAULT_CALL_TIMEOUT,
            worker::DEFAULT_IDLE_TIMEOUT,
        )
        .with_sandbox_mode(sandbox_mode);
        Self {
            plugin,
            worker: Arc::new(Mutex::new(worker)),
        }
    }

    /// Test/harness entry: pin call and idle timeouts.
    pub fn with_timeouts(
        plugin: PluginManifest,
        call_timeout: Duration,
        idle_timeout: Duration,
    ) -> Self {
        let worker = PluginWorker::new(plugin.clone(), call_timeout, idle_timeout);
        Self {
            plugin,
            worker: Arc::new(Mutex::new(worker)),
        }
    }

    /// PID of the ready worker process, if any (contract tests).
    pub fn worker_pid(&self) -> Option<u32> {
        self.worker.lock().ok().and_then(|w| w.pid())
    }

    fn call(
        &self,
        capability: SourceCapability,
        request: &wire::Request,
    ) -> Result<wire::Response, SourceError> {
        let mut guard = self
            .worker
            .lock()
            .map_err(|_| SourceError::Unavailable("worker lock poisoned".into()))?;
        guard.call(capability, request, Some(Arc::clone(&self.worker)))
    }

    fn page(
        &self,
        capability: SourceCapability,
        request: wire::Request,
    ) -> Result<SourcePage, SourceError> {
        match self.call(capability, &request)? {
            wire::Response::Page { items, next_page } => {
                Ok(map_page(&self.plugin.source, items, next_page))
            }
            _ => Err(SourceError::Invalid("plugin reply: expected page".into())),
        }
    }
}

pub(crate) fn map_page(
    manifest: &SourceManifest,
    items: Vec<wire::Item>,
    next_page: Option<u32>,
) -> SourcePage {
    SourcePage {
        items: items
            .into_iter()
            .map(|i| SourceItem {
                reference: from_wire(i.reference),
                title: i.title,
                kind: match i.kind {
                    Some(wire::ItemKind::Playable) => SourceItemKind::Playable,
                    _ => SourceItemKind::Container,
                },
                thumbnail: i.thumbnail.filter(|u| validate_media_url(manifest, u)),
            })
            .collect(),
        next_page,
    }
}

pub(crate) fn map_streams(
    manifest: &SourceManifest,
    streams: Vec<wire::Stream>,
) -> Result<Vec<StreamCandidate>, SourceError> {
    if !streams.iter().all(|s| validate_media_url(manifest, &s.url)) {
        return Err(SourceError::Invalid(
            "stream host not declared in manifest".into(),
        ));
    }
    Ok(streams
        .into_iter()
        .map(|s| StreamCandidate {
            url: s.url,
            headers: s.headers,
        })
        .collect())
}

pub(crate) fn validate_media_url(manifest: &SourceManifest, url: &str) -> bool {
    url_host(url).is_some_and(|h| manifest.allows_media_host(&h))
}

/// Fetches and decodes one item thumbnail within `manifest.media_hosts`, rejecting
/// redirects, non-HTTPS remote URLs, oversized payloads, and images > 512x512.
pub fn fetch_thumbnail(
    manifest: &SourceManifest,
    url: &str,
) -> Result<ThumbnailImage, SourceError> {
    let (parsed, _) = parse_media_url(url)
        .filter(|(_, h)| manifest.allows_media_host(h))
        .ok_or_else(|| SourceError::Invalid("thumbnail host not declared in manifest".into()))?;
    let https_only = parsed.scheme() == "https";
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .referer(false)
        .pool_max_idle_per_host(0)
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(10))
        .https_only(https_only)
        .build()
        .map_err(|e| SourceError::Unavailable(e.to_string()))?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| SourceError::Unavailable(e.to_string()))?;
    let bytes = rt.block_on(async move {
        let mut resp = client
            .get(parsed)
            .send()
            .await
            .map_err(|e| SourceError::Unavailable(e.to_string()))?;
        if !resp.status().is_success() {
            return Err(SourceError::Unavailable(format!(
                "thumbnail status {}",
                resp.status().as_u16()
            )));
        }
        if !resp
            .url()
            .host_str()
            .is_some_and(|h| manifest.allows_media_host(h))
        {
            return Err(SourceError::Invalid(
                "thumbnail host changed unexpectedly".into(),
            ));
        }
        if resp
            .content_length()
            .is_some_and(|len| len > MAX_THUMBNAIL_BYTES as u64)
        {
            return Err(SourceError::Invalid("thumbnail exceeds 2 MiB limit".into()));
        }
        let mut buf = Vec::new();
        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| SourceError::Unavailable(e.to_string()))?
        {
            if buf.len().saturating_add(chunk.len()) > MAX_THUMBNAIL_BYTES {
                return Err(SourceError::Invalid("thumbnail exceeds 2 MiB limit".into()));
            }
            buf.extend_from_slice(&chunk);
        }
        Ok(buf)
    })?;
    decode_thumbnail_bytes(&bytes)
}

fn decode_thumbnail_bytes(bytes: &[u8]) -> Result<ThumbnailImage, SourceError> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| SourceError::Invalid(e.to_string()))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_THUMBNAIL_DIM);
    limits.max_image_height = Some(MAX_THUMBNAIL_DIM);
    limits.max_alloc = Some((MAX_THUMBNAIL_DIM as u64) * (MAX_THUMBNAIL_DIM as u64) * 8);
    reader.limits(limits);
    let img = reader
        .decode()
        .map_err(|e| SourceError::Invalid(format!("thumbnail decode: {e}")))?;
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    if width == 0 || height == 0 || width > MAX_THUMBNAIL_DIM || height > MAX_THUMBNAIL_DIM {
        return Err(SourceError::Invalid(
            "thumbnail dimensions out of bounds".into(),
        ));
    }
    Ok(ThumbnailImage {
        width,
        height,
        rgba: rgba.into_raw(),
    })
}

fn to_wire(r: &SourceRef) -> wire::Ref {
    wire::Ref {
        provider: r.provider.clone(),
        id: r.id.clone(),
    }
}
fn from_wire(r: wire::Ref) -> SourceRef {
    SourceRef {
        provider: r.provider,
        id: r.id,
    }
}

impl SourceProvider for ProcessSource {
    fn manifest(&self) -> &SourceManifest {
        &self.plugin.source
    }
    fn browse(&self, category: &SourceRef, page: u32) -> Result<SourcePage, SourceError> {
        self.page(
            SourceCapability::Browse,
            wire::Request::Browse {
                category: to_wire(category),
                page,
            },
        )
    }
    fn search(&self, query: &str, page: u32) -> Result<SourcePage, SourceError> {
        self.page(
            SourceCapability::Search,
            wire::Request::Search {
                query: query.into(),
                page,
            },
        )
    }
    fn series(&self, series: &SourceRef) -> Result<SourcePage, SourceError> {
        self.page(
            SourceCapability::Series,
            wire::Request::Series {
                series: to_wire(series),
            },
        )
    }
    fn episode(&self, episode: &SourceRef) -> Result<EpisodeAdjacency, SourceError> {
        match self.call(
            SourceCapability::Episode,
            &wire::Request::Episode {
                episode: to_wire(episode),
            },
        )? {
            wire::Response::Adjacency { previous, next } => Ok(EpisodeAdjacency {
                previous: previous.map(from_wire),
                next: next.map(from_wire),
            }),
            _ => Err(SourceError::Invalid(
                "plugin reply: expected adjacency".into(),
            )),
        }
    }
    fn resolve(&self, episode: &SourceRef) -> Result<Vec<StreamCandidate>, SourceError> {
        match self.call(
            SourceCapability::Resolve,
            &wire::Request::Resolve {
                episode: to_wire(episode),
            },
        )? {
            wire::Response::Streams { streams } => map_streams(&self.plugin.source, streams),
            _ => Err(SourceError::Invalid(
                "plugin reply: expected streams".into(),
            )),
        }
    }
}

/// Parses and validates an `https://` or loopback `http://` media URL with WHATWG URL
/// rules, rejecting ASCII control/space chars, backslash authority spoofs, and userinfo.
fn parse_media_url(url: &str) -> Option<(reqwest::Url, String)> {
    if url.bytes().any(|b| b.is_ascii_control() || b == b' ') {
        return None;
    }
    let (rest, plain) = match url.strip_prefix("https://") {
        Some(r) => (r, false),
        None => (url.strip_prefix("http://")?, true),
    };
    let raw_authority = rest.split(['/', '?', '#']).next()?;
    if raw_authority.is_empty() || raw_authority.contains(['\\', '@']) {
        return None;
    }
    let parsed = reqwest::Url::parse(url).ok()?;
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return None;
    }
    let expected_scheme = if plain { "http" } else { "https" };
    if parsed.scheme() != expected_scheme {
        return None;
    }
    let host = parsed.host_str()?.to_owned();
    (!plain || matches!(host.as_str(), "127.0.0.1" | "localhost" | "[::1]"))
        .then_some((parsed, host))
}

/// Host of an `https://` stream URL. Plain `http://` is accepted only for loopback hosts
/// (a local test server or a plugin's own local proxy), and still needs the manifest entry.
fn url_host(url: &str) -> Option<String> {
    parse_media_url(url).map(|(_, host)| host)
}

#[cfg(test)]
mod url_tests {
    use super::url_host;

    #[test]
    fn https_any_host_plain_http_only_loopback() {
        assert_eq!(
            url_host("https://media.example.test:8443/a").as_deref(),
            Some("media.example.test")
        );
        assert_eq!(url_host("https://u@media.example.test/a"), None);
        assert_eq!(url_host("http://u:p@127.0.0.1:8765/a.mp4"), None);
        assert_eq!(
            url_host("https://evil.example.test\\@media.example.test/a"),
            None
        );
        assert_eq!(
            url_host("http://evil.example.test\\@127.0.0.1:8765/a.mp4"),
            None
        );
        assert_eq!(
            url_host("http://127.0.0.1:8765/a.mp4").as_deref(),
            Some("127.0.0.1")
        );
        assert_eq!(
            url_host("http://[::1]:8765/a.mp4").as_deref(),
            Some("[::1]")
        );
        assert_eq!(url_host("http://media.example.test/a"), None);
        assert_eq!(url_host("file:///etc/passwd"), None);
    }
}
