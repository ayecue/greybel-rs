use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{Ident, Token, bracketed};

const BINARY: &str = "binary";
const JSON: &str = "json";

/// The codecs `codecs = [binary, json]` names.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct CodecSet {
    pub binary: bool,
    pub json: bool,
}

impl Parse for CodecSet {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let content;
        let mut codecs = Self::default();

        bracketed!(content in input);

        for name in Punctuated::<Ident, Token![,]>::parse_terminated(&content)? {
            let codec = match name.to_string().as_str() {
                BINARY => &mut codecs.binary,
                JSON => &mut codecs.json,
                _ => {
                    return Err(syn::Error::new(
                        name.span(),
                        format!("expected `{BINARY}` or `{JSON}`"),
                    ));
                }
            };

            if *codec {
                return Err(syn::Error::new(
                    name.span(),
                    format!("`{name}` is named twice"),
                ));
            }

            *codec = true;
        }

        if codecs == Self::default() {
            return Err(syn::Error::new(
                input.span(),
                format!(
                    "name a codec, as `[{JSON}]`; typedef-macros declares the types without one"
                ),
            ));
        }

        Ok(codecs)
    }
}
