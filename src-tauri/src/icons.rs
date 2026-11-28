//! **Iconify icons picked by the person** (the icon picker). Those the app writes literally are
//! bundled in the frontend (`scripts/bundle-icons.mjs`); these are requested from the Iconify API
//! (`api.iconify.design`, through `ExternalFetcher`: the web view does not go out to the internet).
//!
//! - The catalog (collections and the names in each one) is saved in `app_cache_dir/iconos/` and
//!   refreshed every week: it can be deleted.
//! - The data of the icons seen in the picker, in memory.
//! - The **chosen** ones (those saved in something: a tag…), in
//!   `app_data_dir/iconos/elegidos.json`, so that they show without network.
//!
//! The body of an icon is SVG that the frontend inserts as is: one that brings scripts, handlers,
//! `foreignObject` or outside links is rejected.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::sources::ExternalFetcher;
use crate::store::blobs::write_atomic;

const API: &str = "https://api.iconify.design";
const MAX_JSON: usize = 8 * 1024 * 1024;
/// Icons per request (the URL carries all the names).
const PER_REQUEST: usize = 120;
/// How long the saved catalog lasts.
const REFRESH_AFTER: Duration = Duration::from_secs(7 * 24 * 3600);
/// Results of a search (the API cap).
const MAX_SEARCH_RESULTS: usize = 999;

/// What is needed to paint an icon: the inside of the `<svg>` and its `viewBox`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct IconData {
    pub body: String,
    pub vb: String,
}

/// An Iconify collection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct IconCollection {
    #[serde(alias = "prefijo")]
    pub prefix: String,
    #[serde(alias = "nombre")]
    pub name: String,
    pub total: u32,
    #[serde(alias = "categoria")]
    pub category: String,
}

fn network_error(detail: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::Network).with("detail", detail)
}

fn invalid(reason: &str) -> AppError {
    AppError::new(ErrorCode::InvalidInput).with("reason", reason)
}

/// A `prefix:name` id with what Iconify allows (lowercase, digits and dashes): nothing else ever
/// reaches the URL.
fn split_id(id: &str) -> Option<(&str, &str)> {
    let (p, n) = id.split_once(':')?;
    let ok = |s: &str| {
        !s.is_empty()
            && s.len() <= 64
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    };
    (ok(p) && ok(n)).then_some((p, n))
}

/// Is it an Iconify id that can be saved?
pub fn valid_id(id: &str) -> bool {
    split_id(id).is_some()
}

fn cache() -> &'static Mutex<HashMap<String, IconData>> {
    static C: OnceLock<Mutex<HashMap<String, IconData>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

fn search_cache() -> &'static Mutex<HashMap<String, Vec<String>>> {
    static C: OnceLock<Mutex<HashMap<String, Vec<String>>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

fn cache_dir(cache: &Path) -> PathBuf {
    cache.join("iconos")
}

fn chosen_file(data: &Path) -> PathBuf {
    crate::data_folders::entry(data, crate::data_folders::ICONS, "chosen.json")
}

pub(crate) fn read_chosen(data: &Path) -> BTreeMap<String, IconData> {
    std::fs::read(chosen_file(data))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// A JSON saved in the cache, if it has not expired.
fn from_cache<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    let m = std::fs::metadata(path).ok()?;
    let age = SystemTime::now()
        .duration_since(m.modified().ok()?)
        .unwrap_or_default();
    if age > REFRESH_AFTER {
        return None;
    }
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

fn to_cache<T: Serialize>(path: &Path, v: &T) {
    if let Ok(b) = serde_json::to_vec(v) {
        if let Some(d) = path.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        // It is cache: if it cannot be written, it is requested again another day.
        let _ = write_atomic(path, &b);
    }
}

async fn json(external: &ExternalFetcher, url: &str) -> AppResult<serde_json::Value> {
    let b = external.download(url, MAX_JSON).await?;
    serde_json::from_slice(&b).map_err(network_error)
}

/// All the collections, by category and name.
pub async fn collections(
    external: &ExternalFetcher,
    cache: &Path,
) -> AppResult<Vec<IconCollection>> {
    let path = cache_dir(cache).join("colecciones.json");
    if let Some(v) = from_cache(&path) {
        return Ok(v);
    }
    let v = json(external, &format!("{API}/collections")).await?;
    let mut out: Vec<IconCollection> = v
        .as_object()
        .map(|o| {
            o.iter()
                .filter(|(p, _)| split_id(&format!("{p}:x")).is_some())
                .filter(|(_, c)| !c.get("hidden").and_then(|h| h.as_bool()).unwrap_or(false))
                .map(|(p, c)| IconCollection {
                    prefix: p.clone(),
                    name: c
                        .get("name")
                        .and_then(|x| x.as_str())
                        .unwrap_or(p)
                        .to_string(),
                    total: c.get("total").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
                    category: c
                        .get("category")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string(),
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| {
        a.category
            .cmp(&b.category)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    to_cache(&path, &out);
    Ok(out)
}

/// The names of a collection (without the hidden ones), in order.
pub async fn names(
    external: &ExternalFetcher,
    cache: &Path,
    prefix: &str,
) -> AppResult<Vec<String>> {
    if split_id(&format!("{prefix}:x")).is_none() {
        return Err(invalid("icon"));
    }
    let path = cache_dir(cache).join(format!("{prefix}.json"));
    if let Some(v) = from_cache(&path) {
        return Ok(v);
    }
    let v = json(external, &format!("{API}/collection?prefix={prefix}")).await?;
    let mut set = BTreeSet::new();
    let mut insert = |x: &serde_json::Value| {
        for n in x.as_array().into_iter().flatten() {
            if let Some(s) = n.as_str() {
                set.insert(s.to_string());
            }
        }
    };
    if let Some(u) = v.get("uncategorized") {
        insert(u);
    }
    if let Some(c) = v.get("categories").and_then(|c| c.as_object()) {
        for x in c.values() {
            insert(x);
        }
    }
    let out: Vec<String> = set.into_iter().collect();
    to_cache(&path, &out);
    Ok(out)
}

/// Searches by name in all collections.
pub async fn search(external: &ExternalFetcher, text: &str) -> AppResult<Vec<String>> {
    let q: String = text
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '-' || *c == ' ')
        .take(40)
        .collect();
    if q.trim().is_empty() {
        return Ok(Vec::new());
    }
    if let Ok(c) = search_cache().lock() {
        if let Some(v) = c.get(&q) {
            return Ok(v.clone());
        }
    }
    let url = format!(
        "{API}/search?query={}&limit={MAX_SEARCH_RESULTS}",
        q.replace(' ', "%20")
    );
    let v = json(external, &url).await?;
    let out: Vec<String> = v
        .get("icons")
        .and_then(|x| x.as_array())
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str())
        .filter(|id| split_id(id).is_some())
        .map(String::from)
        .collect();
    if let Ok(mut c) = search_cache().lock() {
        c.insert(q, out.clone());
    }
    Ok(out)
}

/// What is seen of an icon: its own or that of its parent (an alias), with the rotations and flips
/// of the alias.
#[derive(Default, Clone)]
struct RawIcon {
    body: String,
    left: f64,
    top: f64,
    width: f64,
    height: f64,
    rotate: u8,
    h_flip: bool,
    v_flip: bool,
}

fn num(v: &serde_json::Value, k: &str) -> Option<f64> {
    v.get(k).and_then(|x| x.as_f64())
}

fn resolve(collection_data: &serde_json::Value, name: &str) -> Option<RawIcon> {
    let w = num(collection_data, "width").unwrap_or(16.0);
    let h = num(collection_data, "height").unwrap_or(16.0);
    let icons = collection_data.get("icons")?;
    let alias = collection_data.get("aliases");
    let mut chain = Vec::new();
    let mut current = name.to_string();
    // An alias points to another one (or to another alias): at most a few hops.
    for _ in 0..6 {
        if let Some(i) = icons.get(&current) {
            let mut c = RawIcon {
                body: i.get("body")?.as_str()?.to_string(),
                left: num(i, "left").unwrap_or(0.0),
                top: num(i, "top").unwrap_or(0.0),
                width: num(i, "width").unwrap_or(w),
                height: num(i, "height").unwrap_or(h),
                rotate: num(i, "rotate").unwrap_or(0.0) as u8 % 4,
                h_flip: i.get("hFlip").and_then(|x| x.as_bool()).unwrap_or(false),
                v_flip: i.get("vFlip").and_then(|x| x.as_bool()).unwrap_or(false),
            };
            for a in chain.iter().rev() {
                let a: &serde_json::Value = a;
                c.left = num(a, "left").unwrap_or(c.left);
                c.top = num(a, "top").unwrap_or(c.top);
                c.width = num(a, "width").unwrap_or(c.width);
                c.height = num(a, "height").unwrap_or(c.height);
                c.rotate = (c.rotate + num(a, "rotate").unwrap_or(0.0) as u8) % 4;
                c.h_flip ^= a.get("hFlip").and_then(|x| x.as_bool()).unwrap_or(false);
                c.v_flip ^= a.get("vFlip").and_then(|x| x.as_bool()).unwrap_or(false);
            }
            return Some(c);
        }
        let a = alias?.get(&current)?;
        current = a.get("parent")?.as_str()?.to_string();
        chain.push(a.clone());
    }
    None
}

fn n(x: f64) -> String {
    let s = format!("{x:.3}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Like `iconToSVG` of `@iconify/utils`: flips and rotations go in a `<g>`.
fn to_svg(c: &RawIcon) -> IconData {
    let (mut l, mut t, mut w, mut h) = (c.left, c.top, c.width, c.height);
    let mut transforms = Vec::new();
    if c.h_flip {
        transforms.push(format!("translate({} {}) scale(-1 1)", n(w + 2.0 * l), 0));
    }
    if c.v_flip {
        transforms.push(format!("translate({} {}) scale(1 -1)", 0, n(h + 2.0 * t)));
    }
    match c.rotate {
        1 => {
            transforms.insert(
                0,
                format!("rotate(90 {} {})", n(h / 2.0 + t), n(h / 2.0 + t)),
            );
        }
        2 => {
            transforms.insert(
                0,
                format!("rotate(180 {} {})", n(w / 2.0 + l), n(h / 2.0 + t)),
            );
        }
        3 => {
            transforms.insert(
                0,
                format!("rotate(-90 {} {})", n(w / 2.0 + l), n(w / 2.0 + l)),
            );
        }
        _ => {}
    }
    if c.rotate % 2 == 1 {
        std::mem::swap(&mut w, &mut h);
        std::mem::swap(&mut l, &mut t);
    }
    let body = if transforms.is_empty() {
        c.body.clone()
    } else {
        format!("<g transform=\"{}\">{}</g>", transforms.join(" "), c.body)
    };
    IconData {
        body,
        vb: format!("{} {} {} {}", n(l), n(t), n(w), n(h)),
    }
}

/// The elements that Iconify icons really use (`is_safe`). Taken from the whole collection: none of
/// them executes anything or loads anything from outside.
const ELEMENTS: &[&str] = &[
    "animate",
    "animateMotion",
    "animateTransform",
    "circle",
    "clipPath",
    "defs",
    "ellipse",
    "feBlend",
    "feColorMatrix",
    "feComponentTransfer",
    "feComposite",
    "feDropShadow",
    "feFlood",
    "feFuncA",
    "feGaussianBlur",
    "feMerge",
    "feMergeNode",
    "feMorphology",
    "feOffset",
    "filter",
    "g",
    "line",
    "linearGradient",
    "marker",
    "mask",
    "path",
    "pattern",
    "polygon",
    "polyline",
    "radialGradient",
    "rect",
    "set",
    "stop",
    "symbol",
    "use",
];

/// The attributes those icons use (the `xlink:` ones are looked at by their local name).
const ATTRIBUTES: &[&str] = &[
    "accumulate",
    "additive",
    "attributeName",
    "attributeType",
    "begin",
    "calcMode",
    "class",
    "clip-path",
    "clip-rule",
    "clipPathUnits",
    "color",
    "color-interpolation",
    "color-interpolation-filters",
    "cx",
    "cy",
    "d",
    "display",
    "dur",
    "dx",
    "dy",
    "fill",
    "fill-opacity",
    "fill-rule",
    "filter",
    "filterUnits",
    "flood-color",
    "flood-opacity",
    "from",
    "fx",
    "fy",
    "gradientTransform",
    "gradientUnits",
    "height",
    "href",
    "id",
    "in",
    "in2",
    "k2",
    "k3",
    "keySplines",
    "keyTimes",
    "marker-mid",
    "markerHeight",
    "markerWidth",
    "mask",
    "mask-type",
    "maskUnits",
    "mode",
    "offset",
    "opacity",
    "operator",
    "paint-order",
    "path",
    "patternTransform",
    "patternUnits",
    "points",
    "r",
    "radius",
    "repeatCount",
    "restart",
    "result",
    "rx",
    "ry",
    "slope",
    "spreadMethod",
    "stdDeviation",
    "stop-color",
    "stop-opacity",
    "stroke",
    "stroke-dasharray",
    "stroke-dashoffset",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-opacity",
    "stroke-width",
    "style",
    "to",
    "transform",
    "transform-origin",
    "type",
    "values",
    "vector-effect",
    "viewBox",
    "width",
    "x",
    "x1",
    "x2",
    "xmlns",
    "y",
    "y1",
    "y2",
];

/// Is the value of this attribute safe? Only references inside the SVG itself.
fn is_safe_value(name: &str, value: &str) -> bool {
    let v = value.to_ascii_lowercase();
    if [
        "javascript:",
        "data:",
        "vbscript:",
        "expression(",
        "@import",
    ]
    .iter()
    .any(|p| v.contains(p))
    {
        return false;
    }
    // An animation cannot change a link or a handler.
    if name == "attributeName" && (v.contains("href") || v.starts_with("on")) {
        return false;
    }
    if name == "href" && !v.trim_start().starts_with('#') {
        return false;
    }
    v.match_indices("url(").all(|(i, _)| {
        v[i + 4..]
            .trim_start_matches(['\'', '"', ' '])
            .starts_with('#')
    })
}

/// Can this SVG be put in the frontend? 🛑 By allow list, not deny list: what is not known does not
/// get in. If it is not well-formed XML (or brings a DTD, which `roxmltree` rejects), neither.
fn is_safe(body: &str) -> bool {
    let wrapped = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\">{body}</svg>"
    );
    let Ok(doc) = roxmltree::Document::parse(&wrapped) else {
        return false;
    };
    doc.root_element().descendants().skip(1).all(|n| {
        if n.is_pi() {
            return false;
        }
        !n.is_element()
            || (ELEMENTS.contains(&n.tag_name().name())
                && n.attributes()
                    .all(|a| ATTRIBUTES.contains(&a.name()) && is_safe_value(a.name(), a.value())))
    })
}

/// The data of these icons: from memory, from the chosen ones or from the API.
pub async fn data_of(
    external: &ExternalFetcher,
    data: &Path,
    ids: &[String],
) -> AppResult<BTreeMap<String, IconData>> {
    let mut out = BTreeMap::new();
    let mut missing: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let chosen = read_chosen(data);
    {
        let c = cache().lock().map_err(|_| network_error("cache"))?;
        for id in ids.iter().take(2000) {
            let Some((p, name)) = split_id(id) else {
                continue;
            };
            if let Some(d) = c.get(id).or_else(|| chosen.get(id)) {
                out.insert(id.clone(), d.clone());
            } else {
                missing
                    .entry(p.to_string())
                    .or_default()
                    .push(name.to_string());
            }
        }
    }
    for (prefix, names) in missing {
        for chunk in names.chunks(PER_REQUEST) {
            let url = format!("{API}/{prefix}.json?icons={}", chunk.join(","));
            let v = json(external, &url).await?;
            let mut c = cache().lock().map_err(|_| network_error("cache"))?;
            for name in chunk {
                let Some(d) = resolve(&v, name).map(|x| to_svg(&x)) else {
                    continue;
                };
                if !is_safe(&d.body) {
                    continue;
                }
                let id = format!("{prefix}:{name}");
                c.insert(id.clone(), d.clone());
                out.insert(id, d);
            }
        }
    }
    Ok(out)
}

/// Saves a chosen icon so that it shows without network.
pub async fn choose(external: &ExternalFetcher, data: &Path, id: &str) -> AppResult<IconData> {
    let d = data_of(external, data, &[id.to_string()])
        .await?
        .remove(id)
        .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("icon", id))?;
    let mut chosen = read_chosen(data);
    if chosen.get(id) != Some(&d) {
        chosen.insert(id.to_string(), d.clone());
        let path = chosen_file(data);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        write_atomic(&path, &serde_json::to_vec(&chosen).map_err(network_error)?)?;
    }
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn odd_ids_never_reach_the_url() {
        assert!(split_id("mdi:home").is_some());
        assert!(split_id("game-icons:crossed-swords").is_some());
        assert!(split_id("mdi:home&x=1").is_none());
        assert!(split_id("../x:y").is_none());
        assert!(split_id("mdi").is_none());
    }

    #[test]
    fn dangerous_svg_is_rejected() {
        assert!(is_safe("<path fill=\"currentColor\" d=\"M0 0h24v24H0z\"/>"));
        assert!(is_safe("<g mask=\"url(#a)\"><path d=\"M1 1\"/></g>"));
        assert!(!is_safe("<path onload=\"x()\" d=\"M0 0\"/>"));
        assert!(!is_safe("<script>x()</script>"));
        assert!(!is_safe("<use href=\"https://x/y.svg#a\"/>"));
        assert!(!is_safe("<path style=\"fill:url(https://x)\"/>"));
        // "on" inside a name is not a handler.
        assert!(is_safe("<polygon points=\"0 0 1 1\"/>"));
        // What is not on the list does not get in, even if nobody has thought of it.
        assert!(!is_safe("<style>*{display:none}</style>"));
        assert!(!is_safe("<a href=\"#x\"><path d=\"M0 0\"/></a>"));
        assert!(!is_safe("<text>hola</text>"));
        assert!(!is_safe("<path data-x=\"1\" d=\"M0 0\"/>"));
        assert!(!is_safe("<?xml-stylesheet href=\"x\"?><path d=\"M0 0\"/>"));
        // The known ways of sneaking in a link or a script.
        assert!(!is_safe("<set attributeName=\"href\" to=\"#a\"/>"));
        assert!(!is_safe(
            "<animate attributeName=\"onclick\" values=\"x\"/>"
        ));
        assert!(!is_safe("<use xlink:href=\"https://x/y.svg#a\"/>"));
        assert!(!is_safe("<path style=\"fill:url( 'https://x' )\"/>"));
        assert!(!is_safe("<path fill=\"url(data:image/png;base64,xx)\"/>"));
        // Broken XML or XML with entities, out.
        assert!(!is_safe("<path"));
        assert!(!is_safe(
            "<!DOCTYPE x [<!ENTITY a \"b\">]><path d=\"M0 0\"/>"
        ));
        // The normal content of icons passes.
        assert!(is_safe("<use href=\"#a\"/><use xlink:href=\"#b\"/>"));
        assert!(is_safe("<path fill=\"url(&quot;#a&quot;)\" d=\"M0 0\"/>"));
        assert!(is_safe(
            "<animate attributeName=\"d\" dur=\"1s\" values=\"M0 0;M1 1\"/>"
        ));
    }

    /// The whole Iconify collection passes the allow list. By hand, with `pnpm install` done:
    /// `cargo test --lib -- --ignored --nocapture whole_iconify_collection_passes`.
    #[test]
    #[ignore]
    fn whole_iconify_collection_passes() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../node_modules/@iconify/json/json");
        let (mut total, mut bad_ones) = (0usize, Vec::new());
        for f in std::fs::read_dir(dir).unwrap() {
            let f = f.unwrap().path();
            if f.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&f).unwrap()).unwrap();
            let Some(icons) = v["icons"].as_object() else {
                continue;
            };
            for (name, i) in icons {
                total += 1;
                if !is_safe(i["body"].as_str().unwrap_or_default()) {
                    bad_ones.push(format!("{:?}:{name}", f.file_stem().unwrap()));
                }
            }
        }
        eprintln!(
            "{total} icons, {} rejected: {:?}",
            bad_ones.len(),
            &bad_ones[..bad_ones.len().min(20)]
        );
        assert!(total > 100_000);
        assert!(bad_ones.len() * 1000 < total, "too many are rejected");
    }

    #[test]
    fn alias_inherits_from_parent_and_flips() {
        let c = serde_json::json!({
            "prefix": "x",
            "width": 24,
            "height": 24,
            "icons": { "a": { "body": "<path d=\"M0 0\"/>" } },
            "aliases": { "b": { "parent": "a", "hFlip": true } }
        });
        let a = to_svg(&resolve(&c, "a").unwrap());
        assert_eq!(a.vb, "0 0 24 24");
        assert_eq!(a.body, "<path d=\"M0 0\"/>");
        let b = to_svg(&resolve(&c, "b").unwrap());
        assert!(b
            .body
            .starts_with("<g transform=\"translate(24 0) scale(-1 1)\">"));
        assert!(resolve(&c, "z").is_none());
    }
}
