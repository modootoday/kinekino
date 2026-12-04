use super::document_wire::{DOCUMENT_PROTOCOL, DocRequest, DocResponse, PROTOCOL_FIELD};
use super::sandbox::{PluginSandboxMode, build_policy};
use super::{DocumentSpec, PluginManifest, integrity, stdio};
use kinekino_core::platform::process::{Deadline, SandboxNetwork, SpawnRequest};
use kinekino_core::source::document::{
    CatalogError, CatalogFetchPort, CatalogPage, Category, EpisodeDocumentData, ErrorKind,
    LocationRules, PageLocation, Provenance, RawDocument, ResourceKind,
};
use kinekino_process::infrastructure::os_policy::process;
use std::io::{BufRead, BufReader, Read, Write, pipe};
use std::time::{Duration, Instant};

/// Raw pages are bounded by the plugin; JSON byte arrays expand them, so allow headroom.
const MAX_REPLY_BYTES: u64 = 64 * 1024 * 1024;
const DOC_CALL_TOTAL: Duration = Duration::from_secs(60);
const DOC_CALL_CLEANUP: Duration = Duration::from_secs(5);

/// Location rules taken from a plugin manifest's `document` section.
pub struct DocumentRules(DocumentSpec);

impl DocumentRules {
    pub fn new(spec: DocumentSpec) -> Self {
        Self(spec)
    }
}

impl LocationRules for DocumentRules {
    fn host(&self) -> &str {
        &self.0.host
    }
    fn category_path(&self, category: Category) -> &str {
        let c = &self.0.categories;
        match category {
            Category::Airing => &c.airing,
            Category::Completed => &c.completed,
            Category::Movies => &c.movies,
        }
    }
    fn classify(&self, segments: &[&str]) -> Option<ResourceKind> {
        match self.0.kinds.get(*segments.first()?)?.as_str() {
            "series" => Some(ResourceKind::Series),
            "episode" => Some(ResourceKind::Episode),
            _ => None,
        }
    }
    fn stable_prefix(&self) -> &str {
        &self.0.stable_prefix
    }
}

/// `document/1` client: one owned plugin process per call via `OsPolicy::process()`.
pub struct DocumentPlugin {
    plugin: PluginManifest,
    revision: String,
    sandbox_mode: PluginSandboxMode,
}

fn transport(e: impl std::fmt::Display) -> CatalogError {
    CatalogError::new(ErrorKind::Transport, format!("document plugin: {e}"))
}

impl DocumentPlugin {
    /// Installs the manifest's location rules (first install wins) and reads the parser revision.
    pub fn open(plugin: PluginManifest) -> Result<Self, CatalogError> {
        Self::open_with_sandbox_mode(plugin, PluginSandboxMode::Enforced)
    }

    /// Opens a `document/1` plugin with an explicit sandbox mode (default [`PluginSandboxMode::Enforced`]).
    pub fn open_with_sandbox_mode(
        plugin: PluginManifest,
        sandbox_mode: PluginSandboxMode,
    ) -> Result<Self, CatalogError> {
        let spec = plugin
            .document
            .clone()
            .ok_or_else(|| transport("manifest has no document section"))?;
        let _ = kinekino_core::source::document::install_rules(Box::new(DocumentRules::new(spec)));
        let mut this = Self {
            plugin,
            revision: String::new(),
            sandbox_mode,
        };
        match this.call(&DocRequest::Revision)? {
            DocResponse::Revision(r) => this.revision = r,
            _ => return Err(transport("expected revision")),
        }
        Ok(this)
    }

    pub fn revision(&self) -> &str {
        &self.revision
    }

    fn call(&self, request: &DocRequest) -> Result<DocResponse, CatalogError> {
        let verified = integrity::verify_executable(&self.plugin).map_err(transport)?;
        let mut value = serde_json::to_value(request).map_err(transport)?;
        value[PROTOCOL_FIELD] = DOCUMENT_PROTOCOL.into();
        let (stdout_reader, stdout_writer) = pipe().map_err(transport)?;
        let (stdin_reader, stdin_writer) = pipe().map_err(transport)?;
        let deadline =
            Deadline::new(Instant::now(), DOC_CALL_TOTAL, DOC_CALL_CLEANUP).map_err(transport)?;
        let sandbox = match self.sandbox_mode {
            PluginSandboxMode::Enforced => Some(build_policy(&verified.cwd, SandboxNetwork::None)),
            PluginSandboxMode::UnsandboxedGranted => None,
        };
        let mut family = process()
            .spawn(
                SpawnRequest {
                    executable: verified.executable,
                    cwd: verified.cwd,
                    arguments: Vec::new(),
                    environment: None,
                    stdin: Some(stdio::file_from_pipe_reader(stdin_reader)),
                    stdout: stdio::file_from_pipe_writer(stdout_writer),
                    stderr: stdio::null_sink().map_err(transport)?,
                    deadline,
                    source: None,
                    fault: None,
                    sandbox,
                },
                None,
            )
            .map_err(|failure| transport(format!("spawn: {}", failure.error)))?;
        {
            let mut stdin = stdio::file_from_pipe_writer(stdin_writer);
            writeln!(stdin, "{value}").map_err(transport)?;
        }
        let stdout = stdio::file_from_pipe_reader(stdout_reader);
        let mut reply = String::new();
        let read = BufReader::new(stdout.take(MAX_REPLY_BYTES)).read_line(&mut reply);
        let _ = family.terminate_owned_family();
        let _ = family.poll_child();
        read.map_err(transport)?;
        match serde_json::from_str(reply.trim()).map_err(transport)? {
            DocResponse::Error(e) => Err(e),
            other => Ok(other),
        }
    }

    pub fn parse(&self, raw: &RawDocument) -> Result<CatalogPage, CatalogError> {
        match self.call(&DocRequest::Parse { raw: raw.clone() })? {
            DocResponse::Page(p) => Ok(p),
            _ => Err(transport("expected page")),
        }
    }

    pub fn parse_html(
        &self,
        location: &PageLocation,
        html: &str,
        provenance: Provenance,
    ) -> Result<CatalogPage, CatalogError> {
        let request = DocRequest::ParseHtml {
            location: location.as_str().into(),
            html: html.into(),
            provenance,
        };
        match self.call(&request)? {
            DocResponse::Page(p) => Ok(p),
            _ => Err(transport("expected page")),
        }
    }

    pub fn episode_document(&self, html: &[u8]) -> Result<EpisodeDocumentData, CatalogError> {
        match self.call(&DocRequest::EpisodeDocument {
            html: html.to_vec(),
        })? {
            DocResponse::Episode(e) => Ok(e),
            _ => Err(transport("expected episode document")),
        }
    }
}

impl CatalogFetchPort for DocumentPlugin {
    fn fetch(&self, location: &PageLocation) -> Result<RawDocument, CatalogError> {
        match self.call(&DocRequest::Fetch {
            location: location.as_str().into(),
        })? {
            DocResponse::Raw(r) => Ok(r),
            _ => Err(transport("expected raw document")),
        }
    }
}

/// Installs the test fixture layout (`catalog.example.test`, `/c/…` series, `/e/…`
/// episodes) when no plugin rules are installed yet. For tests and fixtures only.
pub fn install_fixture_rules() {
    let spec = DocumentSpec {
        host: "catalog.example.test".into(),
        categories: super::Categories {
            airing: "방영중".into(),
            completed: "종영".into(),
            movies: "극장판".into(),
        },
        kinds: [("c", "series"), ("e", "episode")]
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .collect(),
        stable_prefix: "catalog".into(),
    };
    let _ = kinekino_core::source::document::install_rules(Box::new(DocumentRules::new(spec)));
}
