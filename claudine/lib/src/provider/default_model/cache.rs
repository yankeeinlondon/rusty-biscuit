//! One invocation's default-model lookups and the findings already reported.
//!
//! Every task, group leg, and nested sequence of an invocation reads through
//! the same [`DefaultModelCache`] (held by the invocation context), so a
//! provider's files are read once per distinct input, and each unreadable
//! file or variable is reported once however many tasks met it.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use crate::provider::{Provider, provider_info};

use super::{
    ConfigPlatform, DefaultModelContext, DefaultModelLookup, DefaultModelSource, MAX_CONFIG_FILE_BYTES,
    UnreadableConfig, get_default_model,
};

/// The memo and report ledger of one invocation.
#[derive(Debug, Default)]
pub struct DefaultModelCache {
    entries: Mutex<HashMap<CacheKey, Arc<OnceLock<Arc<DefaultModelLookup>>>>>,
    reported: Mutex<HashSet<(Provider, DefaultModelSource)>>,
    cold: AtomicUsize,
    reused: AtomicUsize,
}

impl DefaultModelCache {
    /// [`get_default_model`] once per distinct input.
    ///
    /// The input is everything the provider's plan reads: platform, home,
    /// project directories (only for a provider that reads project files,
    /// and only when the launch includes them), and the values of the
    /// variables its plan names. Concurrent callers with the same input
    /// share one read: the first computes while the others wait for it.
    pub fn lookup(&self, provider: Provider, ctx: &DefaultModelContext<'_>) -> Arc<DefaultModelLookup> {
        let cell = {
            let mut entries = self.entries.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            Arc::clone(entries.entry(CacheKey::new(provider, ctx)).or_default())
        };
        let mut computed = false;
        let lookup = cell.get_or_init(|| {
            computed = true;
            Arc::new(get_default_model(provider, ctx))
        });
        let counter = if computed { &self.cold } else { &self.reused };
        counter.fetch_add(1, Ordering::Relaxed);
        Arc::clone(lookup)
    }

    /// The candidates of `lookup` this invocation has not reported yet, now
    /// marked reported. A file or variable is one finding per provider, so
    /// a broken file met by fifteen tasks is reported once.
    pub fn take_unreported(&self, lookup: &DefaultModelLookup) -> Vec<UnreadableConfig> {
        let mut reported = self.reported.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        lookup
            .unreadable
            .iter()
            .filter(|problem| reported.insert((problem.provider, problem.source.clone())))
            .cloned()
            .collect()
    }

    /// Lookups that read files.
    pub fn cold_lookups(&self) -> usize {
        self.cold.load(Ordering::Relaxed)
    }

    /// Lookups answered by an earlier one.
    pub fn reused_lookups(&self) -> usize {
        self.reused.load(Ordering::Relaxed)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct CacheKey {
    provider: Provider,
    platform: ConfigPlatform,
    home: Option<PathBuf>,
    cwd: Option<PathBuf>,
    repo_root: Option<PathBuf>,
    include_project_config: bool,
    variables: Vec<(&'static str, Variable)>,
}

/// A planned variable's value as the key holds it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Variable {
    Unset,
    Value(String),
    /// Over [`MAX_CONFIG_FILE_BYTES`]: every such value yields the same
    /// finding and no model, so the value itself is never copied.
    Oversize,
}

impl CacheKey {
    fn new(provider: Provider, ctx: &DefaultModelContext<'_>) -> Self {
        let spec = provider_info(provider).behavior.default_model_spec();
        let project = spec.project_scoped && ctx.include_project_config;
        Self {
            provider,
            platform: ctx.platform,
            home: ctx.home.map(PathBuf::from),
            cwd: ctx.cwd.filter(|_| project).map(PathBuf::from),
            repo_root: ctx.repo_root.filter(|_| project).map(PathBuf::from),
            include_project_config: ctx.include_project_config,
            variables: spec
                .variables
                .iter()
                .map(|name| {
                    let value = match ctx.var(name) {
                        None => Variable::Unset,
                        Some(value) if value.len() as u64 > MAX_CONFIG_FILE_BYTES => Variable::Oversize,
                        Some(value) => Variable::Value(value.to_string()),
                    };
                    (*name, value)
                })
                .collect(),
        }
    }
}
