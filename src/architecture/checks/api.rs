use syn::Item;

use super::exports::list_exports;
use crate::architecture::{ArchError, Finding, Role, Workspace, parse};

pub(crate) fn to_type_name(crate_name: &str, suffix: &str) -> String {
    let pascal: String = crate_name
        .split(['_', '-'])
        .map(|word| {
            let mut chars = word.chars();
            chars
                .next()
                .map(|first| first.to_uppercase().chain(chars).collect::<String>())
                .unwrap_or_default()
        })
        .collect();
    format!("{pascal}{suffix}")
}

fn is_allowed_reexport(export: &str, sources: &[&str]) -> bool {
    export.strip_prefix("pub use crate::").is_some_and(|path| {
        sources
            .iter()
            .any(|source| path.starts_with(&format!("{source}::")))
    })
}

pub(crate) fn list_api_extras(
    api: &syn::File,
    crate_name: &str,
    suffix: &str,
    sources: &[&str],
) -> Vec<String> {
    let expected = format!("pub trait {}", to_type_name(crate_name, suffix));
    let mut seen_trait = false;
    let mut extras = Vec::new();
    for export in api.items.iter().flat_map(|item: &Item| list_exports(item)) {
        if export == expected && !seen_trait {
            seen_trait = true;
            continue;
        }
        if export == "pub fn build" || is_allowed_reexport(&export, sources) {
            continue;
        }
        extras.push(export);
    }
    extras
}

pub fn find_api_extras(
    ws: &Workspace,
    suffix: &str,
    sources: &[&str],
) -> Result<Vec<Finding>, ArchError> {
    ws.units(Role::Service)
        .map(|unit| {
            let api = unit.root_file.with_file_name("api.rs");
            if !api.exists() {
                return Ok(vec![Finding::new(
                    format!("{}: no api.rs", unit.name),
                    ws.to_relative(&unit.root_file),
                )]);
            }
            Ok(list_api_extras(&parse(&api)?, &unit.name, suffix, sources)
                .into_iter()
                .map(|extra| Finding::new(format!("{}: {extra}", unit.name), ws.to_relative(&api)))
                .collect::<Vec<_>>())
        })
        .collect::<Result<Vec<_>, ArchError>>()
        .map(|lists| lists.concat())
}

#[cfg(test)]
#[path = "../../../tests/architecture/checks/api.rs"]
mod tests;
