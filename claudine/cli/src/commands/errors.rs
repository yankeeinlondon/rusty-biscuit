use biscuit_terminal::components::prose::Prose;
use biscuit_terminal::components::renderable::TerminalRenderable;
use biscuit_terminal::components::table::table::{Table, TableCellContent};
use biscuit_terminal::utils::block_constraint::visible_width;
use clap::Args;
use color_eyre::eyre::Result;
use darkmatter::user_events::{Classification, catalog::embedded_catalog};

use crate::commands::context_render::{configure_shared_table, inline_code_text, render_table_resilient, report_column, TableLayout};
use crate::log;

/// Arguments for the `claudine errors` subcommand.
#[derive(Debug, Args)]
pub struct ErrorsArgs {
    /// Emit classifications and retained routine context as JSON.
    #[arg(long)]
    pub json: bool,
}

fn inventory() -> Result<Vec<serde_json::Value>> {
    let catalog = embedded_catalog().map_err(color_eyre::eyre::Report::new)?;
    Ok(darkmatter::lifecycle::host_profile::builtin_error_codes("claudine").into_iter().map(|(code, detail)| {
        let Ok(classification) = code.parse::<Classification>() else {
            assert_eq!(code, "composition.cancelled", "only admitted routine context is inventoried");
            return serde_json::json!({"code":code, "severity":claudine::diagnostics::code_spec(&code).expect("registered routine context").severity().as_str(), "detail":detail});
        };
        let template = catalog.select(classification).expect("active classification has a template");
        let mut entry = serde_json::json!({
            "code": code,
            "type": classification.type_segment(),
            "subtype": classification.subtype(),
            "severity": template.severity(),
            "detail": detail,
        });
        if let Some(kind) = classification.kind() { entry["kind"] = kind.into(); }
        entry
    }).collect())
}

/// Show the classification contract and the routine cancellation context.
pub fn run(args: ErrorsArgs) -> Result<()> {
    let entries = inventory()?;
    if args.json {
        log::data(&serde_json::to_string_pretty(&entries)?);
        return Ok(());
    }
    let term = log::terminal();
    log::data(&Prose::new("<blue><b>Claudine User Event Codes</b></blue>").render(&term));
    log::data("Severity is the template default; origin and disposition describe each occurrence.");
    let code_width = entries.iter().map(|entry| visible_width(&format!("`{}`", entry["code"].as_str().unwrap())) as usize).max().unwrap_or(4);
    let mut groups = std::collections::BTreeMap::<String, Vec<&serde_json::Value>>::new();
    for entry in &entries { groups.entry(entry["type"].as_str().unwrap_or("routine").to_owned()).or_default().push(entry); }
    for (event_type, entries) in groups {
        log::data("");
        log::data(&Prose::new(format!("<blue><b>{event_type}</b></blue>")).render(&term));
        let rendered = render_table_resilient(&term, |layout| {
            let mut code = report_column("Code");
            if layout == TableLayout::Pinned { code = code.with_min_width(code_width).with_max_width(code_width); }
            let mut table = Table::new().with_columns(vec![code, report_column("Severity"), report_column("Detail")]);
            configure_shared_table(&mut table);
            for entry in &entries {
                let detail = entry["detail"].as_array().unwrap().iter().map(|field| format!("`{}`", field.as_str().unwrap())).collect::<Vec<_>>().join(", ");
                let row: Vec<TableCellContent> = vec![
                    inline_code_text(&format!("`{}`", entry["code"].as_str().unwrap()), &term).into(),
                    entry["severity"].as_str().unwrap().into(),
                    inline_code_text(&detail, &term).into(),
                ];
                table.add_row(row);
            }
            table
        });
        log::data(&rendered);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inventory_matches_active_catalog_and_omits_retired_aliases() {
        let entries = inventory().unwrap();
        assert_eq!(entries.len(), darkmatter::lifecycle::host_profile::builtin_error_codes("claudine").len());
        let cap = entries.iter().find(|entry| entry["code"] == "agent/plan-capped").unwrap();
        assert_eq!(cap["type"], "agent");
        assert_eq!(cap["subtype"], "plan-capped");
        assert!(cap.get("category").is_none());
        assert!(entries.iter().all(|entry| !entry["code"].as_str().unwrap().contains('.') || entry["code"] == "composition.cancelled"));
        let cancellation = entries.iter().find(|entry| entry["code"] == "composition.cancelled").unwrap();
        assert_eq!(cancellation["detail"], serde_json::json!(["group", "leg", "cause"]));
        assert!(cancellation.get("type").is_none());
        assert!(cancellation.get("subtype").is_none());
    }

    /// Every entry, its severity, and its ordered detail array equal what a
    /// catalog prepared here from the embedded sources (not the process-wide
    /// cache) selects for each active code, plus the routine cancellation.
    #[test]
    fn inventory_equals_the_uncached_source_catalog() {
        use darkmatter::user_events::catalog::{ACTIVE_CLASSIFICATIONS, PreparedCatalog, embedded_sources};

        let catalog = PreparedCatalog::parse(embedded_sources().iter().copied()).unwrap();
        let mut expected: Vec<serde_json::Value> = ACTIVE_CLASSIFICATIONS.iter().map(|code| {
            let template = catalog.select(code.parse().unwrap()).unwrap_or_else(|| panic!("{code} selects a template"));
            let detail: Vec<&String> = template.detail_declaration().as_object().unwrap().keys().filter(|name| !name.starts_with('$')).collect();
            let segments: Vec<&str> = code.split('/').collect();
            let mut entry = serde_json::json!({"code": code, "type": segments[0], "subtype": segments[1], "severity": template.severity(), "detail": detail});
            if let Some(kind) = segments.get(2) { entry["kind"] = (*kind).into(); }
            entry
        }).collect();
        expected.push(serde_json::json!({"code": "composition.cancelled", "severity": "warning", "detail": ["group", "leg", "cause"]}));
        expected.sort_by(|left, right| left["code"].as_str().cmp(&right["code"].as_str()));
        assert_eq!(inventory().unwrap(), expected);
    }
}
