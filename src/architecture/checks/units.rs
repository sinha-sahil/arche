use syn::Item;

use crate::architecture::{ArchError, Finding, Role, Unit, Workspace, parse};

pub(crate) fn list_extra_units<'a>(
    units: impl Iterator<Item = &'a Unit>,
    allowed: &[&str],
) -> Vec<&'a Unit> {
    units
        .filter(|unit| !allowed.contains(&unit.name.as_str()))
        .collect()
}

pub fn find_extra_units(ws: &Workspace, role: Role, allowed: &[&str]) -> Vec<Finding> {
    list_extra_units(ws.units(role), allowed)
        .into_iter()
        .map(|unit| {
            Finding::new(
                format!("{}: an extra {role:?} crate", unit.name),
                ws.to_relative(&unit.manifest),
            )
        })
        .collect()
}

fn describe_module(item: &Item) -> Option<String> {
    let Item::Mod(m) = item else {
        return None;
    };
    if m.content.is_some() {
        return Some(format!("mod {} (inline)", m.ident));
    }
    if m.attrs.iter().any(|a| a.path().is_ident("path")) {
        return Some(format!("mod {} (path)", m.ident));
    }
    Some(format!("mod {}", m.ident))
}

pub(crate) fn list_extra_modules(root_file: &syn::File, allowed: &[&str]) -> Vec<String> {
    root_file
        .items
        .iter()
        .filter_map(describe_module)
        .filter(|name| !allowed.contains(&name.as_str()))
        .collect()
}

pub fn find_extra_modules(
    ws: &Workspace,
    role: Role,
    allowed: &[&str],
) -> Result<Vec<Finding>, ArchError> {
    ws.units(role)
        .map(|unit| {
            let root_file = parse(&unit.root_file)?;
            Ok(list_extra_modules(&root_file, allowed)
                .into_iter()
                .map(|name| {
                    Finding::new(
                        format!("{}: {name}", unit.name),
                        ws.to_relative(&unit.root_file),
                    )
                })
                .collect::<Vec<_>>())
        })
        .collect::<Result<Vec<_>, ArchError>>()
        .map(|lists| lists.concat())
}

#[cfg(test)]
#[path = "../../../tests/architecture/checks/units.rs"]
mod tests;
