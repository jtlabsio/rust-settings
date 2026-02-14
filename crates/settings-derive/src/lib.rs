use proc_macro::TokenStream;
use quote::quote;
use syn::{parse_macro_input, Data, DeriveInput, Field, Fields, LitStr, Type};

#[proc_macro_derive(SettingsSchema, attributes(settings))]
pub fn derive_settings_schema(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let struct_name = input.ident;

    let Data::Struct(data_struct) = input.data else {
        return syn::Error::new_spanned(struct_name, "SettingsSchema can only be derived on structs")
            .to_compile_error()
            .into();
    };

    let Fields::Named(fields) = data_struct.fields else {
        return syn::Error::new_spanned(struct_name, "SettingsSchema requires named fields")
            .to_compile_error()
            .into();
    };

    let mut field_tokens = Vec::new();
    for field in fields.named.iter() {
        match expand_field(field) {
            Ok(tokens) => field_tokens.push(tokens),
            Err(err) => return err.to_compile_error().into(),
        }
    }

    let expanded = quote! {
        impl ::settings::SettingsSchema for #struct_name {
            fn field_bindings() -> ::std::vec::Vec<::settings::FieldBinding> {
                let mut bindings = ::std::vec::Vec::new();
                #(#field_tokens)*
                bindings
            }
        }
    };

    expanded.into()
}

fn expand_field(field: &Field) -> syn::Result<proc_macro2::TokenStream> {
    let field_ident = field.ident.as_ref().expect("named field");
    let field_name = field_ident.to_string();
    let attrs = parse_settings_attr(field)?;
    let has_metadata = attrs.arg.is_some() || attrs.env.is_some() || attrs.path.is_some();
    let field_path = attrs.path.clone().unwrap_or(field_name);
    let arg_token = optional_string(&attrs.arg);
    let env_token = optional_string(&attrs.env);
    let kind_token = classify_kind(&field.ty);
    let maybe_nested = might_be_nested(&field.ty);
    let should_push_direct = has_metadata || !matches_kind_unsupported(&kind_token) || !maybe_nested;
    let ty = &field.ty;

    let push_direct = if should_push_direct {
        quote! {
            bindings.push(::settings::FieldBinding {
                path: #field_path.to_string(),
                arg: #arg_token,
                env: #env_token,
                kind: #kind_token,
            });
        }
    } else {
        quote! {}
    };

    let recurse_nested = if maybe_nested {
        quote! {
            for mut nested in <#ty as ::settings::SettingsSchema>::field_bindings() {
                nested.path = format!("{}.{}", #field_path, nested.path);
                bindings.push(nested);
            }
        }
    } else {
        quote! {}
    };

    Ok(quote! {
        #push_direct
        #recurse_nested
    })
}

#[derive(Default)]
struct SettingsAttr {
    arg: Option<String>,
    env: Option<String>,
    path: Option<String>,
}

fn parse_settings_attr(field: &Field) -> syn::Result<SettingsAttr> {
    let mut out = SettingsAttr::default();
    for attr in &field.attrs {
        if !attr.path().is_ident("settings") {
            continue;
        }

        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("arg") {
                let v: LitStr = meta.value()?.parse()?;
                out.arg = Some(v.value());
                return Ok(());
            }
            if meta.path.is_ident("env") {
                let v: LitStr = meta.value()?.parse()?;
                out.env = Some(v.value());
                return Ok(());
            }
            if meta.path.is_ident("path") {
                let v: LitStr = meta.value()?.parse()?;
                out.path = Some(v.value());
                return Ok(());
            }
            Err(meta.error("unsupported #[settings(...)] key; expected arg, env, or path"))
        })?;
    }
    Ok(out)
}

fn optional_string(value: &Option<String>) -> proc_macro2::TokenStream {
    match value {
        Some(v) => quote! { Some(#v.to_string()) },
        None => quote! { None },
    }
}

fn classify_kind(ty: &Type) -> proc_macro2::TokenStream {
    let kind = classify_kind_name(ty);
    quote! { ::settings::FieldKind::#kind }
}

fn matches_kind_unsupported(kind_token: &proc_macro2::TokenStream) -> bool {
    kind_token.to_string().contains("Unsupported")
}

fn classify_kind_name(ty: &Type) -> proc_macro2::Ident {
    let ident = type_ident(ty).unwrap_or_default();
    let ident_str = ident.as_str();

    let kind = match ident_str {
        "bool" => "Bool",
        "i8" => "I8",
        "i16" => "I16",
        "i32" => "I32",
        "i64" => "I64",
        "isize" => "Isize",
        "u8" => "U8",
        "u16" => "U16",
        "u32" => "U32",
        "u64" => "U64",
        "usize" => "Usize",
        "f32" => "F32",
        "f64" => "F64",
        "String" => "String",
        "DateTime" => "DateTimeRfc3339",
        "Vec" => classify_vec_kind(ty).unwrap_or("Unsupported"),
        _ => "Unsupported",
    };

    proc_macro2::Ident::new(kind, proc_macro2::Span::call_site())
}

fn classify_vec_kind(ty: &Type) -> Option<&'static str> {
    let Type::Path(type_path) = ty else {
        return None;
    };
    let segment = type_path.path.segments.last()?;
    let syn::PathArguments::AngleBracketed(args) = &segment.arguments else {
        return None;
    };
    let syn::GenericArgument::Type(inner_ty) = args.args.first()? else {
        return None;
    };
    let inner = type_ident(inner_ty)?;

    let out = match inner.as_str() {
        "bool" => "VecBool",
        "i8" => "VecI8",
        "i16" => "VecI16",
        "i32" => "VecI32",
        "i64" => "VecI64",
        "isize" => "VecIsize",
        "u8" => "VecU8",
        "u16" => "VecU16",
        "u32" => "VecU32",
        "u64" => "VecU64",
        "usize" => "VecUsize",
        "f32" => "VecF32",
        "f64" => "VecF64",
        "String" => "VecString",
        _ => return None,
    };

    Some(out)
}

fn might_be_nested(ty: &Type) -> bool {
    let Some(id) = type_ident(ty) else {
        return false;
    };
    !matches!(
        id.as_str(),
        "bool"
            | "i8"
            | "i16"
            | "i32"
            | "i64"
            | "isize"
            | "u8"
            | "u16"
            | "u32"
            | "u64"
            | "usize"
            | "f32"
            | "f64"
            | "String"
            | "DateTime"
            | "Vec"
            | "Option"
            | "HashMap"
            | "BTreeMap"
    )
}

fn type_ident(ty: &Type) -> Option<String> {
    let Type::Path(type_path) = ty else {
        return None;
    };
    type_path.path.segments.last().map(|s| s.ident.to_string())
}
