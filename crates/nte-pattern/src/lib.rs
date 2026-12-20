use proc_macro::TokenStream;
use quote::quote;
use syn::{LitStr, parse_macro_input};

// Expand Unicode classes and case folding once so regex-lite can match them at runtime.
#[proc_macro]
pub fn lazy_regex(input: TokenStream) -> TokenStream {
    let literal = parse_macro_input!(input as LitStr);
    let pattern = regex_syntax::parse(&literal.value())
        .expect("valid regex")
        .to_string();
    regex_lite::Regex::new(&pattern).expect("pattern supported by regex-lite");
    quote!(::std::sync::LazyLock::new(|| ::regex_lite::Regex::new(#pattern).unwrap())).into()
}
