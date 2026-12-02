mod channel;
mod declaration;
mod message;
mod message_field_type_mapper;
mod peer;
mod router;

use duplex_protocol::{Role, RolePlan};
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use typecast_binary_layout_rs::BinaryTypeMapper;

pub struct ProtocolBuilder<'a> {
    core: &'a TokenStream2,
    plan: RolePlan<'a, 'a>,
    type_mapper: &'a BinaryTypeMapper<'a>,
}

impl<'a> ProtocolBuilder<'a> {
    pub fn new(
        core: &'a TokenStream2,
        plan: RolePlan<'a, 'a>,
        type_mapper: &'a BinaryTypeMapper<'a>,
    ) -> Self {
        Self {
            core,
            plan,
            type_mapper,
        }
    }

    pub fn generate(&self) -> TokenStream2 {
        let protocol_tokens = self.generate_protocol();
        let peer_tokens = Role::ALL.map(|role| self.generate_peer(role));
        let message_tokens = self
            .plan
            .plan
            .messages
            .iter()
            .map(|message| self.generate_message(message));
        let router_tokens = self.generate_router();
        let channel_tokens = Role::ALL.map(|role| self.generate_channel(role));
        let notification_tokens = self.generate_notifications();

        quote! {
            #protocol_tokens
            #(#peer_tokens)*
            #(#message_tokens)*
            #router_tokens
            #(#channel_tokens)*
            #notification_tokens
        }
    }
}
