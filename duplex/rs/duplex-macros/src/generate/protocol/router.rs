use duplex_protocol::{MessagePlan, Role, Symbol};
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use typedef_rs::{RustDocumentation, RustIdent};

use super::ProtocolBuilder;
use crate::generate::names::SymbolIdent;

impl<'a> ProtocolBuilder<'a> {
    pub(super) fn generate_router(&self) -> TokenStream2 {
        let core = self.core;
        let local_peer = self.plan.local_peer();
        let peer = local_peer.name.to_pascal_ident();
        let router = Symbol::Router(local_peer).to_pascal_ident();
        let inbound_messages: Vec<&MessagePlan<'_>> =
            self.plan.collect_inbound_messages().collect();
        let methods = inbound_messages.iter().map(|message| {
            let method = Symbol::Handler(message.message).to_snake_ident();
            let body = Self::generate_body(message, &quote!('static));

            if message.has_response() {
                let (_, responder) = self.generate_exchange(message);

                quote! {
                    fn #method(
                        &self,
                        message: #body,
                        responder: #responder,
                        next: #core::NextMessage<#body>,
                    ) {
                        next.call(message, responder);
                    }
                }
            } else {
                let reference = self.generate_notification_ref(message, &quote!('_));

                quote! {
                    fn #method(&self, message: #reference, next: #core::NextNotification<#body>) {
                        next.call(message);
                    }
                }
            }
        });
        let routes = inbound_messages.iter().map(|message| {
            let method = Symbol::Handler(message.message).to_snake_ident();
            let body = Self::generate_body(message, &quote!('static));

            if message.has_response() {
                quote! {
                    {
                        let router = ::std::rc::Rc::clone(&router);
                        channel.handle(move |message: #body, responder, next| {
                            router.#method(message, responder, next);
                        });
                    }
                }
            } else {
                quote! {
                    {
                        let router = ::std::rc::Rc::clone(&router);
                        channel.subscribe::<#body>(move |message, next| router.#method(message, next));
                    }
                }
            }
        });
        let dispatch_routes = inbound_messages.iter().map(|message| {
            let body = Self::generate_body(message, &quote!('static));

            if message.has_response() {
                quote! {
                    {
                        let dispatch = ::std::rc::Rc::clone(&dispatch);
                        channel.handle(move |message: #body, responder, next| {
                            ::std::rc::Rc::clone(&dispatch).dispatch_message(message, responder, next);
                        });
                    }
                }
            } else {
                quote! {
                    {
                        let dispatch = ::std::rc::Rc::clone(&dispatch);
                        channel.subscribe::<#body>(move |message, next| {
                            ::std::rc::Rc::clone(&dispatch).dispatch_notification::<#body>(message, next);
                        });
                    }
                }
            }
        });
        let protocol = self.plan.protocol().name.to_pascal_ident();
        let bounds: Vec<TokenStream2> = inbound_messages
            .iter()
            .map(|message| {
                let body = Self::generate_body(message, &quote!('static));
                let sender = message.sender.name.to_pascal_ident();
                let (exchange, _) = self.generate_exchange(message);

                if message.has_response() {
                    quote! {
                        #body: #core::Message<Sender = #sender, Exchange = #exchange>
                            + #core::InboundMessage<C>,
                    }
                } else {
                    quote! {
                        #body: #core::Message<Sender = #sender, Exchange = #exchange>
                            + #core::InboundNotification<C>,
                    }
                }
            })
            .collect();
        let has_connect_handler =
            self.plan.role == Role::Provider && self.plan.protocol().handshake.is_declared();
        let (open_method, open_route) = if has_connect_handler {
            (
                Some(quote! {
                    fn handle_connect(
                        &self,
                        open_payload: <#protocol as #core::Protocol>::Open,
                        connection: #core::PendingConnection<#protocol>,
                    );
                }),
                Some(quote! {
                    {
                        let router = ::std::rc::Rc::clone(&router);
                        channel.handle_connect(move |open_payload, connection| router.handle_connect(open_payload, connection));
                    }
                }),
            )
        } else {
            (None, None)
        };
        let is_unused = inbound_messages.is_empty() && !has_connect_handler;
        let channel = if is_unused {
            quote!(_channel)
        } else {
            quote!(channel)
        };
        let router_binding = if is_unused {
            quote!(_router)
        } else {
            quote!(router)
        };
        let (dispatch_channel, dispatch_binding) = if is_unused {
            (quote!(_channel), quote!(_dispatch))
        } else {
            (quote!(channel), quote!(dispatch))
        };

        quote! {
            pub trait #router: 'static {
                #open_method
                #(#methods)*

                fn attach<D: #core::Driver, C: ::typecast_core::Codec>(
                    self,
                    #channel: &#core::Channel<#peer, D, C>,
                )
                where
                    Self: Sized,
                        #(#bounds)*
                {
                    let #router_binding = ::std::rc::Rc::new(self);
                    #open_route
                    #(#routes)*
                }
            }

            pub fn attach_dispatch<D: #core::Driver, T: #core::Dispatch, C: ::typecast_core::Codec>(
                #dispatch_channel: &#core::Channel<#peer, D, C>,
                #dispatch_binding: ::std::rc::Rc<T>,
            )
            where
                #(#bounds)*
            {
                #(#dispatch_routes)*
            }
        }
    }

    pub(super) fn generate_notifications(&self) -> Option<TokenStream2> {
        let core = self.core;
        let local_peer = self.plan.local_peer();
        let notifications: Vec<&MessagePlan<'_>> = self
            .plan
            .collect_inbound_messages()
            .filter(|message| Self::is_notification(message))
            .collect();

        if notifications.is_empty() {
            return None;
        }

        let peer = local_peer.name.to_pascal_ident();
        let ident = Symbol::Notification(local_peer).to_pascal_ident();
        let variants: Vec<_> = notifications
            .iter()
            .map(|message| message.message.name.to_pascal_ident())
            .collect();
        let bodies: Vec<_> = notifications
            .iter()
            .map(|message| Self::generate_body(message, &quote!('static)))
            .collect();
        let names = notifications.iter().map(|message| &message.message.name);
        let members =
            notifications
                .iter()
                .zip(&variants)
                .zip(&bodies)
                .map(|((message, variant), body)| {
                    let docs = message.message.docs.to_doc_attributes();

                    quote! { #docs #variant(#body) }
                });
        let attachments =
            notifications
                .iter()
                .zip(&variants)
                .zip(&bodies)
                .map(|((message, variant), body)| {

                    let message_value = if self.has_reference(message) {
                        quote!(message.into_owned())
                    } else {
                        quote!(message)
                    };

                    quote! {
                        {
                            let deliver = ::std::clone::Clone::clone(&deliver);
                            channel.subscribe::<#body>(move |message, _| deliver(Self::#variant(#message_value)));
                        }
                    }
                });

        Some(quote! {
            #[derive(::std::fmt::Debug, ::std::clone::Clone, ::std::cmp::PartialEq)]
            pub enum #ident {
                #(#members,)*
            }

            impl #ident {
                pub fn attach<D: #core::Driver, C: ::typecast_core::Codec>(
                    channel: &#core::Channel<#peer, D, C>,
                    deliver: impl ::std::ops::Fn(Self) + ::std::clone::Clone + 'static,
                )
                where
                        #(#bodies: #core::InboundNotification<C>,)*
                {
                    #(#attachments)*
                }

                #[must_use]
                pub fn name(&self) -> &'static str {
                    match self {
                        #(Self::#variants(_) => #names,)*
                    }
                }

                #[must_use]
                pub fn tags(&self) -> &'static [::typedef_core::Tag] {
                    match self {
                        #(Self::#variants(_) => <#bodies as ::typedef_core::Metadata>::TAGS,)*
                    }
                }
            }

            impl ::typedef_core::FieldAccess for #ident {
                fn fields(&self) -> &'static [::typedef_core::FieldMetadata] {
                    match self {
                        #(Self::#variants(message) => ::typedef_core::FieldAccess::fields(message),)*
                    }
                }

                fn find_field(&self, name: &str) -> ::std::option::Option<::typedef_core::ValueRef<'_>> {
                    match self {
                        #(Self::#variants(message) => ::typedef_core::FieldAccess::find_field(message, name),)*
                    }
                }
            }
        })
    }
}
