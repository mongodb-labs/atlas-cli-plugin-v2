use std::collections::BTreeSet;

use darling::FromMeta;

// darling has no FromMeta impl for BTreeSet, so reuse the Vec<LitStr> impl and collect.
pub fn from_meta(meta: &syn::Meta) -> darling::Result<BTreeSet<String>> {
    <Vec<syn::LitStr> as FromMeta>::from_meta(meta)
        .map(|items| items.into_iter().map(|lit| lit.value()).collect())
}
