use super::*;

/// Head classes are named 中文「头」 or English `head` depending on the model
/// author; both must count for head-box calibration (`优先头部`).
pub fn is_head_name(name: &str) -> bool {
    name.contains('头') || name.to_lowercase().contains("head")
}

/// Reads the label list out of the ONNX metadata, if present.
pub fn class_names(session: &Session) -> Option<Vec<String>> {
    let metadata = session.metadata().ok()?;
    const KEYS: &[&str] = &[
        "names",
        "labels",
        "class_names",
        "classes",
        "label_names",
        "categories",
        "class_labels",
    ];

    for key in KEYS {
        if let Ok(Some(value)) = metadata.custom(key) {
            if let Some(names) = parse_names(&value) {
                return Some(names);
            }
        }
    }

    None
}

/// Accepts JSON arrays, JSON objects keyed by index, Python dict literals
/// (`{0: 'person', 1: 'car'}`) and whitespace/comma separated lists.
pub(super) fn parse_names(text: &str) -> Option<Vec<String>> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }

    if trimmed.starts_with('[') {
        if let Ok(values) = serde_json::from_str::<Vec<serde_json::Value>>(trimmed) {
            let names: Vec<String> = values
                .into_iter()
                .map(|value| match value {
                    serde_json::Value::String(text) => text,
                    other => other.to_string(),
                })
                .collect();
            if !names.is_empty() {
                return Some(names);
            }
        }
        let quoted = quoted_tokens(trimmed);
        return (!quoted.is_empty()).then_some(quoted);
    }

    if trimmed.starts_with('{') {
        if let Ok(map) = serde_json::from_str::<BTreeMap<String, serde_json::Value>>(trimmed) {
            let mut names = Vec::new();
            for index in 0..map.len() {
                if let Some(value) = map.get(&index.to_string()) {
                    names.push(match value {
                        serde_json::Value::String(text) => text.clone(),
                        other => other.to_string(),
                    });
                }
            }
            if !names.is_empty() {
                return Some(names);
            }
        }
        // Python dict literal: take every quoted token in order.
        let quoted = quoted_tokens(trimmed);
        if !quoted.is_empty() {
            return Some(quoted);
        }
    }

    let split: Vec<String> = trimmed
        .split(|c: char| c == ',' || c == '\n' || c == '\r' || c == ';' || c == '\t')
        .map(|part| part.trim().to_string())
        .filter(|part| !part.is_empty())
        .collect();
    if split.len() > 1 {
        return Some(split);
    }
    None
}

fn quoted_tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    for ch in text.chars() {
        match quote {
            Some(q) => {
                if ch == q {
                    out.push(std::mem::take(&mut current));
                    quote = None;
                } else {
                    current.push(ch);
                }
            }
            None => {
                if ch == '\'' || ch == '"' {
                    quote = Some(ch);
                    current.clear();
                }
            }
        }
    }
    out.retain(|name| !name.is_empty());
    out
}
