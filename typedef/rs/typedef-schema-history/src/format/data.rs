use std::path::Path;

use serde_json::{Number, Value as Json};
use typedef_schema_definition::{
    ConversionMode, EntryKind, FillSource, Literal, Rename, Rule, RuleSet, Version,
    VersionMigration,
};

use super::{
    HistoryReader, HistoryWriter, ItemMetadata, MajorFooter, OrdinaryTag, OrdinaryTagDeclaration,
};
use crate::{Entry, HistoryError, HistoryForm, LiteralData, TypeCode, VersionLock, VersionRecord};

const FORMAT_4: u8 = 4;
const MAGIC: &[u8; 3] = b"TDH";
const LOCK: u8 = 1;
const HAS_MIGRATION: u8 = 2;
const FOOTER_VERSION: u8 = 1;

/// `M.data`: length-delimited records followed by unhashed newest-version metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct MajorData {
    pub major: u16,
    pub files: Vec<VersionRecord>,
    pub footer: MajorFooter,
}

impl MajorData {
    pub const EXTENSION: &'static str = "data";

    #[must_use]
    pub fn file_name(major: u16) -> String {
        format!("{major}.{}", Self::EXTENSION)
    }

    #[must_use]
    pub fn parse_file_name(name: &str) -> Option<u16> {
        let (stem, extension) = name.rsplit_once('.')?;

        (extension == Self::EXTENSION)
            .then(|| stem.parse().ok())
            .flatten()
    }

    pub fn parse(file: &Path, bytes: &[u8]) -> Result<Self, HistoryError> {
        let mut reader = HistoryReader::new(file, bytes);

        if reader.read_slice(3)? != MAGIC {
            return Err(reader.error("expected the `TDH` header"));
        }

        let format = reader.read_u8()?;
        let major = reader.read_u16()?;

        if format != FORMAT_4 {
            return Err(reader.error(&format!("expected format {FORMAT_4}")));
        }

        let record_length = reader.read_count()?;
        let record_bytes = reader.read_slice(record_length)?;
        let mut record_reader = HistoryReader::new(file, record_bytes);
        let files = read_records(&mut record_reader, major)?;
        let footer_length = reader.read_count()?;
        let footer_bytes = reader.read_slice(footer_length)?;

        if !reader.is_empty() {
            return Err(reader.error("bytes follow the footer"));
        }

        let mut footer_reader = HistoryReader::new(file, footer_bytes);
        let footer = read_footer(&mut footer_reader)?;

        if !footer_reader.is_empty() {
            return Err(footer_reader.error("bytes follow the footer content"));
        }

        Ok(Self {
            major,
            files,
            footer,
        })
    }

    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut records = HistoryWriter::new();
        let mut previous = None;

        for file in &self.files {
            let body = file.encode_body();
            let hash = file
                .lock
                .map_or_else(|| file.compute_hash(previous), |lock| lock.hash);
            let mut flags = 0;

            if file.lock.is_some() {
                flags |= LOCK;
            }

            if file.migration.is_some() {
                flags |= HAS_MIGRATION;
            }

            records.write_u16(file.version.minor);
            records.write_u8(match file.form() {
                HistoryForm::Model => 0,
                HistoryForm::Patch => 1,
            });
            records.write_u8(flags);
            records.write_varuint(u64::from(file.encoding_revision));
            records.write_u32(hash);
            records.write_bytes(&body);
            previous = Some(hash);
        }

        let records = records.into_bytes();
        let footer = encode_footer(&self.footer);
        let mut writer = HistoryWriter::new();

        writer.write_bytes(MAGIC);
        writer.write_u8(FORMAT_4);
        writer.write_u16(self.major);
        writer.write_count(records.len());
        writer.write_bytes(&records);
        writer.write_count(footer.len());
        writer.write_bytes(&footer);

        writer.into_bytes()
    }
}

fn read_records(
    reader: &mut HistoryReader<'_>,
    major: u16,
) -> Result<Vec<VersionRecord>, HistoryError> {
    let mut files = Vec::new();

    while !reader.is_empty() {
        let minor = reader.read_u16()?;
        let form = match reader.read_u8()? {
            0 => HistoryForm::Model,
            1 => HistoryForm::Patch,
            _ => return Err(reader.error("an unknown record form")),
        };
        let flags = reader.read_u8()?;

        if flags & !(LOCK | HAS_MIGRATION) != 0 {
            return Err(reader.error("unknown record flags"));
        }

        let encoding_revision = reader
            .read_varuint()?
            .try_into()
            .map_err(|_| reader.error("an encoding revision exceeds u32"))?;
        let hash = reader.read_u32()?;
        let version = Version::new(major, minor);

        if form != HistoryForm::from_version(version) {
            return Err(reader.error(&format!(
                "{version} is a {}; a major's first version is its model and every later one a patch",
                form.describe()
            )));
        }

        let count = reader.read_count()?;
        let mut entries = Vec::with_capacity(count.min(reader.unread_len()));

        for _ in 0..count {
            entries.push(read_entry(reader)?);
        }

        let migration = if flags & HAS_MIGRATION != 0 {
            Some(read_migration(reader)?)
        } else {
            None
        };

        files.push(VersionRecord {
            version,
            lock: (flags & LOCK != 0).then_some(VersionLock { hash }),
            entries,
            migration,
            encoding_revision,
        });
    }

    if files.is_empty() {
        return Err(reader.error("the file contains no version"));
    }

    Ok(files)
}

impl VersionRecord {
    #[must_use]
    pub fn encode_entries(&self) -> Vec<u8> {
        let mut writer = HistoryWriter::new();

        write_entries(&mut writer, &self.entries);

        writer.into_bytes()
    }

    #[must_use]
    pub fn encode_migration(&self) -> Option<Vec<u8>> {
        self.migration.as_ref().map(|migration| {
            let mut writer = HistoryWriter::new();

            write_migration(&mut writer, migration);

            writer.into_bytes()
        })
    }

    fn encode_body(&self) -> Vec<u8> {
        let mut writer = HistoryWriter::new();

        write_entries(&mut writer, &self.entries);
        if let Some(migration) = &self.migration {
            write_migration(&mut writer, migration);
        }

        writer.into_bytes()
    }

    /// Chained after the hash `previous` of the previous version of the major.
    #[must_use]
    pub fn compute_hash(&self, previous: Option<u32>) -> u32 {
        let mut writer = HistoryWriter::new();

        if let Some(hash) = previous {
            writer.write_u32(hash);
        }

        writer.write_varuint(u64::from(self.encoding_revision));
        writer.write_bytes(&self.encode_body());

        writer
            .into_bytes()
            .iter()
            .fold(2_166_136_261, |hash, byte| {
                (hash ^ u32::from(*byte)).wrapping_mul(16_777_619)
            })
    }
}

fn write_entries(writer: &mut HistoryWriter, entries: &[Entry]) {
    writer.write_count(entries.len());
    for entry in entries {
        writer.write_u8(entry.kind.0);
        writer.write_text(&entry.path);
        writer.write_count(entry.attributes.len());
        for attribute in &entry.attributes {
            write_attribute(writer, attribute);
        }
    }
}

fn read_entry(reader: &mut HistoryReader<'_>) -> Result<Entry, HistoryError> {
    let kind = EntryKind(reader.read_u8()?);
    let path = reader.read_text()?;
    let count = reader.read_count()?;
    let mut attributes = Vec::with_capacity(count.min(reader.unread_len()));

    for _ in 0..count {
        attributes.push(read_attribute(reader)?);
    }

    let entry = Entry {
        kind,
        path,
        attributes,
    };

    normalize_entry_literals(entry)
}

fn normalize_entry_literals(mut entry: Entry) -> Result<Entry, HistoryError> {
    let positions: &[usize] = match entry.kind {
        EntryKind::CONSTANT | EntryKind::TAG_VALUE => &[1],
        EntryKind::FIELD => &[2],
        _ => &[],
    };

    for &index in positions {
        if entry.attribute(index).is_null() {
            continue;
        }

        let literal = LiteralData::decode(entry.attribute(index))
            .ok_or_else(|| HistoryError::reject_entry(&entry.path, "expected literal data"))?;

        entry.attributes[index] = LiteralData::encode(&literal);
    }

    Ok(entry)
}

fn write_attribute(writer: &mut HistoryWriter, value: &Json) {
    match value {
        Json::Null => writer.write_u8(0),
        Json::Bool(false) => writer.write_u8(1),
        Json::Bool(true) => writer.write_u8(2),
        Json::Number(number) => match (number.as_u64(), number.as_i64()) {
            (Some(value), _) => {
                writer.write_u8(4);
                writer.write_varuint(value);
            }
            (None, Some(value)) => {
                writer.write_u8(3);
                writer.write_zigzag(value);
            }
            (None, None) => {
                writer.write_u8(5);
                writer.write_f64(number.as_f64().unwrap_or_default());
            }
        },
        Json::String(text) => {
            writer.write_u8(6);
            writer.write_text(text);
        }
        Json::Array(items) => {
            writer.write_u8(7);
            writer.write_count(items.len());
            for item in items {
                write_attribute(writer, item);
            }
        }
        Json::Object(_) => unreachable!("history entries have no objects"),
    }
}

fn read_attribute(reader: &mut HistoryReader<'_>) -> Result<Json, HistoryError> {
    Ok(match reader.read_u8()? {
        0 => Json::Null,
        1 => Json::Bool(false),
        2 => Json::Bool(true),
        3 => Json::from(reader.read_zigzag()?),
        4 => Json::from(reader.read_varuint()?),
        5 => {
            let value = reader.read_f64()?;

            Json::Number(
                Number::from_f64(value)
                    .ok_or_else(|| reader.error(&format!("{value} is not a finite number")))?,
            )
        }
        6 => Json::String(reader.read_text()?),
        7 => {
            let count = reader.read_count()?;
            let mut items = Vec::with_capacity(count.min(reader.unread_len()));

            for _ in 0..count {
                items.push(read_attribute(reader)?);
            }

            Json::Array(items)
        }
        _ => return Err(reader.error("an unknown attribute kind")),
    })
}

fn write_migration(writer: &mut HistoryWriter, migration: &VersionMigration) {
    writer.write_count(migration.renames.len());
    for rename in &migration.renames {
        writer.write_u8(rename.kind.0);
        writer.write_text(&rename.path);
        writer.write_text(&rename.previous_name);
    }

    write_rule_set(writer, &migration.up);
    write_rule_set(writer, &migration.down);
}

fn read_migration(reader: &mut HistoryReader<'_>) -> Result<VersionMigration, HistoryError> {
    let count = reader.read_count()?;
    let mut renames = Vec::with_capacity(count.min(reader.unread_len()));

    for _ in 0..count {
        renames.push(Rename {
            kind: EntryKind(reader.read_u8()?),
            path: reader.read_text()?,
            previous_name: reader.read_text()?,
        });
    }

    Ok(VersionMigration {
        renames,
        up: read_rule_set(reader)?,
        down: read_rule_set(reader)?,
    })
}

fn write_rule_set(writer: &mut HistoryWriter, rules: &RuleSet) {
    writer.write_u8(match rules.mode {
        ConversionMode::Automatic => 0,
        ConversionMode::Manual => 1,
        ConversionMode::Unavailable => 2,
    });
    writer.write_count(rules.rules.len());
    for rule in &rules.rules {
        match rule {
            Rule::Fill { path, source } => {
                writer.write_u8(0);
                writer.write_text(path);
                write_fill(writer, source);
            }
            Rule::Map { path, target } => {
                writer.write_u8(1);
                writer.write_text(path);
                writer.write_text(target);
            }
            Rule::Drop { path } => {
                writer.write_u8(2);
                writer.write_text(path);
            }
            Rule::Manual { path } => {
                writer.write_u8(3);
                writer.write_text(path);
            }
            Rule::Unavailable { path } => {
                writer.write_u8(4);
                writer.write_text(path);
            }
        }
    }
}

fn read_rule_set(reader: &mut HistoryReader<'_>) -> Result<RuleSet, HistoryError> {
    let mode = match reader.read_u8()? {
        0 => ConversionMode::Automatic,
        1 => ConversionMode::Manual,
        2 => ConversionMode::Unavailable,
        _ => return Err(reader.error("an unknown conversion mode")),
    };
    let count = reader.read_count()?;
    let mut rules = Vec::with_capacity(count.min(reader.unread_len()));

    for _ in 0..count {
        let kind = reader.read_u8()?;
        let path = reader.read_text()?;

        rules.push(match kind {
            0 => Rule::Fill {
                path,
                source: read_fill(reader)?,
            },
            1 => Rule::Map {
                path,
                target: reader.read_text()?,
            },
            2 => Rule::Drop { path },
            3 => Rule::Manual { path },
            4 => Rule::Unavailable { path },
            _ => return Err(reader.error("an unknown migration rule")),
        });
    }

    Ok(RuleSet { mode, rules })
}

fn write_fill(writer: &mut HistoryWriter, source: &FillSource) {
    match source {
        FillSource::Constant(literal) => {
            writer.write_u8(0);
            write_attribute(writer, &LiteralData::encode(literal));
        }
        FillSource::Copy(field) => {
            writer.write_u8(1);
            writer.write_text(field);
        }
        FillSource::Map { field, values } => {
            writer.write_u8(2);
            writer.write_text(field);
            writer.write_count(values.len());
            for (from, to) in values {
                write_attribute(writer, &LiteralData::encode(from));
                write_attribute(writer, &LiteralData::encode(to));
            }
        }
    }
}

fn read_fill(reader: &mut HistoryReader<'_>) -> Result<FillSource, HistoryError> {
    Ok(match reader.read_u8()? {
        0 => FillSource::Constant(read_fill_literal(reader)?),
        1 => FillSource::Copy(reader.read_text()?),
        2 => {
            let field = reader.read_text()?;
            let count = reader.read_count()?;
            let mut values = Vec::with_capacity(count.min(reader.unread_len()));

            for _ in 0..count {
                values.push((read_fill_literal(reader)?, read_fill_literal(reader)?));
            }

            FillSource::Map { field, values }
        }
        _ => return Err(reader.error("an unknown fill source")),
    })
}

fn read_fill_literal(reader: &mut HistoryReader<'_>) -> Result<Literal, HistoryError> {
    let json = read_attribute(reader)?;

    LiteralData::decode(&json).ok_or_else(|| reader.error("expected fill literal data"))
}

fn encode_footer(footer: &MajorFooter) -> Vec<u8> {
    let mut writer = HistoryWriter::new();

    writer.write_u8(FOOTER_VERSION);
    writer.write_count(footer.ordinary_tag_declarations.len());
    for declaration in &footer.ordinary_tag_declarations {
        writer.write_text(&declaration.name);
        match &declaration.ty {
            Some(ty) => write_attribute(&mut writer, &TypeCode::encode(ty)),
            None => write_attribute(&mut writer, &Json::Null),
        }

        writer.write_count(declaration.places.len());
        for place in &declaration.places {
            writer.write_text(place);
        }

        writer.write_u8(u8::from(declaration.repeatable));
        write_docs(&mut writer, &declaration.docs);
    }

    writer.write_count(footer.items.len());
    for item in &footer.items {
        writer.write_text(&item.path);
        write_docs(&mut writer, &item.docs);
        writer.write_count(item.ordinary_tags.len());
        for tag in &item.ordinary_tags {
            writer.write_text(&tag.name);

            match &tag.value {
                Some(value) => {
                    writer.write_u8(1);
                    write_attribute(&mut writer, &LiteralData::encode(value));
                }
                None => writer.write_u8(0),
            }
        }
    }

    writer.write_count(footer.extension.len());
    writer.write_bytes(&footer.extension);
    writer.write_u32(footer.model_hash);

    writer.into_bytes()
}

fn read_footer(reader: &mut HistoryReader<'_>) -> Result<MajorFooter, HistoryError> {
    if reader.read_u8()? != FOOTER_VERSION {
        return Err(reader.error("an unknown footer version"));
    }

    let declaration_count = reader.read_count()?;
    let mut ordinary_tag_declarations = Vec::with_capacity(declaration_count);

    for _ in 0..declaration_count {
        let name = reader.read_text()?;
        let type_json = read_attribute(reader)?;
        let ty = if type_json.is_null() {
            None
        } else {
            Some(
                TypeCode::decode(&type_json)
                    .ok_or_else(|| reader.error("an invalid footer tag type"))?,
            )
        };
        let place_count = reader.read_count()?;
        let mut places = Vec::with_capacity(place_count);

        for _ in 0..place_count {
            places.push(reader.read_text()?);
        }

        let repeatable = match reader.read_u8()? {
            0 => false,
            1 => true,
            _ => return Err(reader.error("an invalid footer repeatable flag")),
        };

        ordinary_tag_declarations.push(OrdinaryTagDeclaration {
            docs: read_docs(reader)?,
            name,
            ty,
            places,
            repeatable,
        });
    }

    let item_count = reader.read_count()?;
    let mut items = Vec::with_capacity(item_count);

    for _ in 0..item_count {
        let path = reader.read_text()?;
        let docs = read_docs(reader)?;
        let tag_count = reader.read_count()?;
        let mut ordinary_tags = Vec::with_capacity(tag_count);

        for _ in 0..tag_count {
            let name = reader.read_text()?;
            let value = match reader.read_u8()? {
                0 => None,
                1 => {
                    let json = read_attribute(reader)?;

                    Some(
                        LiteralData::decode(&json)
                            .ok_or_else(|| reader.error("invalid footer tag literal data"))?,
                    )
                }
                _ => return Err(reader.error("an invalid footer tag value flag")),
            };

            ordinary_tags.push(OrdinaryTag { name, value });
        }

        items.push(ItemMetadata {
            path,
            docs,
            ordinary_tags,
        });
    }

    let extension_length = reader.read_count()?;
    let extension = reader.read_slice(extension_length)?.to_vec();
    let model_hash = if reader.is_empty() {
        0
    } else {
        reader.read_u32()?
    };

    Ok(MajorFooter {
        ordinary_tag_declarations,
        items,
        extension,
        model_hash,
    })
}

fn write_docs(writer: &mut HistoryWriter, docs: &[String]) {
    writer.write_count(docs.len());
    for line in docs {
        writer.write_text(line);
    }
}

fn read_docs(reader: &mut HistoryReader<'_>) -> Result<Vec<String>, HistoryError> {
    let count = reader.read_count()?;
    let mut docs = Vec::with_capacity(count.min(reader.unread_len()));

    for _ in 0..count {
        docs.push(reader.read_text()?);
    }

    Ok(docs)
}
