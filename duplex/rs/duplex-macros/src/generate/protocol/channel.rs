use duplex_protocol::{Role, Symbol};
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use typedef_rs::RustIdent;

use super::ProtocolBuilder;
use crate::generate::names::SymbolIdent;

impl<'a> ProtocolBuilder<'a> {
    pub(super) fn generate_channel(&self, role: Role) -> TokenStream2 {
        let core = self.core;
        let local_peer = self.plan.protocol().find_peer(role);
        let peer = local_peer.name.to_pascal_ident();
        let channel = Symbol::Channel(local_peer).to_pascal_ident();
        let messages: Vec<_> = self
            .plan
            .plan
            .collect_inbound_messages(role.remote_role())
            .map(|message| {
                let method = Symbol::SendMethod(message.message).to_snake_ident();
                let body = Self::generate_body(message, &quote!('_));
                let static_body = Self::generate_body(message, &quote!('static));
                let handle = quote! {
                    ::std::result::Result<
                        <<#static_body as #core::Message>::Exchange as #core::Exchange>::Handle,
                        #core::Error,
                    >
                };

                (method, body, handle)
            })
            .collect();
        let bounds = self
            .plan
            .plan
            .collect_inbound_messages(role.remote_role())
            .map(|message| {
                let body = Self::generate_body(message, &quote!('a));
                let sender = message.sender.name.to_pascal_ident();
                let (exchange, _) = self.generate_exchange(message);

                quote! {
                    for<'a> #body: #core::Message<Sender = #sender, Exchange = #exchange>
                        + #core::OutboundMessage<C>,
                }
            });
        let declarations = messages.iter().map(|(method, body, handle)| {
            quote! {
                fn #method(&self, message: &#body) -> #handle;
            }
        });
        let implementations = messages.iter().map(|(method, body, handle)| {
            quote! {
                fn #method(&self, message: &#body) -> #handle {
                    self.send(message)
                }
            }
        });

        quote! {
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
