use duplex_protocol::{Role, Symbol};
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use typedef_rs::RustIdent;

use super::ProtocolBuilder;
use crate::generate::names::SymbolIdent;

impl<'a> ProtocolBuilder<'a> {
    /// Generates a driver-erased channel trait for messages sent by `role`, so callers can use `dyn {Peer}Channel`
    /// without naming the driver type.
    pub(super) fn generate_channel(&self, role: Role) -> TokenStream2 {
        let core = self.core;
        let local = self.plan.protocol().find_peer(role);
        let peer = local.name.to_pascal_ident();
        let channel = Symbol::Channel(local).to_pascal_ident();
        let messages: Vec<_> = self
            .plan
            .plan
            .collect_inbound_messages(role.remote())
            .map(|message| {
                let method = Symbol::Send(message.message).to_snake_ident();
                let body = Self::generate_body(message, &quote!('_));
                let static_body = Self::generate_body(message, &quote!('static));
                let docs = format!(" Sends `{}`.", message.message.name);
                let handle = quote! {
                    ::std::result::Result<
                        <<#static_body as #core::Message>::Exchange as #core::Exchange>::Handle,
                        #core::Error,
                    >
                };

                (method, body, handle, docs)
            })
            .collect();
        let bounds = self
            .plan
            .plan
            .collect_inbound_messages(role.remote())
            .map(|message| {
                let body = Self::generate_body(message, &quote!('a));
                let sender = message.sender.name.to_pascal_ident();
                let (exchange, _) = self.generate_exchange(message);

                quote! {
                    for<'a> #body: #core::Message<Sender = #sender, Exchange = #exchange>
                        + #core::OutboundMessage<C>,
                }
            });
        let declarations = messages.iter().map(|(method, body, handle, docs)| {
            quote! {
                #[doc = #docs]
                fn #method(&self, message: &#body) -> #handle;
            }
        });
        let implementations = messages.iter().map(|(method, body, handle, _)| {
            quote! {
                fn #method(&self, message: &#body) -> #handle {
                    self.send(message)
                }
            }
        });
        let docs = format!(
            " The messages the {} `{}` sends, over a channel of any driver.",
            role.keyword(),
            local.name
        );

        quote! {
            #[doc = #docs]
            pub trait #channel {
                #(#declarations)*
            }

            impl<D: #core::Driver, C: ::typecast_core::Codec> #channel for #core::Channel<#peer, D, C>
            where
                #(#bounds)*
            {
                #(#implementations)*
            }
        }
    }
}
