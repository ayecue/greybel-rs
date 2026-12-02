use duplex_protocol::{
    MessageMigration, MessagePlan, MessageSegment, MigrationPlan, Plan, ProtocolPlan, Role, Symbol,
};
use proc_macro2::TokenStream as TokenStream2;
use quote::{format_ident, quote};
use syn::Path;
use typecast_binary_layout_rs::BinaryTypeMapper;
use typecast_binary_rs::Binary;
use typedef_rs::{ImportModuleTable, RustIdent, RustMigrationBuilder};
use typedef_schema::{Direction, Rewrite, TypeShape};

use super::names::SymbolIdent;

pub struct Side<'a> {
    protocol: &'a ProtocolPlan<'a>,
    path: &'a Path,
    types: BinaryTypeMapper<'a>,
}

impl<'a> Side<'a> {
    pub fn new(plan: &'a Plan<'a>, path: &'a Path, imports: &'a ImportModuleTable) -> Option<Self> {
        Some(Self {
            protocol: plan.protocol.as_ref()?,
            path,
            types: BinaryTypeMapper::new(&Binary, &plan.layout, Some(path)).with_imports(imports),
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
    older_side: Side<'a>,
    newer_side: Side<'a>,
    imports: Option<&'a ImportModuleTable>,
}

struct SegmentRewrite<'p, 'd> {
    migration: &'p MessageMigration<'p, 'd>,
    segment: MessageSegment,
    direction: Direction,
    rewrite: Option<Rewrite<&'p TypeShape<'d>>>,
}

impl<'a> MigrationBuilder<'a> {
    pub fn new(
        core: &'a TokenStream2,
        plan: MigrationPlan<'a, 'a>,
        older_side: Side<'a>,
        newer_side: Side<'a>,
    ) -> Self {
        Self {
            core,
            plan,
            older_side,
            newer_side,
            imports: None,
        }
    }

    pub fn with_imports(mut self, imports: &'a ImportModuleTable) -> Self {
        self.imports = Some(imports);

        self
    }

    pub fn generate(&self) -> TokenStream2 {
        let core = self.core;
        let protocol = self.newer_side.protocol.protocol;
        let from_major = self.older_side.protocol.version.major;
        let name = Symbol::Migration(protocol, from_major).to_pascal();
        let trait_ident = name.to_ident();
        let rewrite_ident = format_ident!("{name}Rewrite");
        let conversions =
            RustMigrationBuilder::new(&self.plan.types, self.older_side.path, self.newer_side.path);
        let conversions = match self.imports {
            Some(imports) => conversions.with_imports(imports),
            None => conversions,
        };
        let segment_rewrites = self.collect_segment_rewrites();
        let methods: Vec<TokenStream2> = segment_rewrites
            .iter()
            .map(|segment_rewrite| self.generate_method(segment_rewrite, &conversions))
            .collect();
        let type_methods = conversions.generate_methods(&self.plan.resolve_conversions());
        let migration_cases: Vec<TokenStream2> = segment_rewrites
            .iter()
            .map(|segment_rewrite| self.generate_rewrite_case(segment_rewrite))
            .chain(self.generate_passthrough_cases())
            .collect();
        let codec_bounds: Vec<TokenStream2> = segment_rewrites
            .iter()
            .map(|segment_rewrite| {
                let (from_type, to_type) = self.generate_types(segment_rewrite);

                quote! {
                    #from_type: ::typecast_core::Decode<C>,
                    #to_type: ::typecast_core::Encode<C>,
                }
            })
            .collect();
        let generate_provider = |side: &Side<'_>| side.generate_peer(Role::Provider);
        let (older_provider, newer_provider) = (
            generate_provider(&self.older_side),
            generate_provider(&self.newer_side),
        );
        let older_messages = self.plan.messages.iter().map(|migration| {
            let role = Self::generate_role(core, migration.older_message.message.receiver);
            let (older_id, newer_id) = (migration.older_message.id, migration.newer_message.id);

            quote! { (#role, #newer_id) => ::std::option::Option::Some(#older_id), }
        });

        quote! {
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
                    channel.migrate(#rewrite_ident(self));
                }
            }

            struct #rewrite_ident<M>(M);

            #[allow(unused_variables, unreachable_code, unreachable_patterns, clippy::match_single_binding)]
            impl<M: #trait_ident, C: ::typecast_core::Codec> #core::Migration<C> for #rewrite_ident<M>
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

    fn generate_passthrough_cases(&self) -> Vec<TokenStream2> {
        let core = self.core;

        self.plan
            .messages
            .iter()
            .flat_map(|migration| {
                let role = Self::generate_role(core, migration.older_message.message.receiver);

                migration.passthrough_segments.iter().map(move |&segment| {
                    let is_up = Self::is_upcast(migration, segment);
                    let (from_id, to_id) = if is_up {
                        (migration.older_message.id, migration.newer_message.id)
                    } else {
                        (migration.newer_message.id, migration.older_message.id)
                    };
                    let segment = Self::generate_segment(core, segment);

                    quote! {
                        (#role, #segment, #from_id) => ::std::result::Result::Ok(#to_id),
                    }
                })
            })
            .collect()
    }

    fn collect_segment_rewrites(&self) -> Vec<SegmentRewrite<'_, 'a>> {
        self.plan
            .messages
            .iter()
            .flat_map(|migration| {
                let segment_rewrite = SegmentRewrite {
                    migration,
                    segment: MessageSegment::Message,
                    direction: migration.message.direction,
                    rewrite: None,
                };
                let segments =
                    migration
                        .segments
                        .iter()
                        .map(move |(segment, migrate)| SegmentRewrite {
                            migration,
                            segment: *segment,
                            direction: migrate.direction,
                            rewrite: Some(*migrate),
                        });

                std::iter::once(segment_rewrite).chain(segments)
            })
            .collect()
    }

    fn is_upcast(migration: &MessageMigration<'_, '_>, segment: MessageSegment) -> bool {
        let is_up = migration.message.direction == Direction::Up;

        is_up != segment.is_response()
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

    fn select_side(&self, is_newer: bool) -> &Side<'a> {
        if is_newer {
            &self.newer_side
        } else {
            &self.older_side
        }
    }

    fn generate_message_type(side: &Side<'_>, plan: &MessagePlan<'_>) -> TokenStream2 {
        let path = side.path;
        let ident = plan.message.name.to_pascal_ident();

        if BinaryTypeMapper::has_borrowed_fields(&plan.body) {
            quote!(#path::#ident<'static>)
        } else {
            quote!(#path::#ident)
        }
    }

    fn generate_types(
        &self,
        segment_rewrite: &SegmentRewrite<'_, '_>,
    ) -> (TokenStream2, TokenStream2) {
        let (from_side, to_side) = (
            self.select_side(segment_rewrite.direction.is_from_newer()),
            self.select_side(!segment_rewrite.direction.is_from_newer()),
        );

        match segment_rewrite.rewrite {
            None => {
                let message_rewrite = segment_rewrite.migration.message;

                (
                    Self::generate_message_type(from_side, message_rewrite.from),
                    Self::generate_message_type(to_side, message_rewrite.to),
                )
            }
            Some(migrate) => (
                from_side.types.rust().map_type(migrate.from),
                to_side.types.rust().map_type(migrate.to),
            ),
        }
    }

    fn generate_rewrite_case(&self, segment_rewrite: &SegmentRewrite<'_, '_>) -> TokenStream2 {
        let core = self.core;
        let migration = segment_rewrite.migration;
        let role = Self::generate_role(core, migration.older_message.message.receiver);
        let segment = Self::generate_segment(core, segment_rewrite.segment);
        let (from_id, to_id) = if segment_rewrite.direction.is_from_newer() {
            (migration.newer_message.id, migration.older_message.id)
        } else {
            (migration.older_message.id, migration.newer_message.id)
        };
        let (from_type, _) = self.generate_types(segment_rewrite);
        let method =
            Symbol::MigrateMethod(migration.newer_message.message, segment_rewrite.segment)
                .to_snake_ident();

        quote! {
            (#role, #segment, #from_id) => {
                let value = <#from_type as ::typecast_core::Decode<C>>::decode(reader)
                    .map_err(|_| #core::ErrorCode::MalformedMessage)?;
                let value = self.0.#method(value)?;
                ::typecast_core::Encode::<C>::encode(&value, writer)
                    .map_err(#core::ErrorCode::from_migration_error)?;
                ::std::result::Result::Ok(#to_id)
            }
        }
    }

    fn generate_method(
        &self,
        segment_rewrite: &SegmentRewrite<'_, '_>,
        conversions: &RustMigrationBuilder<'_>,
    ) -> TokenStream2 {
        let core = self.core;
        let migration = segment_rewrite.migration;
        let method =
            Symbol::MigrateMethod(migration.newer_message.message, segment_rewrite.segment)
                .to_snake_ident();
        let (from_type, to_type) = self.generate_types(segment_rewrite);
        let (body, parameter) = match segment_rewrite.rewrite {
            None => {
                let message_rewrite = migration.message;
                let body = message_rewrite.automatic.then(|| {
                    let fields = conversions.convert_fields(
                        message_rewrite.direction,
                        &MigrationPlan::collect_fields(message_rewrite.from),
                        (
                            &MigrationPlan::to_path(message_rewrite.to),
                            &MigrationPlan::collect_fields(message_rewrite.to),
                        ),
                        &|field| quote!(message.#field),
                        true,
                    );
                    let to_path = self
                        .select_side(!message_rewrite.direction.is_from_newer())
                        .path;
                    let ident = message_rewrite.to.message.name.to_pascal_ident();

                    quote! {{ ::std::result::Result::Ok(#to_path::#ident { #fields }) }}
                });
                let parameter = if body.is_some() && message_rewrite.from.body.is_empty() {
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
            fn #method(&self, #parameter: #from_type) -> ::std::result::Result<#to_type, #core::ErrorCode>
            #body
            #terminator
        }
    }
}
