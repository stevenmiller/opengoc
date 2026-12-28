// SPDX-License-Identifier: GPL-3.0-or-later
//! Feed fields in declaration order. Adding a field automatically includes it or fails to build.
//!
//! The same derive writes the matching `Decode` (the lossless multiplayer checkpoint reader): a `skip` field comes
//! back as its `Default`, a `Data` field from the reader's local supply. On the type, `#[canonical(no_decode)]`
//! leaves `Decode` to a hand-written impl and `#[canonical(finish = path)]` calls `path(&mut value)` after reading
//! (to rebuild a skipped cache). Types with lifetimes get no `Decode`.
use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::{parse_macro_input, Data, DeriveInput, Fields, Index};

enum Field {
    Plain,
    Skip,
    Data,
}

fn field_kind(attrs: &[syn::Attribute]) -> (Field, Option<syn::Ident>) {
    match attrs.iter().find(|a| a.path().is_ident("canonical")) {
        None => (Field::Plain, None),
        Some(a) => {
            let section: syn::Ident = a.parse_args().expect("section or skip");
            if section == "skip" {
                (Field::Skip, None)
            } else if section == "Data" {
                (Field::Data, Some(section))
            } else {
                (Field::Plain, Some(section))
            }
        }
    }
}

#[proc_macro_derive(Encode, attributes(canonical))]
pub fn encode(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let mut no_decode = input.generics.lifetimes().next().is_some();
    let mut finish: Option<syn::Path> = None;
    for a in input.attrs.iter().filter(|a| a.path().is_ident("canonical")) {
        a.parse_nested_meta(|m| {
            if m.path.is_ident("no_decode") {
                no_decode = true;
                Ok(())
            } else if m.path.is_ident("finish") {
                finish = Some(m.value()?.parse()?);
                Ok(())
            } else {
                Err(m.error("expected no_decode or finish = path"))
            }
        })
        .expect("canonical type attribute");
    }
    let name = input.ident.clone();
    let mut enc_generics = input.generics.clone();
    for p in enc_generics.type_params_mut() {
        p.bounds.push(syn::parse_quote!(canonical::Encode));
    }
    let (generics, args, clause) = enc_generics.split_for_impl();
    let body = match &input.data {
        Data::Struct(s) => {
            let fields = s.fields.iter().enumerate().map(|(i, f)| {
                let member = f
                    .ident
                    .clone()
                    .map(syn::Member::Named)
                    .unwrap_or_else(|| syn::Member::Unnamed(Index::from(i)));
                let feed = quote! { canonical::Encode::encode(&self.#member, out); };
                match field_kind(&f.attrs) {
                    (Field::Skip, _) => quote! {},
                    (_, Some(section)) => quote! { out.section(canonical::Section::#section, |out| { #feed }); },
                    _ => feed,
                }
            });
            quote! { #(#fields)* }
        }
        Data::Enum(e) => {
            let arms = e.variants.iter().enumerate().map(|(i, v)| {
                let tag = i as u32;
                let variant = &v.ident;
                let bindings: Vec<_> = v
                    .fields
                    .iter()
                    .enumerate()
                    .map(|(n, _)| format_ident!("field_{n}"))
                    .collect();
                let pattern = match &v.fields {
                    Fields::Named(f) => {
                        let keys = f.named.iter().map(|f| &f.ident);
                        quote! { { #(#keys: #bindings),* } }
                    }
                    Fields::Unnamed(_) => quote! { ( #(#bindings),* ) },
                    Fields::Unit => quote! {},
                };
                quote! { Self::#variant #pattern => {
                    canonical::Encode::encode(&#tag, out);
                    #(canonical::Encode::encode(#bindings, out);)*
                }}
            });
            quote! { match self { #(#arms),* } }
        }
        Data::Union(_) => panic!("no union encoding"),
    };
    let mut out = quote! {
        impl #generics canonical::Encode for #name #args #clause {
            fn encode(&self, out: &mut canonical::Encoder) { #body }
        }
    };
    if !no_decode {
        out.extend(decode(&input, finish));
    }
    out.into()
}

/// Reads the fields of one struct or variant in declaration order.
fn read(fields: &Fields) -> (Vec<proc_macro2::TokenStream>, proc_macro2::TokenStream) {
    let names: Vec<_> = (0..fields.len()).map(|n| format_ident!("field_{n}")).collect();
    let lets = fields
        .iter()
        .zip(&names)
        .map(|(f, n)| {
            let value = match field_kind(&f.attrs).0 {
                Field::Skip => quote! { ::core::default::Default::default() },
                Field::Data => quote! { r.data()? },
                Field::Plain => quote! { canonical::Decode::decode(r)? },
            };
            quote! { let #n = #value; }
        })
        .collect();
    let build = match fields {
        Fields::Named(f) => {
            let keys = f.named.iter().map(|f| &f.ident);
            quote! { { #(#keys: #names),* } }
        }
        Fields::Unnamed(_) => quote! { ( #(#names),* ) },
        Fields::Unit => quote! {},
    };
    (lets, build)
}

fn decode(input: &DeriveInput, finish: Option<syn::Path>) -> proc_macro2::TokenStream {
    let name = &input.ident;
    let mut generics = input.generics.clone();
    for p in generics.type_params_mut() {
        p.bounds.push(syn::parse_quote!(canonical::Decode));
        p.bounds.push(syn::parse_quote!('static));
    }
    let (generics, args, clause) = generics.split_for_impl();
    let body = match &input.data {
        Data::Struct(s) => {
            let (lets, build) = read(&s.fields);
            quote! { #(#lets)* Self #build }
        }
        Data::Enum(e) => {
            let arms = e.variants.iter().enumerate().map(|(i, v)| {
                let tag = i as u32;
                let variant = &v.ident;
                let (lets, build) = read(&v.fields);
                quote! { #tag => { #(#lets)* Self::#variant #build } }
            });
            quote! {
                match <u32 as canonical::Decode>::decode(r)? {
                    #(#arms,)*
                    _ => return ::core::result::Result::Err(canonical::Error("Unknown checkpoint variant")),
                }
            }
        }
        Data::Union(_) => unreachable!(),
    };
    let finish = finish.map(|f| quote! { #f(&mut value); });
    quote! {
        impl #generics canonical::Decode for #name #args #clause {
            #[allow(unused_mut, clippy::let_and_return)]
            fn decode(r: &mut canonical::Decoder<'_>) -> ::core::result::Result<Self, canonical::Error> {
                let mut value = { #body };
                #finish
                ::core::result::Result::Ok(value)
            }
        }
    }
}
