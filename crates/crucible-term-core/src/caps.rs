//! The capability-reply correction.
//!
//! rio-vt answers the terminal-identity queries from tables written for rio itself, and two
//! of those answers claim image protocols nothing is painted for: the renderer draws cells
//! only, so sixel, iTerm2 and kitty graphics data lands in the grid and is never displayed
//! (roadmap WP-5 carries kitty graphics rendering; sixel is unsupported).
//!
//! Programs that trust the claims emit the image data and show nothing. `timg` probes DA1
//! for the sixel bit, picks sixel on a `;4` match and renders into a protocol this terminal
//! drops; `chafa` and the XTGETTCAP readers fall the same way. The answers are corrected
//! here, applied at the one point every reply passes through (`session.rs`'s listener):
//!
//! - DA1 (`CSI c`): rio-vt replies `\x1b[?62;4;6;22;52c`; the `4` (sixel) is dropped.
//! - XTGETTCAP (`DCS + q … ST`): the `sixel`, `iterm2` and `TK`/`kitty` entries are answered
//!   not-found, which is what a terminal without the protocol answers.
//!
//! Both strings are built inside rio-vt (the DA1 literal in `crosswords/mod.rs`, the
//! capability table in `performer/handler.rs`), so a core bump that changes either silently
//! disables the correction. The unit tests here and `tests/conformance.rs` pin both.

use std::borrow::Cow;

/// rio-vt's DA1 reply, verbatim: VT220, sixel, selective erase, ANSI colour, OSC 52.
const DA1_RIO: &str = "\x1b[?62;4;6;22;52c";

/// The same reply without the sixel bit.
const DA1_PAINTED: &str = "\x1b[?62;6;22;52c";

/// XTGETTCAP capabilities rio-vt answers as supported that nothing is painted for.
const UNPAINTED: [&str; 4] = ["sixel", "iterm2", "tk", "kitty"];

const DCS_OPEN: &str = "\x1bP";
const DCS_CLOSE: &str = "\x1b\\";
const TCAP_YES: &str = "1+r";
const TCAP_NO: &str = "0+r";

/// Correct one reply payload on its way to the child. Anything not recognised is returned
/// borrowed, unchanged.
pub(crate) fn correct_reply(text: &str) -> Cow<'_, str> {
    if text == DA1_RIO {
        return Cow::Borrowed(DA1_PAINTED);
    }
    if text.starts_with(DCS_OPEN)
        && let Some(corrected) = correct_tcap(text)
    {
        return Cow::Owned(corrected);
    }
    Cow::Borrowed(text)
}

/// Rewrite every XTGETTCAP segment claiming an unpainted protocol to not-found. `None` when
/// no segment needed rewriting, so the caller keeps the original.
fn correct_tcap(response: &str) -> Option<String> {
    let mut out = String::with_capacity(response.len());
    let mut rest = response;
    let mut rewritten = false;
    while let Some(open) = rest.find(DCS_OPEN) {
        out.push_str(&rest[..open]);
        rest = &rest[open..];
        let Some(close) = rest[DCS_OPEN.len()..].find(DCS_CLOSE) else {
            out.push_str(rest);
            return rewritten.then_some(out);
        };
        let end = DCS_OPEN.len() + close + DCS_CLOSE.len();
        let (segment, tail) = rest.split_at(end);
        rest = tail;
        match not_found(segment) {
            Some(replacement) => {
                out.push_str(&replacement);
                rewritten = true;
            }
            None => out.push_str(segment),
        }
    }
    out.push_str(rest);
    rewritten.then_some(out)
}

/// One XTGETTCAP segment: `\x1bP<1|0>+r<name-hex>[=<value-hex>]\x1b\\`. The not-found form
/// of the segment when the named capability is one nothing is painted for, else `None`.
fn not_found(segment: &str) -> Option<String> {
    let body = segment.strip_prefix(DCS_OPEN)?.strip_suffix(DCS_CLOSE)?;
    let payload = body.strip_prefix(TCAP_YES)?;
    let name_hex = payload.split('=').next().unwrap_or(payload);
    let name = decode_hex(name_hex)?;
    UNPAINTED
        .contains(&name.to_ascii_lowercase().as_str())
        .then(|| format!("{DCS_OPEN}{TCAP_NO}{name_hex}{DCS_CLOSE}"))
}

/// Decode rio-vt's hex encoding of a capability name (upper-case, `encode_hex_string`).
fn decode_hex(hex: &str) -> Option<String> {
    let bytes = hex.as_bytes();
    if bytes.len() % 2 != 0 {
        return None;
    }
    let decoded = bytes
        .chunks(2)
        .map(|pair| {
            let text = std::str::from_utf8(pair).ok()?;
            u8::from_str_radix(text, 16).ok()
        })
        .collect::<Option<Vec<u8>>>()?;
    String::from_utf8(decoded).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn da1_drops_the_sixel_bit() {
        assert_eq!(correct_reply(DA1_RIO), DA1_PAINTED);
    }

    #[test]
    fn da1_is_matched_exactly() {
        assert!(matches!(
            correct_reply("\x1b[?62;4;6;22;52c\x00"),
            Cow::Borrowed(_)
        ));
    }

    #[test]
    fn tcap_answers_unpainted_protocols_not_found() {
        let response = concat!(
            "\x1bP1+r736978656C\x1b\\",  // sixel
            "\x1bP1+r436F=323536\x1b\\", // Co=256
            "\x1bP1+r544B\x1b\\",        // TK (kitty)
        );
        assert_eq!(
            correct_reply(response),
            concat!(
                "\x1bP0+r736978656C\x1b\\",
                "\x1bP1+r436F=323536\x1b\\",
                "\x1bP0+r544B\x1b\\",
            )
        );
    }

    #[test]
    fn tcap_name_case_does_not_matter() {
        // "iTerm2" is 69 54 65 72 6D 32; rio-vt answers the lower-case key, a program may
        // ask either way.
        assert_eq!(
            correct_reply("\x1bP1+r695465726D32\x1b\\"),
            "\x1bP0+r695465726D32\x1b\\"
        );
    }

    #[test]
    fn other_dcs_replies_pass_through() {
        // XTVERSION is a DCS reply too, and is not a capability answer.
        assert!(matches!(
            correct_reply("\x1bP>|Rio 0.5.29\x1b\\"),
            Cow::Borrowed(_)
        ));
        assert!(matches!(
            correct_reply("\x1bP0+r736978656C\x1b\\"),
            Cow::Borrowed(_)
        ));
        assert!(matches!(correct_reply(""), Cow::Borrowed(_)));
    }

    #[test]
    fn decode_hex_round_trips() {
        assert_eq!(decode_hex("736978656C").as_deref(), Some("sixel"));
        assert_eq!(decode_hex("736"), None, "odd length");
        assert_eq!(decode_hex("zz"), None, "not hex");
        assert_eq!(decode_hex("C3A9"), Some("é".into()), "utf-8 name");
    }
}
