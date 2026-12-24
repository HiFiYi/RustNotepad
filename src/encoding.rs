//! Text encodings and line endings.
//!
//! Documents keep their text normalized to `\n` in memory. The original line
//! ending and encoding are remembered as metadata and re-applied when saving.

use encoding_rs::{GB18030, GBK, UTF_16BE, UTF_16LE, WINDOWS_1252};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Encoding {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    Gb18030,
    Latin1,
}

impl Encoding {
    pub const ALL: [Encoding; 6] = [
        Encoding::Utf8,
        Encoding::Utf8Bom,
        Encoding::Utf16Le,
        Encoding::Utf16Be,
        Encoding::Gb18030,
        Encoding::Latin1,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Encoding::Utf8 => "UTF-8",
            Encoding::Utf8Bom => "UTF-8 BOM",
            Encoding::Utf16Le => "UTF-16 LE",
            Encoding::Utf16Be => "UTF-16 BE",
            Encoding::Gb18030 => "GB18030",
            Encoding::Latin1 => "ISO-8859-1",
        }
    }

    /// Encode normalized (`\n`) text with the chosen line ending.
    pub fn encode(self, text: &str, ending: LineEnding) -> Vec<u8> {
        let normalized = ending.apply(text);
        match self {
            Encoding::Utf8 => normalized.into_bytes(),
            Encoding::Utf8Bom => {
                let mut out = Vec::with_capacity(normalized.len() + 3);
                out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
                out.extend_from_slice(normalized.as_bytes());
                out
            }
            Encoding::Utf16Le => {
                let mut out = Vec::with_capacity(2 + normalized.len() * 2);
                out.extend_from_slice(&[0xFF, 0xFE]);
                for unit in normalized.encode_utf16() {
                    out.extend_from_slice(&unit.to_le_bytes());
                }
                out
            }
            Encoding::Utf16Be => {
                let mut out = Vec::with_capacity(2 + normalized.len() * 2);
                out.extend_from_slice(&[0xFE, 0xFF]);
                for unit in normalized.encode_utf16() {
                    out.extend_from_slice(&unit.to_be_bytes());
                }
                out
            }
            Encoding::Gb18030 => GB18030.encode(&normalized).0.into_owned(),
            Encoding::Latin1 => WINDOWS_1252.encode(&normalized).0.into_owned(),
        }
    }

    /// Decode arbitrary bytes, detecting BOMs / common encodings.
    /// Returns the decoded text (not yet newline-normalized) and the detected encoding.
    pub fn detect_and_decode(bytes: &[u8]) -> (String, Encoding) {
        if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
            let text = String::from_utf8_lossy(&bytes[3..]).into_owned();
            return (text, Encoding::Utf8Bom);
        }
        if bytes.starts_with(&[0xFF, 0xFE]) {
            let (text, _, _) = UTF_16LE.decode(&bytes[2..]);
            return (text.into_owned(), Encoding::Utf16Le);
        }
        if bytes.starts_with(&[0xFE, 0xFF]) {
            let (text, _, _) = UTF_16BE.decode(&bytes[2..]);
            return (text.into_owned(), Encoding::Utf16Be);
        }
        if let Ok(text) = std::str::from_utf8(bytes) {
            return (text.to_owned(), Encoding::Utf8);
        }
        // Not valid UTF-8: sniff using chardetng, then decode with the best candidate.
        let mut detector = chardetng::EncodingDetector::new();
        detector.feed(bytes, true);
        let guessed = detector.guess(None, true);
        if guessed == GB18030 || guessed == GBK {
            let (text, _, _) = GB18030.decode(bytes);
            return (text.into_owned(), Encoding::Gb18030);
        }
        if guessed == WINDOWS_1252 {
            let (text, _, _) = WINDOWS_1252.decode(bytes);
            return (text.into_owned(), Encoding::Latin1);
        }
        // The detector is unreliable for short, mostly-ASCII files containing CJK text.
        // GB18030 is by far the most common legacy Chinese encoding, so prefer it when it
        // decodes the bytes cleanly.
        let (text, _, had_errors) = GB18030.decode(bytes);
        if !had_errors {
            return (text.into_owned(), Encoding::Gb18030);
        }
        // Final fallback: lossy UTF-8 (never panics, visibly marks undecodable bytes).
        (String::from_utf8_lossy(bytes).into_owned(), Encoding::Utf8)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LineEnding {
    Lf,
    CrLf,
    Cr,
}

impl LineEnding {
    pub const ALL: [LineEnding; 3] = [LineEnding::Lf, LineEnding::CrLf, LineEnding::Cr];

    pub fn label(self) -> &'static str {
        match self {
            LineEnding::Lf => "LF",
            LineEnding::CrLf => "CRLF",
            LineEnding::Cr => "CR",
        }
    }

    pub fn long_label(self) -> &'static str {
        match self {
            LineEnding::Lf => "LF · Unix (\\n)",
            LineEnding::CrLf => "CRLF · Windows (\\r\\n)",
            LineEnding::Cr => "CR · Classic Mac (\\r)",
        }
    }

    pub fn apply(self, normalized: &str) -> String {
        match self {
            LineEnding::Lf => normalized.to_owned(),
            LineEnding::CrLf => normalized.replace('\n', "\r\n"),
            LineEnding::Cr => normalized.replace('\n', "\r"),
        }
    }

    /// Detect the dominant line ending and return normalized text.
    pub fn detect_and_normalize(text: &str) -> (String, LineEnding) {
        let crlf = text.matches("\r\n").count();
        let without_crlf = text.replace("\r\n", "");
        let lf = without_crlf.matches('\n').count();
        let cr = without_crlf.matches('\r').count();
        let ending = if crlf >= lf && crlf >= cr && crlf > 0 {
            LineEnding::CrLf
        } else if cr > lf && cr > 0 {
            LineEnding::Cr
        } else {
            LineEnding::Lf
        };
        let normalized = if crlf > 0 || cr > 0 {
            text.replace("\r\n", "\n").replace('\r', "\n")
        } else {
            text.to_owned()
        };
        (normalized, ending)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_encodings() {
        for enc in Encoding::ALL {
            // ISO-8859-1 cannot represent CJK, so give it sample text it can encode losslessly.
            let text = if enc == Encoding::Latin1 {
                "café résumé\nsecond line\n"
            } else {
                "你好，RustNotepad!\nsecond line\n"
            };
            for ending in LineEnding::ALL {
                let bytes = enc.encode(text, ending);
                let (decoded, detected) = Encoding::detect_and_decode(&bytes);
                let (normalized, le) = LineEnding::detect_and_normalize(&decoded);
                assert_eq!(detected, enc, "encoding mismatch for {enc:?}");
                assert_eq!(le, ending, "line ending mismatch for {enc:?}/{ending:?}");
                assert_eq!(normalized, text);
            }
        }
    }
}
