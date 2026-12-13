//! Compatibility with v0.1's two escape conventions. Serde still owns all
//! structure and quoting. Only the spelling of control characters differs.

use serde_json::ser::{CharEscape, CompactFormatter, Formatter};
use std::io::{self, Write};

#[derive(Default)]
pub enum ReceiptFormat {
    #[default]
    Compact,
    FieldName,
    LegacyText,
}

impl Formatter for ReceiptFormat {
    fn begin_object_key<W: Write + ?Sized>(&mut self, out: &mut W, first: bool) -> io::Result<()> {
        *self = Self::FieldName;
        CompactFormatter.begin_object_key(out, first)
    }

    fn write_string_fragment<W: Write + ?Sized>(
        &mut self,
        out: &mut W,
        text: &str,
    ) -> io::Result<()> {
        if matches!(self, Self::FieldName) {
            // The receipt uses fixed ASCII struct keys. Package fields have
            // always used Serde's compact escapes, including the manifest.
            *self = match text {
                "root" | "path" | "message" | "missingEvidence" => Self::LegacyText,
                _ => Self::Compact,
            };
        }
        if !matches!(self, Self::LegacyText) {
            return CompactFormatter.write_string_fragment(out, text);
        }
        // The standard formatter leaves DEL and the C1 controls unescaped.
        for part in text.split_inclusive(char::is_control) {
            if let Some(ch) = part.chars().next_back().filter(|c| c.is_control()) {
                if let Some(prefix) = part.strip_suffix(ch) {
                    out.write_all(prefix.as_bytes())?;
                }
                write!(out, "\\u{:04x}", u32::from(ch))?;
            } else {
                out.write_all(part.as_bytes())?;
            }
        }
        Ok(())
    }

    fn write_char_escape<W: Write + ?Sized>(
        &mut self,
        out: &mut W,
        code: CharEscape,
    ) -> io::Result<()> {
        let escape = match (self, code) {
            (Self::LegacyText, CharEscape::Backspace) => CharEscape::AsciiControl(8),
            (Self::LegacyText, CharEscape::FormFeed) => CharEscape::AsciiControl(12),
            (_, other) => other,
        };
        CompactFormatter.write_char_escape(out, escape)
    }
}
