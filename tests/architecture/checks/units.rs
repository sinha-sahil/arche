use std::path::PathBuf;

use super::{list_extra_modules, list_extra_units};
use crate::architecture::{Role, Unit};

const APP_MODULES: &[&str] = &["mod generated", "mod helper", "mod types"];

fn unit(name: &str) -> Unit {
    Unit {
        name: name.to_string(),
        role: Role::Core,
        manifest: PathBuf::from(format!("crates/{name}/Cargo.toml")),
        root_file: PathBuf::from(format!("crates/{name}/src/lib.rs")),
    }
}

fn root(source: &str) -> syn::File {
    syn::parse_str(source).expect("fixture parses")
}

#[test]
fn should_pass_when_only_the_allowed_crate_has_the_role() {
    let units = [unit("leo-core")];
    assert!(list_extra_units(units.iter(), &["leo-core"]).is_empty());
}

#[test]
fn should_flag_a_crate_when_it_takes_a_role_reserved_for_another() {
    let units = [unit("leo-core"), unit("billing")];
    let extra: Vec<&str> = list_extra_units(units.iter(), &["leo-core"])
        .into_iter()
        .map(|unit| unit.name.as_str())
        .collect();
    assert_eq!(extra, ["billing"]);
}

#[test]
fn should_flag_every_crate_when_the_role_allows_none() {
    let units = [unit("fakes")];
    assert_eq!(list_extra_units(units.iter(), &[]).len(), 1);
}

#[test]
fn should_pass_when_the_root_declares_only_the_allowed_modules() {
    assert!(
        list_extra_modules(
            &root("mod generated; pub mod helper; mod types; use std::sync::Arc; fn main() {}"),
            APP_MODULES
        )
        .is_empty()
    );
}

#[test]
fn should_flag_a_module_when_the_root_declares_one_more() {
    assert_eq!(
        list_extra_modules(&root("mod helper; mod services;"), APP_MODULES),
        ["mod services"]
    );
}

#[test]
fn should_flag_an_inline_module_when_an_allowed_name_has_a_body() {
    assert_eq!(
        list_extra_modules(&root("mod helper { fn x() {} }"), APP_MODULES),
        ["mod helper (inline)"]
    );
}

#[test]
fn should_flag_a_path_module_when_an_allowed_name_points_elsewhere() {
    assert_eq!(
        list_extra_modules(
            &root("#[path = \"services/mod.rs\"] mod helper;"),
            APP_MODULES
        ),
        ["mod helper (path)"]
    );
}
