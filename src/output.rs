//! Output modes and soft token-budget enforcement.

use crate::error::{AppError, EXIT_BUDGET};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Summary,
    Json,
    Raw,
}

impl Format {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "summary" => Some(Self::Summary),
            "json" => Some(Self::Json),
            "raw" => Some(Self::Raw),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Summary => "summary",
            Self::Json => "json",
            Self::Raw => "raw",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Options {
    pub format: Format,
    pub max_tokens: Option<usize>,
    pub tokenizer: String,
    pub quiet: bool,
    pub verbose: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct BudgetReport {
    pub estimated_tokens: usize,
    pub method: &'static str,
}

/// Conservative deterministic estimate. It is deliberately documented as an
/// estimate: Unicode scalar count / 4 is not a model-specific token count.
pub fn estimate_tokens(text: &str) -> BudgetReport {
    let chars = text.chars().count();
    BudgetReport {
        estimated_tokens: chars.div_ceil(4),
        method: "estimate:ceil(unicode-scalars/4); not a model tokenizer",
    }
}

impl Options {
    pub fn render(
        &self,
        value: &Value,
        summary: &str,
        raw: Option<&[u8]>,
        raw_is_text: bool,
    ) -> Result<Vec<u8>, AppError> {
        let bytes = match self.format {
            Format::Json => {
                let mut envelope = serde_json::Map::new();
                envelope.insert("ok".into(), Value::Bool(true));
                envelope.insert("formatVersion".into(), Value::from(1u64));
                match value {
                    Value::Object(map) => {
                        for (k, v) in map {
                            envelope.insert(k.clone(), v.clone());
                        }
                    }
                    other => {
                        envelope.insert("result".into(), other.clone());
                    }
                }
                let mut text =
                    serde_json::to_string_pretty(&Value::Object(envelope)).map_err(|e| {
                        AppError::internal(format!("Could not serialise JSON output: {e}"))
                    })?;
                text.push('\n');
                text.into_bytes()
            }
            Format::Summary => {
                let mut text = summary.to_string();
                if !text.ends_with('\n') {
                    text.push('\n');
                }
                text.into_bytes()
            }
            Format::Raw => match raw {
                Some(bytes) => {
                    let mut out = bytes.to_vec();
                    if raw_is_text && !out.ends_with(b"\n") {
                        out.push(b'\n');
                    }
                    out
                }
                None => {
                    let mut text = serde_json::to_string_pretty(value).map_err(|e| {
                        AppError::internal(format!("Could not serialise raw output: {e}"))
                    })?;
                    text.push('\n');
                    text.into_bytes()
                }
            },
        };

        if let Some(limit) = self.max_tokens {
            let check = if self.format == Format::Raw {
                // Raw bytes are counted as text when valid UTF-8; otherwise the
                // conservative byte/4 estimate is used.
                std::str::from_utf8(&bytes)
                    .map(estimate_tokens)
                    .unwrap_or(BudgetReport {
                        estimated_tokens: bytes.len().div_ceil(4),
                        method: "estimate:ceil(bytes/4); not a model tokenizer",
                    })
            } else {
                let text = String::from_utf8_lossy(&bytes);
                estimate_tokens(&text)
            };
            if check.estimated_tokens > limit {
                return Err(AppError::new(
                    EXIT_BUDGET,
                    "token_budget_exceeded",
                    format!(
                        "Output is estimated at {} tokens, exceeding --max-tokens {limit}. Nothing was truncated or partially written.",
                        check.estimated_tokens
                    ),
                )
                .with_suggestion(
                    "Request a narrower section (for example schema extract --at ...), or raise --max-tokens. Exact technical material is never silently truncated.",
                )
                .with_details(serde_json::json!({
                    "estimatedTokens": check.estimated_tokens,
                    "maxTokens": limit,
                    "countingMethod": check.method,
                    "tokenizer": self.tokenizer,
                    "format": self.format.as_str(),
                })));
            }
        }
        Ok(bytes)
    }
}

/// Render, applying the budget before writing anything, then emit.
pub fn print_rendered(args: PrintArgs<'_>) -> Result<(), AppError> {
    let bytes = args
        .options
        .render(args.value, args.summary, args.raw, true)?;
    use std::io::Write;
    let stdout = std::io::stdout();
    let mut lock = stdout.lock();
    lock.write_all(&bytes)
        .map_err(|e| AppError::internal(format!("Could not write stdout: {e}")))?;
    Ok(())
}

pub struct PrintArgs<'a> {
    pub options: &'a Options,
    pub value: &'a Value,
    pub summary: &'a str,
    pub raw: Option<&'a [u8]>,
}

pub fn json_true() -> Value {
    Value::Bool(true)
}
