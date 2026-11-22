use duplex_protocol::{
    MessageMigration, MessagePlan, MessageSegment, MigrationPlan, Plan, ProtocolPlan, Role, Symbol,
};
use proc_macro2::TokenStream as TokenStream2;
use quote::{format_ident, quote};
use syn::Path;
use typecast_rs::BinaryTypeMapper;
use typedef_rs::{RustIdent, RustMigrationBuilder};
use typedef_schema::{Direction, Rewrite, TypeShape};

use super::names::SymbolIdent;

pub struct Side<'a> {
    protocol: &'a ProtocolPlan<'a>,
    path: &'a Path,
    types: BinaryTypeMapper<'a>,
}

impl<'a> Side<'a> {
    pub fn new(plan: &'a Plan<'a>, path: &'a Path) -> Option<Self> {
        Some(Self {
            protocol: plan.protocol.as_ref()?,
            path,
            types: BinaryTypeMapper::new(&plan.layout, Some(path)),
        })
    }

    fn generate_peer(&self, role: Role) -> TokenStream2 {
        let path = self.path;
        let peer = self
            .protocol
            .protocol
            .find_peer(role)
            .name
            .to_pascal_ident();

        quote!(#path::#peer)
    }
}

pub struct MigrationBuilder<'a> {
    core: &'a TokenStream2,
    plan: MigrationPlan<'a, 'a>,
    older: Side<'a>,
    newer: Side<'a>,
}

struct Rewritten<'p, 'd> {
    migration: &'p MessageMigration<'p, 'd>,
    segment: MessageSegment,
    direction: Direction,
    migrate: Option<Rewrite<&'p TypeShape<'d>>>,
}

impl<'a> MigrationBuilder<'a> {
    pub fn new(
        core: &'a TokenStream2,
        plan: MigrationPlan<'a, 'a>,
        older: Side<'a>,
        newer: Side<'a>,
    ) -> Self {
        Self {
            core,
            plan,
            older,
            newer,
        }
    }

    pub fn generate(&self) -> TokenStream2 {
        let core = self.core;
        let protocol = self.newer.protocol.protocol;
        let from = self.older.protocol.version.major;
        let name = Symbol::Migration(protocol, from).to_pascal();
        let trait_ident = name.to_ident();
        let migrate = format_ident!("{name}Rewrite");
        let conversions =
            RustMigrationBuilder::new(&self.plan.types, self.older.path, self.newer.path);
        let rewritten = self.rewritten();
        let methods: Vec<TokenStream2> = rewritten
            .iter()
            .map(|rewritten| self.generate_method(rewritten, &conversions))
            .collect();
        let type_methods = conversions.generate_methods(&self.plan.resolve_conversions());
        let migration_cases: Vec<TokenStream2> = rewritten
            .iter()
            .map(|rewritten| self.generate_rewrite_case(rewritten))
            .chain(self.passthrough())
            .collect();
        let codec_bounds: Vec<TokenStream2> = rewritten
            .iter()
            .map(|rewritten| {
                let (from_type, to_type) = self.generate_types(rewritten);

                quote! {
                    #from_type: ::typecast_core::Decode<C>,
                    #to_type: ::typecast_core::Encode<C>,
                }
            })
            .collect();
        let provider = |side: &Side<'_>| side.generate_peer(Role::Provider);
        let (older_provider, newer_provider) = (provider(&self.older), provider(&self.newer));
        let older_messages = self.plan.messages.iter().map(|migration| {
            let role = Self::generate_role(core, migration.older.message.receiver);
            let (older, newer) = (migration.older.id, migration.newer.id);

            quote! { (#role, #newer) => ::std::option::Option::Some(#older), }
        });
        let docs = format!(
            " Rewrites what clients of `{}` {from}.x send and are sent, up to {}.x.",
            protocol.name,
            from + 1
        );

        quote! {
            #[doc = #docs]
            pub trait #trait_ident: 'static {
                #(#methods)*

                #(#type_methods)*

                fn attach<D: #core::Driver, C: ::typecast_core::Codec>(
                    self,
                    channel: &#core::Channel<#newer_provider, D, C>,
                )
                where
                    Self: Sized,
                    #(#codec_bounds)*
                {
                    channel.migrate(#migrate(self));
                }
            }

            struct #migrate<M>(M);

            #[allow(unused_variables, unreachable_code, unreachable_patterns, clippy::match_single_binding)]
            impl<M: #trait_ident, C: ::typecast_core::Codec> #core::Migration<C> for #migrate<M>
            where
                #(#codec_bounds)*
            {
                type Older = #older_provider;
                type Newer = #newer_provider;

                fn migrate(
                    &self,
                    segment: #core::MessageSegment,
                    receiver: #core::Role,
                    type_id: u32,
                    reader: &mut <C as ::typecast_core::Codec>::Reader<'_>,
                    writer: &mut <C as ::typecast_core::Codec>::Writer,
                ) -> ::std::result::Result<u32, #core::ErrorCode> {
                    match (receiver, segment, type_id) {
                        #(#migration_cases)*
                        _ => ::std::result::Result::Err(#core::ErrorCode::UnsupportedVersion),
                    }
                }

                fn find_older_message(&self, receiver: #core::Role, type_id: u32) -> ::std::option::Option<u32> {
                    match (receiver, type_id) {
                        #(#older_messages)*
                        _ => ::std::option::Option::None,
                    }
                }
            }
        }
    }

    fn passthrough(&self) -> Vec<TokenStream2> {
        let core = self.core;

        self.plan
            .messages
            .iter()
            .flat_map(|migration| {
                let role = Self::generate_role(core, migration.older.message.receiver);

                migration.passthrough.iter().map(move |&segment| {
                    let up = Self::goes_up(migration, segment);
                    let (from_id, to_id) = if up {
                        (migration.older.id, migration.newer.id)
                    } else {
                        (migration.newer.id, migration.older.id)
                    };
                    let segment = Self::generate_segment(core, segment);

                    quote! {
                        (#role, #segment, #from_id) => ::std::result::Result::Ok(#to_id),
                    }
                })
            })
            .collect()
    }

    fn rewritten(&self) -> Vec<Rewritten<'_, 'a>> {
        self.plan
            .messages
            .iter()
            .flat_map(|migration| {
                let message = Rewritten {
                    migration,
                    segment: MessageSegment::Message,
                    direction: migration.message.direction,
                    migrate: None,
                };
                let segments = migration
                    .segments
                    .iter()
                    .map(move |(segment, migrate)| Rewritten {
                        migration,
                        segment: *segment,
                        direction: migrate.direction,
                        migrate: Some(*migrate),
                    });

                std::iter::once(message).chain(segments)
            })
            .collect()
    }

    fn goes_up(migration: &MessageMigration<'_, '_>, segment: MessageSegment) -> bool {
        let up = migration.message.direction == Direction::Up;

        up != segment.is_response()
    }

    fn generate_role(core: &TokenStream2, role: Role) -> TokenStream2 {
        match role {
            Role::Client => quote!(#core::Role::Client),
            Role::Provider => quote!(#core::Role::Provider),
        }
    }

    fn generate_segment(core: &TokenStream2, segment: MessageSegment) -> TokenStream2 {
        let variant = format_ident!("{}", segment.to_pascal());

        quote!(#core::MessageSegment::#variant)
    }

    fn select_side(&self, newer: bool) -> &Side<'a> {
        if newer { &self.newer } else { &self.older }
    }

    fn generate_message_type(side: &Side<'_>, plan: &MessagePlan<'_>) -> TokenStream2 {
        let path = side.path;
        let ident = plan.message.name.to_pascal_ident();

        if BinaryTypeMapper::borrows(&plan.body) {
            quote!(#path::#ident<'static>)
        } else {
            quote!(#path::#ident)
        }
    }

    fn generate_types(&self, rewritten: &Rewritten<'_, '_>) -> (TokenStream2, TokenStream2) {
        let (from, to) = (
            self.select_side(rewritten.direction.is_from_newer()),
            self.select_side(!rewritten.direction.is_from_newer()),
        );

        match rewritten.migrate {
            None => {
                let message = rewritten.migration.message;

                (
                    Self::generate_message_type(from, message.from),
                    Self::generate_message_type(to, message.to),
                )
            }
            Some(migrate) => (
                from.types.rust().map_type(migrate.from),
                to.types.rust().map_type(migrate.to),
            ),
        }
    }

    fn generate_rewrite_case(&self, rewritten: &Rewritten<'_, '_>) -> TokenStream2 {
        let core = self.core;
        let migration = rewritten.migration;
        let role = Self::generate_role(core, migration.older.message.receiver);
        let segment = Self::generate_segment(core, rewritten.segment);
        let (from_id, to_id) = if rewritten.direction.is_from_newer() {
            (migration.newer.id, migration.older.id)
        } else {
            (migration.older.id, migration.newer.id)
        };
        let (from_type, _) = self.generate_types(rewritten);
        let method = Symbol::Migrate(migration.newer.message, rewritten.segment).to_snake_ident();

        quote! {
            (#role, #segment, #from_id) => {
                let value = <#from_type as ::typecast_core::Decode<C>>::decode(reader)
                    .map_err(|_| #core::ErrorCode::MalformedMessage)?;
                let value = self.0.#method(value)?;
                ::typecast_core::Encode::<C>::encode(&value, writer)
                    .map_err(#core::ErrorCode::of_migration)?;
                ::std::result::Result::Ok(#to_id)
            }
        }
    }

    fn generate_method(
        &self,
        rewritten: &Rewritten<'_, '_>,
        conversions: &RustMigrationBuilder<'_>,
    ) -> TokenStream2 {
        let core = self.core;
        let migration = rewritten.migration;
        let name = &migration.older.message.name;
        let method = Symbol::Migrate(migration.newer.message, rewritten.segment).to_snake_ident();
        let (from_type, to_type) = self.generate_types(rewritten);
        let docs = match rewritten.segment {
            MessageSegment::Message => format!(" Rewrites `{name}`."),
            MessageSegment::MessageItem => format!(" Rewrites an item of the stream of `{name}`."),
            MessageSegment::MessageEnd => {
                format!(" Rewrites what the stream of `{name}` ends with.")
            }
            MessageSegment::ResponseEnd => format!(" Rewrites the response to `{name}`."),
            MessageSegment::ResponseStart => {
                format!(" Rewrites what the response to `{name}` starts with.")
            }
            MessageSegment::ResponseItem => {
                format!(" Rewrites an item of the response to `{name}`.")
            }
            MessageSegment::Failure => format!(" Rewrites what `{name}` failed with."),
        };
        let (body, parameter) = match rewritten.migrate {
            None => {
                let message = migration.message;
                let body = message.automatic.then(|| {
                    let fields = conversions.convert_fields(
                        message.direction,
                        &MigrationPlan::collect_fields(message.from),
                        &MigrationPlan::collect_fields(message.to),
                        &|field| quote!(message.#field),
                        true,
                    );
                    let to_path = self.select_side(!message.direction.is_from_newer()).path;
                    let ident = message.to.message.name.to_pascal_ident();

                    quote! {{ ::std::result::Result::Ok(#to_path::#ident { #fields }) }}
                });
                let parameter = if body.is_some() && message.from.body.is_empty() {
                    quote!(_message)
                } else {
                    quote!(message)
                };

                (body, parameter)
            }
            Some(migrate) => {
                let body = migrate.automatic.then(|| {
                    let value = conversions.convert(
                        migrate.direction,
                        migrate.from,
                        migrate.to,
                        &quote!(value),
                        false,
                    );

                    quote! {{ ::std::result::Result::Ok(#value) }}
                });

                (body, quote!(value))
            }
        };
        let terminator = body.is_none().then(|| quote!(;));

        quote! {
            #[doc = #docs]
            fn #method(&self, #parameter: #from_type) -> ::std::result::Result<#to_type, #core::ErrorCode>
            #body
            #terminator
        }
    }
}
