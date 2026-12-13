//! What a piece worn or held is worn on (`layerMount.ts`, docs/format.md §5.3.7): a piece an editor
//! added says so, and follows that frame by frame instead of taking a turn key of its own role,
//! whose keys were fitted on other pieces and would pull it apart.

use crate::package::Layer;

/// A part of her body a piece is worn on: the roles of the layers it is, in order, and its side.
const BODY: [(&str, &[&str], Option<&str>); 14] = [
    ("front-hair", &["front-hair"], None),
    ("back-hair", &["back-hair"], None),
    ("face", &["face"], None),
    ("ears@l", &["ears"], Some("L")),
    ("ears@r", &["ears"], Some("R")),
    ("neck", &["neck"], None),
    ("torso", &["topwear"], None),
    ("waist", &["bottomwear", "topwear"], None),
    ("handwear@l", &["handwear"], Some("L")),
    ("handwear@r", &["handwear"], Some("R")),
    ("legwear@l", &["legwear"], Some("L")),
    ("legwear@r", &["legwear"], Some("R")),
    ("footwear@l", &["footwear"], Some("L")),
    ("footwear@r", &["footwear"], Some("R")),
];

/// The classes a piece id may be of (docs/format.md §5.14.1): what is worn or held, and skin taken
/// out of a garment.
const PIECE_CLASSES: [&str; 11] =
    ["headwear", "eyewear", "earwear", "neckwear", "topwear", "bottomwear", "handwear", "legwear", "footwear", "objects", "skin"];

/// `isPieceId`: a piece id (`class:slug`, docs/edit-record.md §2) or a coarse class.
pub fn is_piece_id(value: &str) -> bool {
    let Some((kind, slug)) = value.split_once(':') else { return PIECE_CLASSES.contains(&value) };
    if !PIECE_CLASSES.contains(&kind) {
        return false;
    }
    let slug = slug.strip_suffix("@l").or_else(|| slug.strip_suffix("@r")).unwrap_or(slug);
    let segments: Vec<&str> = slug.split('-').collect();
    let last = segments.last().copied().unwrap_or("");
    slug.encode_utf16().count() <= 32
        && segments.iter().all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
        && !(last.bytes().all(|b| b.is_ascii_digit()) || ["l", "r", "left", "right", "top", "bottom", "lining", "copy"].contains(&last))
}

/// What a layer is worn on, as it says.
#[derive(Debug, Clone, PartialEq)]
pub struct Mount {
    pub name: String,
    /// A part of her body: the roles of the layers it is, in order (a waist: her skirt, else her
    /// top). None for a piece.
    pub roles: Option<&'static [&'static str]>,
    side: Option<&'static str>,
}

impl Mount {
    /// `holds`: whether a layer of the package named `name` (a half or piece the player draws it
    /// as goes by its package layer's name) is one it is worn on.
    pub fn holds(&self, name: &str, role: &str, side: Option<&str>) -> bool {
        match self.roles {
            Some(roles) => roles.contains(&role) && (self.side.is_none() || side.is_none_or(str::is_empty) || side == self.side),
            None => {
                name == self.name
                    || name.strip_prefix(self.name.as_str()).is_some_and(|rest| rest.starts_with('.'))
                    || (!self.name.contains(':') && role == self.name)
            }
        }
    }
}

/// `layerMount`: what `layer` is worn on, where it says one the player reads, on a piece it carries
/// rigid. Any other value, or a layer of another kind, has none: it plays as its role says.
pub fn of(layer: &Layer) -> Option<Mount> {
    let name = layer.mount.as_deref()?;
    if !crate::attach::rigid(layer) {
        return None;
    }
    if let Some(&(_, roles, side)) = BODY.iter().find(|(n, _, _)| *n == name) {
        return Some(Mount { name: name.to_owned(), roles: Some(roles), side });
    }
    is_piece_id(name).then(|| Mount { name: name.to_owned(), roles: None, side: None })
}

/// The name of the package's layer `index` is drawn for (`packageLayerOf`): a half of a pair goes
/// by the layer it was cut in two from, a piece cut out of a layer by that layer.
pub fn package_name(layers: &[Layer], index: usize) -> &str {
    let layer = &layers[index];
    if let Some((name, _, _)) = &layer.halved {
        return name;
    }
    if let Some(host) = layer.cut.as_ref().and_then(|c| layers.iter().position(|l| l.name == c.from)).filter(|&h| h != index) {
        return package_name(layers, host);
    }
    &layer.name
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    /// What `layerMount.ts` reads on each layer and which layers each holds, from the reference
    /// (`fixtures/figure-oracle.json`, `mount`).
    #[test]
    fn a_piece_is_worn_on_what_the_reference_says() {
        let oracle = crate::tests_support::figure_oracle();
        let m = &oracle["mount"];
        for p in m["pieces"].as_array().unwrap() {
            assert_eq!(super::is_piece_id(p[0].as_str().unwrap()), p[1].as_bool().unwrap(), "{p}");
        }
        let hosts = m["hosts"].as_array().unwrap();
        for case in m["reads"].as_array().unwrap() {
            let mut layer = json!({ "name": "piece", "x": 0, "y": 0, "w": 1, "h": 1, "atlas": { "x": 0, "y": 0, "w": 0, "h": 0 } });
            for (k, v) in case["layer"].as_object().unwrap() {
                layer[k] = v.clone();
            }
            let layer: crate::package::Layer = serde_json::from_value(layer).unwrap();
            let got = super::of(&layer);
            let want = &case["mount"];
            assert_eq!(got.is_some(), !want.is_null(), "{case}");
            let Some(got) = got else { continue };
            assert_eq!(got.name, want["name"].as_str().unwrap(), "{case}");
            assert_eq!(got.roles.map(|r| r.iter().map(|s| Value::from(*s)).collect::<Vec<_>>()), want["roles"].as_array().cloned(), "{case}");
            for (h, held) in hosts.iter().zip(want["holds"].as_array().unwrap()) {
                assert_eq!(got.holds(h["name"].as_str().unwrap(), h["role"].as_str().unwrap(), h["side"].as_str()), held.as_bool().unwrap(), "{case} {h}");
            }
        }
    }

    /// `layerMount.test.ts` "a piece of every class of version 9 may be mounted on": glasses and a
    /// glove are in the reference's cases above; skin is not, so it is spelt out here, alone and
    /// with a slug.
    #[test]
    fn skin_taken_out_of_a_garment_is_a_piece_too() {
        let of = |mount: &str| super::of(&serde_json::from_value(json!({ "name": "piece", "role": "objects", "x": 0, "y": 0, "w": 1, "h": 1, "atlas": { "x": 0, "y": 0, "w": 0, "h": 0 }, "mount": mount })).unwrap());
        for mount in ["eyewear:glasses", "eyewear", "skin", "skin:neckline", "handwear", "handwear:glove@l"] {
            assert!(super::is_piece_id(mount), "{mount}");
            let got = of(mount).unwrap_or_else(|| panic!("{mount}"));
            assert_eq!((got.name.as_str(), got.roles), (mount, None), "{mount}");
        }
        let skin = of("skin").unwrap();
        assert!(skin.holds("skin", "topwear", None) && skin.holds("neck-patch", "skin", None));
        assert!(!skin.holds("skin:neckline", "topwear", None));
        let neckline = of("skin:neckline").unwrap();
        assert!(neckline.holds("skin:neckline", "skin", None) && neckline.holds("skin:neckline.edge", "skin", None));
        assert!(!neckline.holds("skin", "skin", None) && !neckline.holds("skin:necklines", "skin", None));
        assert!(of("eyewear:glasses").unwrap().holds("eyewear:glasses.lens", "eyewear", None));
        for mount in ["hair:lock", "skin:neck-2", "Eyewear:glasses", "Skin", "skins", "skin:"] {
            assert!(!super::is_piece_id(mount), "{mount}");
            assert!(of(mount).is_none(), "{mount}");
        }
    }
}
