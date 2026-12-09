//! `RigLayerSemantics`: what kind of layer a layer is, when its package does not say.

use unicode_normalization::UnicodeNormalization;

/// The kinds of layer the Mac knows (`descriptors`' keys).
const KNOWN: [&str; 54] = [
    "accent-music-notes", "accent-question", "accent-sleep", "accent-sparkle", "accent-blush", "back-hair", "bottomwear", "legwear", "footwear",
    "collar-back", "neck", "collar-front", "topwear", "handwear", "arm-variant", "arm-variant-hand", "earwear", "neckwear", "eyewear", "wings",
    "tail", "objects", "ears", "face",
    "facedetail", "lovestruck-face-effect", "maniac-eye-shadow", "maniac-mouth-shadow", "headwear", "mouth-close", "mouth-open", "mouth-wide",
    "mouth-round", "mouth-narrow", "mouth-cry", "mouth-maniac", "mouth-silly", "lovestruck-drool", "nose", "eyewhite", "eyebrow", "irides",
    "lovestruck-heart", "eyelash", "eye-close", "eye-close2", "eye-dizzy", "eye-squeeze", "eye-cry", "eye-silly-white", "iris-silly",
    "front-hair", "anger-mark", "speechless-sweat",
];

const ALIASES: [(&str, &str); 23] = [
    ("hair", "front-hair"), ("hairf", "front-hair"), ("hairb", "back-hair"), ("eyes", "eyelash"), ("eyer", "eyelash-r"), ("eyel", "eyelash-l"),
    ("browr", "eyebrow-r"), ("browl", "eyebrow-l"), ("earr", "ears-r"), ("earl", "ears-l"), ("eyebg", "eyewhite"), ("eyeclose", "eye-close"),
    ("eyeclose2", "eye-close2"), ("necklace", "neckwear"), ("pendant", "neckwear"), ("amulet", "neckwear"), ("glasses", "eyewear"),
    ("goggles", "eyewear"), ("earrings", "earwear"), ("ear-ornament", "earwear"), ("hairclip", "headwear"), ("hairpin", "headwear"),
    ("hair-ornament", "headwear"),
];

const BODY: [&str; 12] = ["neck", "neckwear", "topwear", "bottomwear", "legwear", "footwear", "handwear", "arm-variant", "collar-front", "collar-back", "wings", "tail"];

/// ECMAScript's whitespace (`whitespace`).
fn space(c: char) -> bool {
    matches!(c, '\u{9}'..='\u{D}' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}')
}

/// `canonicalName`: compatibility-composed, trimmed, lower case, a trailing "copy" (or "のコピー",
/// with its number) dropped, runs of space and `_` one `-`.
pub(crate) fn canonical(value: &str) -> String {
    let name = value.nfkc().collect::<String>().trim_matches(space).to_lowercase();
    let mut name = name.as_str();
    // `[ws]*(?:のコピー|copy)(?:[ws]*[0-9]+)?$`
    let digits = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let before = digits.trim_end_matches(space);
    for stem in [name, if digits.len() < name.len() { before } else { name }] {
        if let Some(head) = stem.strip_suffix("のコピー").or_else(|| stem.strip_suffix("copy")) {
            name = head.trim_end_matches(space);
            break;
        }
    }
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        let c = if space(c) || c == '_' { '-' } else { c };
        if !(c == '-' && out.ends_with('-')) {
            out.push(c);
        }
    }
    out
}

/// `parts`: a name and its trailing `-2`, `-l`, `-right`… run.
pub(crate) fn parts(name: &str) -> (&str, &str) {
    let mut base = name;
    while let Some((head, last)) = base.rsplit_once('-') {
        if !(matches!(last, "l" | "r" | "left" | "right" | "top" | "bottom") || (!last.is_empty() && last.bytes().all(|b| b.is_ascii_digit()))) {
            break;
        }
        base = head;
    }
    (base, &name[base.len()..])
}

/// `normalizedName`.
fn normalized(value: &str) -> String {
    let mut name = canonical(value);
    if name == "eyelash-c" {
        name = "eye-close".into();
    }
    if name == "mouth-c" {
        name = "mouth-close".into();
    }
    let numbered = name.strip_prefix("mouth").map(|rest| rest.strip_prefix('-').unwrap_or(rest)).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    if name == "mouth" || numbered {
        name = "mouth-open".into();
    }
    if name == "レイヤー-1" {
        name = "facedetail".into();
    }
    let (base, suffix) = parts(&name);
    let base = ALIASES.iter().find(|(from, _)| *from == base).map_or(base, |(_, to)| to);
    format!("{base}{suffix}")
}

/// `resolved`: a layer the package calls `unknown` is what its name says, if its name says one of
/// the kinds; its group follows from its kind (the body's, the head's, or as the package says).
pub(crate) fn resolved(name: &str, role: &str, group: Option<&str>) -> (String, Option<String>) {
    let role = if role == "unknown" {
        let name = normalized(name);
        let base = parts(&name).0;
        if KNOWN.contains(&base) { base.to_owned() } else { role.to_owned() }
    } else {
        role.to_owned()
    };
    let group = if BODY.contains(&role.as_str()) {
        Some("body".to_owned())
    } else if role == "objects" || !KNOWN.contains(&role.as_str()) {
        group.map(str::to_owned)
    } else {
        Some("head".to_owned())
    };
    (role, group)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layer_called_unknown_is_what_its_name_says() {
        assert_eq!(resolved("neckwear", "unknown", Some("body")), ("neckwear".into(), Some("body".into())));
        assert_eq!(resolved("Necklace Copy 2", "unknown", None), ("neckwear".into(), Some("body".into())));
        assert_eq!(resolved("hairpin_L", "unknown", Some("head")), ("headwear".into(), Some("head".into())));
        assert_eq!(resolved("hair_pin", "unknown", Some("head")), ("unknown".into(), Some("head".into())));
        assert_eq!(resolved("eyelash-c", "unknown", None), ("eye-close".into(), Some("head".into())));
        assert_eq!(resolved("ＥＹＥＳ のコピー", "unknown", None), ("eyelash".into(), Some("head".into())));
        assert_eq!(resolved("mouth3", "unknown", None), ("mouth-open".into(), Some("head".into())));
        assert_eq!(resolved("ribbon", "unknown", Some("head")), ("unknown".into(), Some("head".into())));
        // Its group follows its kind, whatever the package says.
        assert_eq!(resolved("x", "topwear", Some("head")), ("topwear".into(), Some("body".into())));
        assert_eq!(resolved("x", "objects", Some("head")), ("objects".into(), Some("head".into())));
        assert_eq!(parts("eyelash-l-2"), ("eyelash", "-l-2"));
        assert_eq!(parts("a--l"), ("a-", "-l"));
    }
}
