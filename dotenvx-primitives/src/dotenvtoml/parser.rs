use super::*;
use serde::Deserialize;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Config {
    strict: Option<bool>,
    required: Option<bool>,
    redacted: Option<bool>,
    exec: Option<bool>,
    expand: Option<bool>,
    telemetry: Option<bool>,
    storage: Option<StorageKind>,
    env: IndexMap<String, Key>,
    files: IndexMap<String, FileRules>,
    profiles: IndexMap<String, Vec<String>>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FileRules {
    strict: Option<bool>,
    required: Option<bool>,
    storage: Option<StorageKind>,
    env: IndexMap<String, Key>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum StorageKind {
    Any,
    Encrypted,
    Plaintext,
}

fn storage_rules(kind: StorageKind) -> StorageRules {
    StorageRules {
        kind: Some(match kind {
            StorageKind::Any => ValueType::Any,
            StorageKind::Encrypted => ValueType::Encrypted,
            StorageKind::Plaintext => ValueType::Plaintext,
        }),
        ..Default::default()
    }
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Key {
    strict: Option<bool>,
    required: Option<bool>,
    optional: Option<bool>,
    #[serde(alias = "redact")]
    redacted: Option<bool>,
    exec: Option<bool>,
    expand: Option<bool>,
    storage: Option<StorageKind>,
    r#type: Option<ValueType>,
    min: Option<Number>,
    max: Option<Number>,
    r#enum: Option<Vec<Number>>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Number {
    Integer(i64),
    Text(String),
}

impl Number {
    fn text(self) -> String {
        match self {
            Self::Integer(value) => value.to_string(),
            Self::Text(value) => value,
        }
    }
}

fn bound(number: Number) -> Result<String, Error> {
    let value = number.text();
    integer(&value)
        .map(|number| number.to_string())
        .ok_or_else(|| malformed("Policy bounds must be integers"))
}

fn block(rules: FileRules) -> Result<Block, Error> {
    let mut items = IndexMap::new();
    for (name, key) in rules.env {
        let mut chars = name.bytes();
        if !chars
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
            || !chars.all(|c| c.is_ascii_alphanumeric() || c == b'_')
        {
            return Err(malformed(
                "Invalid environment variable name in Dotenv.toml",
            ));
        }
        if key.required.is_some() && key.optional.is_some() {
            return Err(malformed("Cannot combine required and optional"));
        }
        if key.r#enum.as_ref().is_some_and(Vec::is_empty) {
            return Err(malformed("Policy enum must contain at least one choice"));
        }
        if matches!(
            key.r#type,
            Some(ValueType::Any | ValueType::Encrypted | ValueType::Plaintext)
        ) {
            return Err(malformed(
                "Invalid environment variable type in Dotenv.toml",
            ));
        }
        items.insert(
            name,
            Declaration {
                strict: key.strict,
                storage: key.storage.map(storage_rules).unwrap_or_default(),
                r#type: key.r#type,
                min: key.min.map(bound).transpose()?,
                max: key.max.map(bound).transpose()?,
                r#enum: key
                    .r#enum
                    .map(|values| values.into_iter().map(Number::text).collect()),
                required: key
                    .required
                    .or_else(|| key.optional.map(|optional| !optional)),
                redacted: key.redacted,
                exec: key.exec,
                expand: key.expand,
            },
        );
    }
    Ok(Block {
        strict: rules.strict,
        required: rules.required,
        storage: rules.storage.map(storage_rules),
        items,
    })
}

pub(super) fn parse(source: &str) -> Result<Document, Error> {
    let source = source.trim_start_matches('\u{feff}');
    let config: Config = toml::from_str(source).map_err(|error: toml::de::Error| {
        let position = |offset: usize| {
            let before = &source[..offset];
            crate::SourcePosition {
                offset: before.encode_utf16().count(),
                line: before.bytes().filter(|byte| *byte == b'\n').count() + 1,
                column: before
                    .rsplit('\n')
                    .next()
                    .unwrap_or("")
                    .encode_utf16()
                    .count()
                    + 1,
            }
        };
        let mut diagnostic = malformed("Invalid Dotenv.toml syntax or settings");
        if let Some(span) = error.span() {
            let start = position(source.floor_char_boundary(span.start));
            let end = position(source.ceil_char_boundary(span.end));
            diagnostic = malformed(format!(
                "Invalid Dotenv.toml syntax or settings at line {}, column {}",
                start.line, start.column
            ));
            diagnostic.location = Some(crate::SourceLocation { start, end });
        }
        diagnostic
    })?;
    let mut doc = Document {
        required: config.required,
        redacted: config.redacted,
        exec: config.exec,
        expand: config.expand,
        telemetry: config.telemetry,
        base: block(FileRules {
            strict: config.strict,
            required: None,
            storage: config.storage,
            env: config.env,
        })?,
        ..Default::default()
    };
    for (file, rules) in config.files {
        let name = normalize(&filename(&file)?);
        if doc.blocks.insert(name, block(rules)?).is_some() {
            return Err(malformed("Duplicate normalized filename in Dotenv.toml"));
        }
    }
    for (name, files) in config.profiles {
        if name.is_empty() || name != trim(&name) {
            return Err(malformed(
                "Profile names must be nonempty and have no surrounding whitespace",
            ));
        }
        doc.profiles.insert(
            name,
            files
                .iter()
                .map(|file| filename(file))
                .collect::<Result<_, _>>()?,
        );
    }
    Ok(doc)
}
