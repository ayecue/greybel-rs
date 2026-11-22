mod literals;
mod types;

pub use types::FieldHead;

use super::lexer::{Lexer, Token, TokenKind};
use crate::check::NameCase;
use crate::error::DefinitionError;
use crate::library::{ImportLink, SchemaLibrary};
use crate::model::{
    Constant, DocumentationRef, ExtensionPlace, FieldId, Import, MemberId, Schema, Span, Tag,
    TagDeclaration, TagList, TagPlace, TypeDeclaration, TypeKind, VariantId,
};
use crate::versions::Version;

pub(super) const STRUCT: &str = "struct";
pub(super) const UNION: &str = "union";
pub(super) const ENUM: &str = "enum";
pub(super) const FLATTEN: &str = "flatten";
pub(super) const EXTENDS: &str = "extends";
pub const RENAMES: &str = "renames";
pub(super) const USE: &str = "use";
pub(super) const AS: &str = "as";
const TYPEDEF: &str = "typedef";
const TYPEDEF_VERSION: Version = Version::new(1, 0);
pub(super) const CONST: &str = "const";
pub(super) const TAG: &str = "tag";
pub(super) const ON: &str = "on";
pub(super) const REPEATABLE: &str = "repeated";
pub(super) const MATCH: &str = "match";
pub(super) const TRUE: &str = "true";
pub(super) const FALSE: &str = "false";
pub(super) const NULL: &str = "null";
pub(super) const BOOL: &str = "bool";
pub(super) const CHAR: &str = "char";
pub(super) const STRING: &str = "string";
pub(super) const BYTES: &str = "bytes";
pub(super) const LIST: &str = "list";
pub(super) const RECORD: &str = "record";

/// Parses the schema language: a `.schema` file on its own, or the type items of a language built on it, whose
/// parser passes it every item it has no keyword for and parses its own items with its token methods.
pub struct SchemaParser {
    tokens: Vec<Token>,
    position: usize,
    fields: u32,
    variants: u32,
    members: u32,
    /// The places the language built on the schema language adds for tags.
    extension_places: &'static [ExtensionPlace],
    schema: Schema,
}

impl SchemaParser {
    /// # Errors
    ///
    /// Returns an error for a character the language has no token for.
    pub fn new(
        source: &str,
        extension_places: &'static [ExtensionPlace],
    ) -> Result<Self, DefinitionError> {
        Ok(Self {
            tokens: Lexer::new(source).tokenize()?,
            position: 0,
            fields: 0,
            variants: 0,
            members: 0,
            extension_places,
            schema: Schema::default(),
        })
    }

    /// Parses a `.schema` file: its items to the end, with its imports from `library`.
    pub(crate) fn parse(mut self, library: &mut SchemaLibrary) -> Result<Schema, DefinitionError> {
        loop {
            let docs = self.parse_docs();
            let tags = self.parse_tags()?;

            if self.peek().kind == TokenKind::End && docs.is_empty() && tags.is_empty() {
                self.link_imports(library)?;

                return Ok(self.schema);
            }

            if self.is_keyword(USE) && docs.is_empty() && tags.is_empty() {
                self.parse_use()?;
                continue;
            }

            if !self.parse_item(docs, tags)? {
                return Err(
                    self.create_token_error("`use`, `const`, `tag`, `struct`, `union` or `enum`")
                );
            }
        }
    }

    /// The items parsed so far.
    #[must_use]
    pub fn into_schema(self) -> Schema {
        self.schema
    }

    /// Parses the item at the current token, after its `docs` and `tags`, when it is one of the schema language:
    /// `const`, `tag`, `struct`, `union` or `enum`. Returns false, consuming nothing, for any other token.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid item.
    pub fn parse_item(
        &mut self,
        docs: DocumentationRef,
        tags: TagList,
    ) -> Result<bool, DefinitionError> {
        let token = self.peek().clone();
        let TokenKind::Ident(keyword) = &token.kind else {
            return Ok(false);
        };

        if [CONST, TAG].contains(&keyword.as_str()) && !tags.is_empty() {
            return Err(DefinitionError::new(
                token.span,
                format!("a `{keyword}` can't have tags"),
            ));
        }

        match keyword.as_str() {
            TAG => {
                self.advance();

                let declaration = self.parse_tag_declaration(docs, token.span)?;

                self.schema.push_tag(declaration);
            }
            CONST => {
                self.advance();

                let name = self.parse_name()?;

                self.expect(':')?;

                let ty = self.parse_type_ref()?;

                self.expect('=')?;

                let value = self.parse_literal()?;

                self.expect(';')?;
                self.schema.push_constant(Constant {
                    docs,
                    name,
                    ty,
                    value,
                    origin: None,
                    span: token.span,
                });
            }
            STRUCT | UNION | ENUM => {
                self.advance();

                let name = self.parse_name()?;
                let renames = self.parse_renames()?;
                let kind = match keyword.as_str() {
                    STRUCT => {
                        let parent = if self.consume_keyword(EXTENDS) {
                            let name = self.parse_name()?;

                            Some(self.parse_qualified_name(name)?)
                        } else {
                            None
                        };

                        TypeKind::Struct {
                            parent,
                            fields: self.parse_fields()?,
                        }
                    }
                    UNION => TypeKind::Union(self.parse_variants()?),
                    _ => TypeKind::Enumeration(self.parse_members()?),
                };

                self.schema.push_type(TypeDeclaration {
                    docs,
                    tags,
                    name,
                    renames,
                    kind,
                    overlay: None,
                    origin: None,
                    span: token.span,
                });
            }
            _ => return Ok(false),
        }

        Ok(true)
    }

    /// Parses `use typedef 1.0;`, which declares typedef's generator tags, or the import `use name M.m;` with an
    /// optional `as alias`, which [`Self::link_imports`] resolves.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid `use`, or a second import of a schema.
    pub fn parse_use(&mut self) -> Result<(), DefinitionError> {
        let span = self.peek().span;

        self.advance();

        let name = self.parse_name()?;
        let version = self.parse_version()?;

        if name == TYPEDEF {
            if version != TYPEDEF_VERSION {
                return Err(DefinitionError::new(
                    span,
                    format!(
                        "`use {TYPEDEF}` takes version {TYPEDEF_VERSION}, the generator tags of typedef"
                    ),
                ));
            }

            self.expect(';')?;
            for declaration in TagDeclaration::create_typedef_tags(span) {
                self.schema.push_tag(declaration);
            }

            return Ok(());
        }

        let alias = if self.consume_keyword(AS) {
            let alias = self.parse_name()?;

            if !NameCase::Snake.matches(&alias) {
                return Err(DefinitionError::new(
                    span,
                    format!("the alias `{alias}` must be snake_case"),
                ));
            }

            Some(alias)
        } else {
            None
        };

        self.expect(';')?;
        if self.schema.imports.iter().any(|import| import.name == name) {
            return Err(DefinitionError::new(
                span,
                format!("`{name}` is already imported; a file imports one version of a schema"),
            ));
        }

        self.schema.imports.push(Import {
            name,
            version,
            alias,
            span,
        });

        Ok(())
    }

    /// Parses a version such as `1.2`.
    ///
    /// # Errors
    ///
    /// Returns an error for a missing or out-of-range number.
    pub fn parse_version(&mut self) -> Result<Version, DefinitionError> {
        let span = self.peek().span;
        let major = self.parse_number()?;

        self.expect('.')?;

        let minor = self.parse_number()?;
        let part = |number: u32| {
            u16::try_from(number).map_err(|_| {
                DefinitionError::new(
                    span,
                    "a version's major and minor numbers must be at most 65,535",
                )
            })
        };

        Ok(Version::new(part(major)?, part(minor)?))
    }

    /// Declares the types, constants and tags of every import, from `library`, after the parsed items. Imported
    /// fields, variants and members continue the IDs of the parsed ones.
    ///
    /// # Errors
    ///
    /// Returns an error for an import that can't be loaded or that declares a name the file declares too.
    pub fn link_imports(&mut self, library: &mut SchemaLibrary) -> Result<(), DefinitionError> {
        for import in self.schema.imports.clone() {
            let import_schema = library.resolve(&import)?;

            ImportLink::new(&import, &import_schema, self).apply()?;
        }

        Ok(())
    }

    pub(crate) fn allocate_field_id(&mut self) -> FieldId {
        let id = FieldId(self.fields);

        self.fields += 1;

        id
    }

    pub(crate) fn allocate_variant_id(&mut self) -> VariantId {
        let id = VariantId(self.variants);

        self.variants += 1;

        id
    }

    pub(crate) fn allocate_member_id(&mut self) -> MemberId {
        let id = MemberId(self.members);

        self.members += 1;

        id
    }

    pub(crate) fn schema(&self) -> &Schema {
        &self.schema
    }

    pub(crate) fn schema_mut(&mut self) -> &mut Schema {
        &mut self.schema
    }

    /// Parses `tag name: Type on place, place repeated;` after the `tag` keyword.
    fn parse_tag_declaration(
        &mut self,
        docs: DocumentationRef,
        span: Span,
    ) -> Result<TagDeclaration, DefinitionError> {
        let name = self.parse_name()?;
        let ty = if self.consume(':') {
            Some(self.parse_type_ref()?)
        } else {
            None
        };

        if !self.consume_keyword(ON) {
            return Err(self.create_token_error("`:` or `on`"));
        }

        let mut places = Vec::new();

        loop {
            let place_span = self.peek().span;
            let keyword = self.parse_name()?;
            let Some(place) = self.resolve_tag_place(&keyword) else {
                let keywords: Vec<String> = self
                    .places()
                    .map(|place| format!("`{}`", place.keyword()))
                    .collect();

                return Err(DefinitionError::new(
                    place_span,
                    format!(
                        "`{keyword}` isn't a place for tags; use one of {}",
                        keywords.join(", ")
                    ),
                ));
            };

            if places.contains(&place) {
                return Err(DefinitionError::new(
                    place_span,
                    format!("the tag `{name}` lists `{keyword}` twice"),
                ));
            }

            places.push(place);
            if !self.consume(',') {
                break;
            }
        }

        let repeatable = self.consume_keyword(REPEATABLE);

        self.expect(';')?;

        Ok(TagDeclaration {
            docs,
            name,
            ty,
            places,
            repeatable,
            span,
        })
    }

    /// The places of the language built on the schema language, then those of the schema language.
    fn places(&self) -> impl Iterator<Item = TagPlace> {
        self.extension_places
            .iter()
            .map(|place| TagPlace::Extension(*place))
            .chain(TagPlace::SCHEMA)
    }

    fn resolve_tag_place(&self, keyword: &str) -> Option<TagPlace> {
        self.places().find(|place| place.keyword() == keyword)
    }

    /// Parses every `@name` and `@name(value)` annotation before an item.
    pub fn parse_tags(&mut self) -> Result<TagList, DefinitionError> {
        let mut tags = TagList::default();

        while self.is('@') {
            let span = self.peek().span;

            self.advance();

            let name = self.parse_name()?;
            let value = if self.consume('(') {
                let value = self.parse_literal()?;

                self.expect(')')?;

                Some(value)
            } else {
                None
            };

            tags.push(Tag { name, value, span });
        }

        Ok(tags)
    }

    pub fn parse_docs(&mut self) -> DocumentationRef {
        let mut docs = DocumentationRef::default();

        while let TokenKind::Doc(line) = &self.peek().kind {
            docs.push(line.clone());
            self.advance();
        }

        docs
    }

    pub fn parse_name(&mut self) -> Result<String, DefinitionError> {
        match &self.peek().kind {
            TokenKind::Ident(name) => {
                let name = name.clone();

                self.advance();

                Ok(name)
            }
            _ => Err(self.create_token_error("a name")),
        }
    }

    /// Parses `.name` after the import alias `prefix`, when a `.` follows.
    /// Parses `renames name`, the name of the previous major's item, when it follows.
    ///
    /// # Errors
    ///
    /// Returns an error when no name follows `renames`.
    pub fn parse_renames(&mut self) -> Result<Option<String>, DefinitionError> {
        if self.consume_keyword(RENAMES) {
            Ok(Some(self.parse_name()?))
        } else {
            Ok(None)
        }
    }

    fn parse_qualified_name(&mut self, prefix: String) -> Result<String, DefinitionError> {
        if !self.consume('.') {
            return Ok(prefix);
        }

        Ok(format!("{prefix}.{}", self.parse_name()?))
    }

    fn is_qualified(&self) -> bool {
        matches!(
            self.tokens.get(self.position + 1..self.position + 3),
            Some([
                Token {
                    kind: TokenKind::Punct('.'),
                    ..
                },
                Token {
                    kind: TokenKind::Ident(_),
                    ..
                }
            ])
        )
    }

    pub fn parse_text(&mut self) -> Result<String, DefinitionError> {
        match &self.peek().kind {
            TokenKind::Text(text) => {
                let text = text.clone();

                self.advance();

                Ok(text)
            }
            _ => Err(self.create_token_error("a text in quotes")),
        }
    }

    pub fn is_keyword(&self, keyword: &str) -> bool {
        matches!(&self.peek().kind, TokenKind::Ident(ident) if ident == keyword)
    }

    pub fn consume_keyword(&mut self, keyword: &str) -> bool {
        let present = self.is_keyword(keyword);

        if present {
            self.advance();
        }

        present
    }

    pub fn expect(&mut self, punct: char) -> Result<(), DefinitionError> {
        if self.consume(punct) {
            Ok(())
        } else {
            Err(self.create_token_error(&format!("`{punct}`")))
        }
    }

    pub fn is(&self, punct: char) -> bool {
        self.peek().kind == TokenKind::Punct(punct)
    }

    pub fn consume(&mut self, punct: char) -> bool {
        let present = self.is(punct);

        if present {
            self.advance();
        }

        present
    }

    pub fn peek(&self) -> &Token {
        &self.tokens[self.position.min(self.tokens.len() - 1)]
    }

    pub fn peek_next(&self) -> &Token {
        &self.tokens[(self.position + 1).min(self.tokens.len() - 1)]
    }

    pub fn advance(&mut self) {
        self.position += 1;
    }

    pub fn create_token_error(&self, expectation: &str) -> DefinitionError {
        let token = self.peek();
        let actual = match &token.kind {
            TokenKind::Ident(name) => format!("`{name}`"),
            TokenKind::Text(text) => format!("\"{text}\""),
            TokenKind::Number(digits) => format!("`{digits}`"),
            TokenKind::Doc(_) => "a doc comment".to_owned(),
            TokenKind::Punct(punct) => format!("`{punct}`"),
            TokenKind::Arrow => "`->`".to_owned(),
            TokenKind::End => "the end of the file".to_owned(),
        };

        DefinitionError::new(
            token.span,
            format!("expected {expectation}, found {actual}"),
        )
    }
}
