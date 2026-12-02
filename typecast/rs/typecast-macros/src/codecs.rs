use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{Ident, Token, bracketed};

const BINARY: &str = "binary";
const JSON: &str = "json";
const TERMBASE: &str = "termbase";

#[derive(Debug, Default, PartialEq, Eq)]
pub struct CodecSet {
    pub binary: bool,
    pub json: bool,
    pub termbase: bool,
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
                TERMBASE => &mut codecs.termbase,
                _ => {
                    return Err(syn::Error::new(
                        name.span(),
                        format!("expected `{BINARY}`, `{JSON}` or `{TERMBASE}`"),
                    ));
                }
            };

            if *codec {
                return Err(syn::Error::new(
                    name.span(),
                    format!("duplicate codec `{name}`"),
                ));
            }

            *codec = true;
        }

        if codecs == Self::default() {
            return Err(syn::Error::new(
                input.span(),
                format!(
                    "expected at least one codec, such as `[{JSON}]`; typedef-macros declares types without codecs"
                ),
            ));
        }

        Ok(codecs)
    }
}
