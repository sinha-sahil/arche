use super::list_api_extras;

const SOURCES: &[&str] = &["types", "hooks", "service"];

fn extras(crate_name: &str, source: &str) -> Vec<String> {
    let file = syn::parse_str(source).expect("fixture parses");
    list_api_extras(&file, crate_name, "Api", SOURCES)
}

#[test]
fn should_pass_when_api_holds_the_trait_build_and_reexports() {
    assert!(
        extras(
            "well_known",
            "pub use crate::service::WellKnownService; pub use crate::types::{A, B}; \
             pub use crate::hooks::X; pub trait WellKnownApi {} pub fn build() {} fn private() {}"
        )
        .is_empty()
    );
}

#[test]
fn should_pass_when_a_service_nobody_calls_has_no_trait() {
    assert!(
        extras(
            "cart",
            "pub use crate::service::CartService; pub fn build() {}"
        )
        .is_empty()
    );
}

#[test]
fn should_flag_a_helper_when_api_re_exports_it() {
    assert_eq!(
        extras(
            "shop",
            "pub use crate::helpers::{get_shop_config_id, SALT};"
        ),
        [
            "pub use crate::helpers::get_shop_config_id",
            "pub use crate::helpers::SALT"
        ]
    );
}

#[test]
fn should_flag_a_free_function_and_a_type_when_api_defines_them() {
    assert_eq!(
        extras(
            "shop",
            "pub fn shop_config_id() {} pub struct Extra; pub const X: u8 = 1;"
        ),
        ["pub fn shop_config_id", "pub struct Extra", "pub const X"]
    );
}

#[test]
fn should_flag_a_trait_when_it_is_misnamed_or_second() {
    assert_eq!(
        extras(
            "shop",
            "pub trait ShopApi {} pub trait ShopApi2 {} pub trait OtherApi {}"
        ),
        ["pub trait ShopApi2", "pub trait OtherApi"]
    );
}

#[test]
fn should_flag_a_reexport_when_it_comes_from_another_crate() {
    assert_eq!(
        extras("shop", "pub use serde_json::Value;"),
        ["pub use serde_json::Value"]
    );
}
