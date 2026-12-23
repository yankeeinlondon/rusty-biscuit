//! Passive identification of event-template authoring documents.

use std::path::Path;
use simplified_schema::triggers::TriggerSource;

/// The trigger's identity, shared by schema and editor projections.
pub fn is_template_trigger(source: &TriggerSource) -> bool {
    source.file_name() == Some("user-event-template.trigger.yaml")
}

/// Extract a prefix from the template inventory's lexical layout.
/// This inspects spelling only and never resolves or opens a path.
pub fn template_prefix(path: &Path) -> Option<String> {
    if path.file_name()?.to_str()? != "event.md" { return None; }
    let components: Vec<_> = path.components().map(|part| part.as_os_str().to_str()).collect::<Option<_>>()?;
    let start = components.iter().rposition(|part| *part == "user-events")? + 1;
    if components.last() != Some(&"event.md") || start > components.len() - 1 {
        return None;
    }
    let prefix = components[start..components.len() - 1].join("/");
    Some(prefix)
}
