use duplex_protocol::{MessagePlan, Protocol, ResponseBodyPlan, StreamPlan};
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use typecast_binary_layout_rs::{BinaryCodec, BinaryTypeMapper, Form, RefIdent};
use typedef_rs::{RustDeclarationBuilder, RustIdent, RustValidation, StructItem};
use typedef_schema::TypeShape;

use super::ProtocolBuilder;
use super::message_field_type_mapper::MessageFieldTypeMapper;

impl<'a> ProtocolBuilder<'a> {
    pub(super) fn generate_exchange(&self, plan: &MessagePlan<'_>) -> (TokenStream2, TokenStream2) {
        let core = self.core;
        let map_value_type = |shape: Option<&TypeShape<'_>>| {
            shape.map_or_else(
                || quote!(()),
                |shape| self.type_mapper.rust().map_type(shape),
            )
        };
        let failure = plan.failure().map_or_else(
            || quote!(::std::convert::Infallible),
            |failure| self.type_mapper.rust().map_type(failure),
        );
        let (exchange, responder) = match &plan.response {
            None => (quote!(#core::NoResponse), quote!(())),
            Some(response) => match &response.body {
                ResponseBodyPlan::Value(response) => {
                    let response = self.type_mapper.rust().map_type(response);

                    (
                        quote!(#core::ValueResponse<#response, #failure>),
                        quote!(#core::Responder<#response, #failure>),
                    )
                }
                ResponseBodyPlan::Stream(StreamPlan {
                    start, end, item, ..
                }) => {
                    let (start, end, item) = (
                        map_value_type(start.as_ref()),
                        map_value_type(end.as_ref()),
                        self.type_mapper.rust().map_type(item),
                    );

                    (
                        quote!(#core::StreamResponse<#start, #end, #item, #failure>),
                        quote!(#core::StreamResponder<#start, #end, #item, #failure>),
                    )
                }
            },
        };
        let Some(StreamPlan { end, item, .. }) = &plan.stream else {
            return (exchange, responder);
        };
        let (end, item) = (
            map_value_type(end.as_ref()),
            self.type_mapper.rust().map_type(item),
        );

        (
            quote!(#core::StreamExchange<#end, #item, #exchange>),
            quote!((#core::IncomingStream<#end, #item>, #responder)),
        )
    }

    pub(super) fn generate_message(&self, plan: &'a MessagePlan<'a>) -> TokenStream2 {
        let core = self.core;
        let message = plan.message;
        let field_types = MessageFieldTypeMapper::new(self.type_mapper, &plan.body);
        let body =
            RustDeclarationBuilder::new(self.type_mapper.rust(), self.type_mapper.validation())
                .generate_structure(
                    &StructItem {
                        docs: &message.docs,
                        tags: &message.tags,
                        name: &message.name,
                        fields: message.fields.iter().collect(),
                    },
                    &field_types,
                );
        let body_codec = BinaryCodec::new(self.type_mapper).generate_structure(
            &Self::generate_body(plan, &quote!('a)),
            field_types.lifetime.as_ref(),
            &plan.body,
            field_types.form(),
        );
        let ty = Self::generate_body(plan, &quote!('_));
        let id = plan.id;
        let added_minor = plan.added_minor;
        let sender = plan.sender.name.to_pascal_ident();
        let (exchange, _) = self.generate_exchange(plan);
        let timeout = message.timeout.map(|timeout| {
            let timeout = u64::from(timeout);

            quote! {
                const TIMEOUT: ::std::option::Option<::std::time::Duration> =
                    ::std::option::Option::Some(::std::time::Duration::from_millis(#timeout));
            }
        });
        let requirements = self.generate_requirements(plan);
        let notification = self.generate_notification(plan);

        quote! {
            #body

            #body_codec

            #notification

            impl #core::Message for #ty {
                const ID: u32 = #id;
                const SINCE: u16 = #added_minor;
                #timeout
                #requirements
                type Sender = #sender;
                type Exchange = #exchange;
            }
        }
    }

    pub(super) fn is_notification(plan: &MessagePlan<'_>) -> bool {
        plan.response.is_none() && plan.stream.is_none()
    }

    pub(super) fn has_reference(&self, plan: &MessagePlan<'_>) -> bool {
        !self.type_mapper.is_plain_body(&plan.body)
    }

    pub(super) fn generate_notification_ref(
        &self,
        plan: &MessagePlan<'_>,
        lifetime: &TokenStream2,
    ) -> TokenStream2 {
        if self.has_reference(plan) {
            let ident = plan.message.name.to_ref_ident();

            quote!(#ident<#lifetime>)
        } else {
            Self::generate_body(plan, &quote!('static))
        }
    }

    fn generate_notification(&self, plan: &'a MessagePlan<'a>) -> Option<TokenStream2> {
        if !Self::is_notification(plan) {
            return None;
        }

        let core = self.core;
        let owned_ty = Self::generate_body(plan, &quote!('static));
        let builder = BinaryCodec::new(self.type_mapper);
        let reference = if self.has_reference(plan) {
            let form = if BinaryTypeMapper::has_borrowed_fields(&plan.body) {
                Form::Reference
            } else {
                Form::Value
            };

            builder.generate_reference(&plan.message.name, &plan.body, &owned_ty, form)
        } else {
            builder.generate_borrow_decode(&owned_ty)
        };
        let ty = Self::generate_body(plan, &quote!('_));
        let notification = self.generate_notification_ref(plan, &quote!('a));

        Some(quote! {
            #reference

            impl #core::NotificationMessage for #ty {
                type Ref<'a> = #notification;
            }
        })
    }

    fn generate_requirements(&self, plan: &MessagePlan<'_>) -> Option<TokenStream2> {
        let core = self.core;
        let any = quote!(::typedef_core::Validation::Any);
        let generate_validation = |shape: Option<&TypeShape<'_>>| {
            shape
                .filter(|shape| self.type_mapper.validation().requires(shape))
                .map(|shape| self.type_mapper.validation().generate_validation(shape))
        };
        let generate_items_validation = |stream: Option<&StreamPlan<'_>>| {
            stream
                .filter(|stream| !stream.items.is_any())
                .map(|stream| RustValidation::generate_items_validation(stream.items, &any))
        };
        let response = plan.response.as_ref();
        let response_stream = response.and_then(|response| match &response.body {
            ResponseBodyPlan::Stream(stream) => Some(stream),
            ResponseBodyPlan::Value(_) => None,
        });
        let response_end = response.and_then(|response| match &response.body {
            ResponseBodyPlan::Stream(stream) => stream.end.as_ref(),
            ResponseBodyPlan::Value(value) => Some(value),
        });
        let validations = [
            (
                "message_items",
                generate_items_validation(plan.stream.as_ref()),
            ),
            ("response_items", generate_items_validation(response_stream)),
            (
                "message_item",
                generate_validation(plan.stream.as_ref().map(|stream| &stream.item)),
            ),
            (
                "message_end",
                generate_validation(plan.stream.as_ref().and_then(|stream| stream.end.as_ref())),
            ),
            (
                "response_start",
                generate_validation(response_stream.and_then(|stream| stream.start.as_ref())),
            ),
            (
                "response_item",
                generate_validation(response_stream.map(|stream| &stream.item)),
            ),
            ("response_end", generate_validation(response_end)),
            ("failure", generate_validation(plan.failure())),
        ];
        let limit = plan.limit;
        let read_item_size =
            |stream: Option<&StreamPlan<'_>>| stream.and_then(|stream| stream.item_size);
        let (message_item_size, response_item_size) = (
            read_item_size(plan.stream.as_ref()),
            read_item_size(response_stream),
        );

        if limit == Protocol::DEFAULT_LIMIT
            && message_item_size.is_none()
            && response_item_size.is_none()
            && validations
                .iter()
                .all(|(_, validation)| validation.is_none())
        {
            return None;
        }

        let map_size = |size: Option<u32>| match size {
            Some(size) => quote!(Some(#size)),
            None => quote!(None),
        };
        let (message_item_size, response_item_size) =
            (map_size(message_item_size), map_size(response_item_size));
        let validations = validations.into_iter().map(|(name, validation)| {
            let name = quote::format_ident!("{}", name);
            let validation = validation.unwrap_or_else(|| any.clone());

            quote!(#name: #validation)
        });

        Some(quote! {
            const REQUIREMENTS: &'static #core::MessageRequirementTable = &#core::MessageRequirementTable {
                limit: #limit,
                message_item_size: #message_item_size,
                response_item_size: #response_item_size,
                #(#validations,)*
            };
        })
    }

    pub(super) fn generate_body(plan: &MessagePlan<'_>, lifetime: &TokenStream2) -> TokenStream2 {
        let ident = plan.message.name.to_pascal_ident();

        if BinaryTypeMapper::has_borrowed_fields(&plan.body) {
            quote!(#ident<#lifetime>)
        } else {
            quote!(#ident)
        }
    }
}
