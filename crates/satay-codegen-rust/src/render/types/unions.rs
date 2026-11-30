use crate::model::{Union, UnionTagStyle, UnionVariant};
use crate::render::RuntimeCrate;

use super::super::{doc_attrs, ident, lit_str, rust_type_with};

pub(super) fn render_union(
    name: &str,
    description: Option<&str>,
    union: &Union,
    runtime: RuntimeCrate,
) -> syn::ItemEnum {
    let name = ident(name);
    let docs = doc_attrs(description);
    let serde_tag_attr: syn::Attribute = if let Some(tag) = &union.tag
        && tag.style == UnionTagStyle::InternallyTagged
    {
        let property_name = lit_str(&tag.property_name);
        syn::parse_quote!(#[cfg_attr(feature = "serde", serde(tag = #property_name))])
    } else {
        syn::parse_quote!(#[cfg_attr(feature = "serde", serde(untagged))])
    };
    let variants = union
        .variants
        .iter()
        .map(|variant| render_union_variant(variant, runtime))
        .collect::<Vec<_>>();

    syn::parse_quote!(
        #(#docs)*
        #[derive(Debug, Clone, PartialEq)]
        #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
        #serde_tag_attr
        pub enum #name {
            #(#variants),*
        }
    )
}

fn render_union_variant(variant: &UnionVariant, runtime: RuntimeCrate) -> syn::Variant {
    let name = ident(&variant.rust_name);
    let ty = rust_type_with(&variant.ty, runtime);

    if let Some(tag_value) = &variant.tag_value {
        let tag_value = lit_str(tag_value);
        syn::parse_quote!(#[cfg_attr(feature = "serde", serde(rename = #tag_value))] #name(#ty))
    } else {
        syn::parse_quote!(#name(#ty))
    }
}
