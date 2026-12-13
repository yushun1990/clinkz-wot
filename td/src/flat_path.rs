//! Preserve field coordinates across flattened TD objects that deserialize
//! their buffered values separately. Serde custom errors carry the path
//! between those deserializers. Only the bounded path leaves TD diagnostics.
use alloc::string::{String, ToString};
use serde::de::{DeserializeOwned, Error};
use serde_json::Value;
use serde_path_to_error::Segment;

const PREFIX: &str = "TD field ";
const MAX_PATH_BYTES: usize = 2048;

pub(super) fn decode<T: DeserializeOwned, E: Error>(
    value: Value,
    field: Option<&str>,
    index: Option<usize>,
) -> Result<T, E> {
    serde_path_to_error::deserialize(value).map_err(|error| {
        let original = error.inner().to_string();
        let (nested, cause) = split_path(&original).unwrap_or_else(|| (String::new(), &original));
        let mut path = String::new();
        if let Some(part) = field {
            append(&mut path, part);
        }
        if let Some(index) = index {
            append(&mut path, &index.to_string());
        }
        for segment in error.path() {
            let added = match segment {
                Segment::Seq { index } => append(&mut path, &index.to_string()),
                Segment::Map { key } => append(&mut path, key),
                Segment::Enum { variant } => append(&mut path, variant),
                Segment::Unknown => continue,
            };
            if !added {
                return located(path, cause);
            }
        }
        for segment in nested.split('/').skip(1) {
            if !append_encoded(&mut path, segment) {
                break;
            }
        }
        located(path, cause)
    })
}

pub(super) fn missing<E: Error>(field: &str, cause: &str) -> E {
    let mut path = String::new();
    append(&mut path, field);
    located(path, cause)
}

pub(crate) fn field_path(error: &serde_json::Error) -> Option<String> {
    split_path(&error.to_string()).map(|(path, _)| path)
}

fn located<E: Error>(path: String, cause: &str) -> E {
    if path.is_empty() {
        return E::custom(cause);
    }
    E::custom(format_args!("{PREFIX}{}\n{cause}", Value::String(path)))
}

fn split_path(error: &str) -> Option<(String, &str)> {
    let (pointer, cause) = error.strip_prefix(PREFIX)?.split_once('\n')?;
    let path: String = serde_json::from_str(pointer).ok()?;
    (path.starts_with('/') && path.len() <= MAX_PATH_BYTES).then_some((path, cause))
}

fn append(path: &mut String, field: &str) -> bool {
    let field = if field.len() > crate::individual::MAX_LOCATION_BYTES {
        crate::individual::LONG_LOCATION_NAME
    } else {
        field
    };
    let bytes = field.len() + field.bytes().filter(|&c| c == b'~' || c == b'/').count();
    if path.len() + 1 + bytes > MAX_PATH_BYTES {
        return false;
    }
    path.push('/');
    for c in field.chars() {
        match c {
            '~' => path.push_str("~0"),
            '/' => path.push_str("~1"),
            _ => path.push(c),
        }
    }
    true
}

fn append_encoded(path: &mut String, segment: &str) -> bool {
    if path.len() + 1 + segment.len() > MAX_PATH_BYTES {
        return false;
    }
    path.push('/');
    path.push_str(segment);
    true
}
