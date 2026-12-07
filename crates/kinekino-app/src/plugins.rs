//! `kinekino plugins list`: discovered source plugins as JSON (ADR 0011 M3), and the
//! player's 작품 탐색 catalog over the same plugins.
use crate::Env;
use kinekino_core::platform::process::SandboxNetwork;
use kinekino_core::source::{
    SourceCapability, SourceError, SourceItem, SourceItemKind, SourcePage, SourceProvider,
    SourceRef, StreamCandidate, ThumbnailImage,
};
use kinekino_player_ui::Catalog;
use kinekino_source_host::plugin_host::{
    ALLOW_UNSANDBOXED_ENV, PluginManifest, ProcessSource, default_dir, discover, enforcement_label,
    host_capabilities, mode_for_plugin, parse_unsandboxed_grants, sandbox_status,
};
use serde_json::json;
use std::path::PathBuf;

/// `KINEKINO_PLUGIN_DIR`, else the per-user data dir `kinekino/plugins`.
pub fn plugin_dir(env: &Env) -> Option<PathBuf> {
    default_dir(|k| env.get(k).map(str::to_owned))
}

pub fn discovered(env: &Env) -> Vec<PluginManifest> {
    plugin_dir(env).map(|d| discover(&d).0).unwrap_or_default()
}

pub fn list(env: &Env) -> String {
    let dir = plugin_dir(env);
    let (ok, bad) = dir.as_deref().map(discover).unwrap_or_default();
    let granted = parse_unsandboxed_grants(env.get(ALLOW_UNSANDBOXED_ENV));
    let caps = host_capabilities();
    let plugins: Vec<_> = ok
        .iter()
        .map(|p| {
            let network = if p.document.is_some() && p.source.capabilities.is_empty() {
                SandboxNetwork::None
            } else {
                SandboxNetwork::Any
            };
            let sandbox = sandbox_status(&p.source.id, network, &granted, &caps);
            json!({
                "id": p.source.id,
                "version": p.source.version,
                "api": p.source.api,
                "capabilities": p.source.capabilities.iter().map(|c| format!("{c:?}").to_lowercase()).collect::<Vec<_>>(),
                "media_hosts": p.source.media_hosts,
                "executable": p.executable,
                "document": p.document.is_some(),
                "sandbox": sandbox,
                "unsandboxed_granted": granted.contains(&p.source.id),
            })
        })
        .collect();
    let rejected: Vec<_> = bad
        .iter()
        .map(|(f, e)| json!({"manifest": f, "error": e}))
        .collect();
    json!({
        "dir": dir,
        "sandbox_capabilities": {
            "file_access": enforcement_label(caps.sandbox_file_access),
            "network": enforcement_label(caps.sandbox_network),
            "system_calls": enforcement_label(caps.sandbox_system_calls),
        },
        "plugins": plugins,
        "rejected": rejected,
    })
    .to_string()
}

/// 작품 탐색 over the discovered plugins that declare `browse`; one process per call.
pub struct PluginCatalog {
    sources: Vec<ProcessSource>,
}

impl PluginCatalog {
    pub fn discover(env: &Env) -> Self {
        let granted = parse_unsandboxed_grants(env.get(ALLOW_UNSANDBOXED_ENV));
        let sources = discovered(env)
            .into_iter()
            .filter(|p| p.source.supports(SourceCapability::Browse))
            .map(|p| {
                let mode = mode_for_plugin(&p.source.id, &granted);
                ProcessSource::new_with_sandbox_mode(p, mode)
            })
            .collect();
        Self { sources }
    }
}

impl PluginCatalog {
    fn provider(&self, id: &str) -> Result<&ProcessSource, SourceError> {
        self.sources
            .iter()
            .find(|s| s.manifest().id == id)
            .ok_or(SourceError::NotFound)
    }
}

impl Catalog for PluginCatalog {
    fn sources(&self) -> Vec<SourceItem> {
        self.sources
            .iter()
            .map(|s| {
                let id = s.manifest().id.clone();
                SourceItem {
                    reference: SourceRef {
                        provider: id.clone(),
                        id: String::new(),
                    },
                    title: id,
                    kind: SourceItemKind::Container,
                    thumbnail: None,
                }
            })
            .collect()
    }

    fn browse(&self, at: &SourceRef, page: u32) -> Result<SourcePage, SourceError> {
        self.sources
            .iter()
            .find(|s| s.manifest().id == at.provider)
            .ok_or(SourceError::NotFound)?
            .browse(at, page)
    }

    fn search(&self, provider: &str, query: &str, page: u32) -> Result<SourcePage, SourceError> {
        self.provider(provider)?.search(query, page)
    }

    fn resolve(&self, playable: &SourceRef) -> Result<Vec<StreamCandidate>, SourceError> {
        self.provider(&playable.provider)?.resolve(playable)
    }

    fn thumbnail(&self, provider: &str, url: &str) -> Result<ThumbnailImage, SourceError> {
        let source = self.provider(provider)?;
        kinekino_source_host::plugin_host::fetch_thumbnail(source.manifest(), url)
    }
}
