use std::collections::BTreeSet;

use syn::visit::{self, Visit};
use syn::{ItemMod, ItemUse, Macro, UseTree};

use super::api::to_type_name;
use super::cycles::list_rust_files;
use crate::architecture::{ArchError, Finding, Role, Workspace, parse};

struct Crates<'a> {
    services: &'a BTreeSet<String>,
}

struct LocalNames<'a> {
    crates: &'a Crates<'a>,
    names: BTreeSet<String>,
}

struct ForeignPaths<'a> {
    crates: &'a Crates<'a>,
    local: &'a BTreeSet<String>,
    found: BTreeSet<String>,
}

fn list_bound_names(tree: &UseTree) -> Vec<String> {
    match tree {
        UseTree::Path(p) => list_bound_names(&p.tree),
        UseTree::Name(n) => vec![n.ident.to_string()],
        UseTree::Rename(r) => vec![r.rename.to_string()],
        UseTree::Glob(_) => vec![],
        UseTree::Group(g) => g.items.iter().flat_map(list_bound_names).collect(),
    }
}

fn read_root(tree: &UseTree) -> Option<String> {
    match tree {
        UseTree::Path(p) => Some(p.ident.to_string()),
        UseTree::Name(n) => Some(n.ident.to_string()),
        UseTree::Rename(r) => Some(r.ident.to_string()),
        UseTree::Glob(_) | UseTree::Group(_) => None,
    }
}

fn list_use_lines(tree: &UseTree) -> Vec<String> {
    match tree {
        UseTree::Path(p) => list_use_lines(&p.tree)
            .into_iter()
            .map(|rest| format!("{}::{rest}", p.ident))
            .collect(),
        UseTree::Name(n) => vec![n.ident.to_string()],
        UseTree::Rename(r) => vec![format!("{} as {}", r.ident, r.rename)],
        UseTree::Glob(_) => vec!["*".to_string()],
        UseTree::Group(g) => g.items.iter().flat_map(list_use_lines).collect(),
    }
}

impl<'ast> Visit<'ast> for LocalNames<'_> {
    fn visit_item_use(&mut self, item: &'ast ItemUse) {
        let foreign = item.leading_colon.is_some()
            || read_root(&item.tree).is_some_and(|root| self.crates.services.contains(&root));
        if !foreign {
            self.names.extend(list_bound_names(&item.tree));
        }
    }

    fn visit_item_mod(&mut self, item: &'ast ItemMod) {
        self.names.insert(item.ident.to_string());
        visit::visit_item_mod(self, item);
    }
}

impl ForeignPaths<'_> {
    fn record(&mut self, line: &str, leading_colon: bool) {
        let root = read_line_root(line);
        let foreign =
            self.crates.services.contains(root) && (leading_colon || !self.local.contains(root));
        if foreign {
            self.found.insert(line.to_string());
        }
    }
}

fn read_line_root(line: &str) -> &str {
    let head = line.split("::").next().unwrap_or(line);
    head.split(" as ").next().unwrap_or(head)
}

fn is_past_module(line: &str, allowed: &str) -> bool {
    let mut segments = line.split("::");
    let Some(root) = segments.next() else {
        return false;
    };
    if root.contains(" as ") {
        return true;
    }
    let Some(second) = segments.next() else {
        return false;
    };
    let second = second.split(" as ").next().unwrap_or(second);
    second != allowed && second != "self"
}

fn names_handle(line: &str, suffix: &str) -> bool {
    let last = line.rsplit("::").next().unwrap_or(line);
    let last = last.split(" as ").next().unwrap_or(last);
    line.contains("::") && last == to_type_name(read_line_root(line), suffix)
}

fn is_path_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == ':'
}

fn list_macro_paths(tokens: &str) -> Vec<(String, bool)> {
    tokens
        .replace(" :: ", "::")
        .split(|c: char| !is_path_char(c))
        .filter(|word| word.contains("::"))
        .filter_map(|word| {
            let segments: Vec<&str> = word.split("::").filter(|s| !s.is_empty()).collect();
            (segments.len() >= 2).then(|| (segments.join("::"), word.starts_with("::")))
        })
        .collect()
}

impl<'ast> Visit<'ast> for ForeignPaths<'_> {
    fn visit_item_use(&mut self, item: &'ast ItemUse) {
        for line in list_use_lines(&item.tree) {
            self.record(&line, item.leading_colon.is_some());
        }
    }

    fn visit_path(&mut self, path: &'ast syn::Path) {
        let line = path
            .segments
            .iter()
            .map(|s| s.ident.to_string())
            .collect::<Vec<_>>()
            .join("::");
        self.record(&line, path.leading_colon.is_some());
        visit::visit_path(self, path);
    }

    fn visit_macro(&mut self, mac: &'ast Macro) {
        for (line, leading_colon) in list_macro_paths(&mac.tokens.to_string()) {
            self.record(&line, leading_colon);
        }
        visit::visit_macro(self, mac);
    }
}

pub(crate) fn list_foreign_lines(
    file: &syn::File,
    services: &BTreeSet<String>,
) -> BTreeSet<String> {
    let crates = Crates { services };
    let mut local = LocalNames {
        crates: &crates,
        names: BTreeSet::new(),
    };
    local.visit_file(file);
    let mut paths = ForeignPaths {
        crates: &crates,
        local: &local.names,
        found: BTreeSet::new(),
    };
    paths.visit_file(file);
    paths.found
}

pub(crate) fn list_foreign_paths(
    file: &syn::File,
    services: &BTreeSet<String>,
    allowed: &str,
) -> Vec<String> {
    list_foreign_lines(file, services)
        .into_iter()
        .filter(|line| is_past_module(line, allowed))
        .collect()
}

pub(crate) fn list_foreign_handles(
    file: &syn::File,
    services: &BTreeSet<String>,
    suffix: &str,
) -> Vec<String> {
    list_foreign_lines(file, services)
        .into_iter()
        .filter(|line| names_handle(line, suffix))
        .collect()
}

fn to_ident(name: &str) -> String {
    name.replace('-', "_")
}

fn find_foreign_lines(
    ws: &Workspace,
    pick: impl Fn(&syn::File, &BTreeSet<String>) -> Vec<String>,
) -> Result<Vec<Finding>, ArchError> {
    let all: BTreeSet<String> = ws.units(Role::Service).map(|u| to_ident(&u.name)).collect();
    let units = [Role::Service, Role::Core, Role::Fakes]
        .into_iter()
        .flat_map(|role| ws.units(role));
    let mut findings = Vec::new();
    for unit in units {
        let own = to_ident(&unit.name);
        let services: BTreeSet<String> = all.iter().filter(|s| **s != own).cloned().collect();
        let Some(src) = unit.root_file.parent() else {
            continue;
        };
        let mut files = list_rust_files(src)?;
        files.sort();
        for file in files {
            for line in pick(&parse(&file)?, &services) {
                findings.push(Finding::new(
                    format!("{}: {line}", unit.name),
                    ws.to_relative(&file),
                ));
            }
        }
    }
    Ok(findings)
}

pub fn find_foreign_paths(ws: &Workspace, allowed: &str) -> Result<Vec<Finding>, ArchError> {
    find_foreign_lines(ws, |file, services| {
        list_foreign_paths(file, services, allowed)
    })
}

pub fn find_foreign_handles(ws: &Workspace, suffix: &str) -> Result<Vec<Finding>, ArchError> {
    find_foreign_lines(ws, |file, services| {
        list_foreign_handles(file, services, suffix)
    })
}

#[cfg(test)]
#[path = "../../../tests/architecture/checks/foreign.rs"]
mod tests;
