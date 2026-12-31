use std::collections::HashMap;
use std::io::Read;

use flate2::read::GzDecoder;
use serde_json::{Map, Value};

const MAX_DOCUMENT_BYTES: u64 = 8 * 1024 * 1024;
const MAX_LAYERS: usize = 400;
const MAX_NESTING: usize = 12;
const MAX_TIMELINE_FRAMES: f64 = 65_536.0;
const DEFAULT_FRAME_RATE: f64 = 60.0;
const EXTERNAL_ASSET_KEYS: [&str; 2] = ["p", "u"];

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct LottieRejected(pub String);

fn rejected(reason: impl Into<String>) -> LottieRejected {
    LottieRejected(reason.into())
}

#[derive(Debug)]
pub struct Document {
    pub text: String,
    pub frame_rate: f64,
    pub frame_count: usize,
}

pub fn read(compressed: &[u8]) -> Result<Document, LottieRejected> {
    let text = decompress(compressed)?;
    let document: Value = serde_json::from_str(&text)
        .map_err(|error| rejected(format!("not valid JSON: {error}")))?;
    let object = document
        .as_object()
        .ok_or_else(|| rejected("not a Lottie document"))?;
    let layers = object
        .get("layers")
        .and_then(Value::as_array)
        .ok_or_else(|| rejected("not a Lottie document"))?;
    check_layer_budget(layers, &precompositions(object)?)?;
    let (frame_rate, frame_count) = timeline(object)?;
    Ok(Document {
        text,
        frame_rate,
        frame_count,
    })
}

fn decompress(compressed: &[u8]) -> Result<String, LottieRejected> {
    let mut data = Vec::new();
    GzDecoder::new(compressed)
        .take(MAX_DOCUMENT_BYTES + 1)
        .read_to_end(&mut data)
        .map_err(|error| rejected(format!("not a readable gzip stream: {error}")))?;
    if data.len() as u64 > MAX_DOCUMENT_BYTES {
        return Err(rejected(format!(
            "decompresses past {MAX_DOCUMENT_BYTES} bytes"
        )));
    }
    String::from_utf8(data).map_err(|_| rejected("document is not UTF-8"))
}

fn precompositions(
    document: &Map<String, Value>,
) -> Result<HashMap<&str, &Vec<Value>>, LottieRejected> {
    let assets = match document.get("assets") {
        None => return Ok(HashMap::new()),
        Some(assets) => assets
            .as_array()
            .ok_or_else(|| rejected("assets are not a list"))?,
    };
    let mut found = HashMap::new();
    for asset in assets {
        let asset = asset
            .as_object()
            .ok_or_else(|| rejected("malformed asset"))?;
        if EXTERNAL_ASSET_KEYS
            .iter()
            .any(|key| asset.contains_key(*key))
        {
            return Err(rejected("embeds image or external assets"));
        }
        if let (Some(id), Some(layers)) = (
            asset.get("id").and_then(Value::as_str),
            asset.get("layers").and_then(Value::as_array),
        ) {
            found.insert(id, layers);
        }
    }
    Ok(found)
}

fn check_layer_budget(
    root: &[Value],
    precompositions: &HashMap<&str, &Vec<Value>>,
) -> Result<(), LottieRejected> {
    let mut pending: Vec<(&[Value], usize)> = vec![(root, 0)];
    let mut instantiated = 0;
    while let Some((layers, depth)) = pending.pop() {
        if depth > MAX_NESTING {
            return Err(rejected(format!(
                "precompositions nest deeper than {MAX_NESTING}"
            )));
        }
        for layer in layers {
            instantiated += 1;
            if instantiated > MAX_LAYERS {
                return Err(rejected(format!("more than {MAX_LAYERS} layers")));
            }
            let nested = layer
                .get("refId")
                .and_then(Value::as_str)
                .and_then(|reference| precompositions.get(reference));
            if let Some(nested) = nested {
                pending.push((nested.as_slice(), depth + 1));
            }
        }
    }
    Ok(())
}

fn number(
    document: &Map<String, Value>,
    key: &str,
    default: Option<f64>,
) -> Result<f64, LottieRejected> {
    let value = match document.get(key) {
        Some(value) => value
            .as_f64()
            .ok_or_else(|| rejected(format!("{key:?} is not a number")))?,
        None => default.ok_or_else(|| rejected(format!("{key:?} is not a number")))?,
    };
    if value.is_finite() {
        Ok(value)
    } else {
        Err(rejected(format!("{key:?} is not finite")))
    }
}

fn timeline(document: &Map<String, Value>) -> Result<(f64, usize), LottieRejected> {
    for dimension in ["w", "h"] {
        if number(document, dimension, None)? <= 0.0 {
            return Err(rejected(format!("{dimension:?} must be positive")));
        }
    }
    let declared = number(document, "fr", Some(DEFAULT_FRAME_RATE))?;
    let frame_rate = if declared > 0.0 {
        declared
    } else {
        DEFAULT_FRAME_RATE
    };
    let span =
        (number(document, "op", Some(frame_rate))? - number(document, "ip", Some(0.0))?).max(0.0);
    if span > MAX_TIMELINE_FRAMES {
        return Err(rejected(format!(
            "timeline is longer than {MAX_TIMELINE_FRAMES} frames"
        )));
    }
    Ok((frame_rate, span.ceil() as usize))
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use flate2::Compression;
    use flate2::write::GzEncoder;

    use super::*;

    fn gzip(text: &str) -> Vec<u8> {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(text.as_bytes()).expect("in-memory write");
        encoder.finish().expect("in-memory gzip")
    }

    #[test]
    fn reads_timeline_of_valid_document() {
        let document = read(&gzip(
            r#"{"w":512,"h":512,"fr":30,"ip":0,"op":90,"layers":[]}"#,
        ))
        .expect("valid");
        assert_eq!(document.frame_count, 90);
        assert!((document.frame_rate - 30.0).abs() < f64::EPSILON);
    }

    #[test]
    fn rejects_external_assets_and_bad_sizes() {
        assert!(
            read(&gzip(
                r#"{"w":1,"h":1,"layers":[],"assets":[{"p":"x.png"}]}"#
            ))
            .is_err()
        );
        assert!(read(&gzip(r#"{"w":0,"h":1,"layers":[]}"#)).is_err());
        assert!(read(b"not gzip").is_err());
    }
}
