use std::collections::BTreeSet;

use super::list_foreign_paths;

fn services() -> BTreeSet<String> {
    ["shop", "orders"].into_iter().map(String::from).collect()
}

fn found(source: &str) -> Vec<String> {
    let file = syn::parse_str(source).expect("fixture parses");
    list_foreign_paths(&file, &services(), "api")
        .into_iter()
        .collect()
}

#[test]
fn should_pass_when_another_crate_is_reached_through_its_api() {
    assert!(
        found("use shop::api::{ShopApi, DBShop}; fn f(s: &dyn shop::api::ShopApi) {}").is_empty()
    );
}

#[test]
fn should_pass_when_the_api_module_is_renamed_or_the_crate_is_bound_with_self() {
    assert!(found("use shop::api as shop_api; use orders::{self, api::OrdersApi};").is_empty());
}

#[test]
fn should_flag_a_use_when_it_reaches_past_api() {
    assert_eq!(
        found("use shop::adapters::build_install_hook;"),
        ["shop::adapters::build_install_hook"]
    );
}

#[test]
fn should_flag_an_inline_path_when_it_reaches_past_api() {
    assert_eq!(found("fn f() { orders::build(); }"), ["orders::build"]);
}

#[test]
fn should_flag_a_glob_and_an_alias_when_they_hide_what_is_used() {
    assert_eq!(
        found("use shop::*; use orders as o;"),
        ["orders as o", "shop::*"]
    );
}

#[test]
fn should_skip_a_name_when_the_file_binds_it_locally() {
    assert!(found("use super::shop; fn f() { shop::load(); }").is_empty());
    assert!(found("mod shop; fn f() { shop::load(); }").is_empty());
}

#[test]
fn should_flag_a_leading_colon_path_when_a_local_name_shadows_the_crate() {
    assert_eq!(
        found("use super::shop; use ::shop::helpers::x;"),
        ["shop::helpers::x"]
    );
}

#[test]
fn should_skip_a_single_segment_when_it_is_a_variable() {
    assert!(found("fn f(shop: u8) { let _ = shop; }").is_empty());
}

#[test]
fn should_flag_a_path_when_it_sits_inside_a_macro() {
    assert_eq!(
        found("fn f() { assert!(shop::helpers::check()); }"),
        ["shop::helpers::check"]
    );
}

fn handles(source: &str) -> Vec<String> {
    let file = syn::parse_str(source).expect("fixture parses");
    super::list_foreign_handles(&file, &services(), "Service")
}

#[test]
fn should_pass_when_another_service_is_held_as_its_trait() {
    assert!(
        handles("use shop::api::ShopApi; struct S { shop: Arc<dyn shop::api::ShopApi> }")
            .is_empty()
    );
}

#[test]
fn should_flag_another_crate_s_handle_when_it_is_named_by_use_or_path() {
    assert_eq!(
        handles("use shop::api::ShopService; struct S { o: Arc<orders::api::OrdersService> }"),
        ["orders::api::OrdersService", "shop::api::ShopService"]
    );
}

#[test]
fn should_flag_a_renamed_handle_when_it_is_imported() {
    assert_eq!(
        handles("use shop::api::ShopService as Shop;"),
        ["shop::api::ShopService as Shop"]
    );
}
