//! **tweakcn themes** besides those the app ships (`src/themes.css`): the official registry
//! (`/r/themes/registry.json`) and any theme saved on tweakcn by its id or its link
//! (`/r/themes/<id>`, community ones too, which has no public listing: its web works through
//! *server actions*).
//!
//! A theme is saved in `app_data_dir/temas/<id>.json` already converted to CSS with the format of
//! `src/themes.css` (`[data-theme="tw-<id>"]` and its `.dark`), and its Google Fonts fonts are
//! downloaded to `app_data_dir/temas/fuentes/` and served through the protocol (`/f/<hash>.woff2`):
//! the web view does not go out to the internet. From the JSON only variables (`cssVars`) with
//! checked name and value are taken: no free CSS.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ts_rs::TS;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::sources::ExternalFetcher;
use crate::store::blobs::write_atomic;

const REGISTRY: &str = "https://tweakcn.com/r/themes/registry.json";
const THEME_URL: &str = "https://tweakcn.com/r/themes/";
/// The community gallery (without a public API: it is opened in the browser).
pub const COMMUNITY: &str = "https://tweakcn.com/community";
const MAX_JSON: usize = 4 * 1024 * 1024;
const MAX_FONT_BYTES: usize = 2 * 1024 * 1024;
/// What is put in the CSS instead of the protocol root, which changes with the platform: the
/// frontend replaces it with its own.
pub const BASE: &str = "{{PBIMG}}";

/// The families that already ship in the app (`src/fonts.css`) or belong to the system: they are
/// not downloaded.
const ALREADY_BUNDLED: &[&str] = &[
    "antic",
    "architects daughter",
    "dm sans",
    "fira code",
    "geist",
    "geist mono",
    "ibm plex mono",
    "inter",
    "jetbrains mono",
    "libre baskerville",
    "lora",
    "merriweather",
    "montserrat",
    "open sans",
    "plus jakarta sans",
    "poppins",
    "roboto mono",
    "source code pro",
    "source serif 4",
    "serif",
    "sans-serif",
    "monospace",
    "system-ui",
    "ui-sans-serif",
    "ui-serif",
    "ui-monospace",
    "-apple-system",
    "blinkmacsystemfont",
    "segoe ui",
    "georgia",
    "menlo",
    "monaco",
    "consolas",
    "courier new",
    "times new roman",
    "arial",
    "helvetica",
    "helvetica neue",
    "cambria",
    "times",
    "courier",
    "sfmono-regular",
    "liberation mono",
];

#[derive(Debug, Clone, Deserialize)]
struct Registry {
    items: Vec<RegistryItem>,
}

#[derive(Debug, Clone, Deserialize)]
struct RegistryItem {
    name: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(rename = "cssVars")]
    css_vars: CssVars,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct CssVars {
    #[serde(default)]
    theme: BTreeMap<String, String>,
    #[serde(default)]
    light: BTreeMap<String, String>,
    #[serde(default)]
    dark: BTreeMap<String, String>,
}

/// A theme of the catalog, with its colors for the card.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CatalogTheme {
    pub id: String,
    pub name: String,
    /// Background, primary, accent and text in light and in dark.
    pub light: Vec<String>,
    pub dark: Vec<String>,
    /// The main font (`font-sans`), by its name.
    pub font: Option<String>,
    /// The CSS for trying it without installing it (without its fonts).
    pub css: String,
}

/// An installed theme.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InstalledTheme {
    /// That of `data-theme` (`tw-<id>`).
    pub id: String,
    #[serde(alias = "nombre")]
    pub name: String,
    /// The theme variables and its `@font-face` (with `{{PBIMG}}` in the URLs).
    pub css: String,
    /// The color of the selector swatch (the primary in dark).
    #[serde(alias = "muestra")]
    pub swatch: String,
}

fn invalid(reason: &str) -> AppError {
    AppError::new(ErrorCode::InvalidInput).with("motivo", reason)
}

/// The id of a theme from whatever the user pastes: the id as is or a tweakcn link (`/themes/<id>`,
/// `/r/themes/<id>.json`, `/editor/theme?theme=<id>`).
pub fn id_from(text: &str) -> Option<String> {
    let t = text.trim();
    // A link is only valid if it is from tweakcn.
    if (t.contains('/') || t.contains('=')) && !t.contains("tweakcn.com/") {
        return None;
    }
    let candidate = if let Some(i) = t.find("theme=") {
        t[i + 6..].split(['&', '#']).next().unwrap_or("")
    } else if t.contains('/') {
        t.trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or("")
            .split(['?', '#'])
            .next()
            .unwrap_or("")
    } else {
        t
    };
    let id = candidate.trim_end_matches(".json");
    let is_valid = (2..=64).contains(&id.len())
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    is_valid.then(|| id.to_string())
}

/// Is it acceptable as a CSS variable name?
fn is_valid_name(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= 40
        && n.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Is it acceptable as a value? Nothing that closes the declaration or the block, no `url(` and no
/// `@`.
fn is_valid_value(v: &str) -> bool {
    v.len() <= 400
        && !v.contains([';', '{', '}', '<', '>', '\\', '@'])
        && !v.to_lowercase().contains("url(")
}

fn block(selector: &str, vars: &[(&String, &String)]) -> AppResult<String> {
    let mut s = format!("{selector} {{\n");
    for (k, v) in vars {
        if !is_valid_name(k) || !is_valid_value(v) {
            return Err(invalid("tema").with("variable", k.as_str()));
        }
        s.push_str(&format!("  --{k}: {v};\n"));
    }
    s.push_str("}\n");
    Ok(s)
}

/// The CSS of a theme with the format of `src/themes.css`.
fn to_css(id: &str, v: &CssVars) -> AppResult<String> {
    let sel = format!("[data-theme=\"{id}\"]");
    let light: Vec<_> = v.theme.iter().chain(v.light.iter()).collect();
    let dark: Vec<_> = v.theme.iter().chain(v.dark.iter()).collect();
    Ok(format!(
        "{}{}",
        block(&sel, &light)?,
        block(&format!("{sel}.dark"), &dark)?
    ))
}

/// The first family of a font stack (`"Fira Code", monospace` → `Fira Code`), if it does not
/// already ship in the app.
fn family_to_download(stack: &str) -> Option<String> {
    let f = stack
        .split(',')
        .next()?
        .trim()
        .trim_matches(['"', '\''])
        .trim();
    let ok = !f.is_empty()
        && f.len() <= 60
        && f.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == ' ' || c == '-');
    (ok && !ALREADY_BUNDLED.contains(&f.to_lowercase().as_str())).then(|| f.to_string())
}

fn swatches(v: &BTreeMap<String, String>) -> Vec<String> {
    ["background", "primary", "accent", "foreground"]
        .iter()
        .filter_map(|k| v.get(*k).cloned())
        .filter(|c| is_valid_value(c))
        .collect()
}

fn folder(data: &Path) -> PathBuf {
    crate::data_folders::folder(data, crate::data_folders::THEMES)
}

fn fonts_folder(data: &Path) -> PathBuf {
    crate::data_folders::entry(data, crate::data_folders::THEMES, "fonts")
}

fn fingerprint(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

/// The catalog of the official tweakcn registry.
pub async fn catalog(external: &ExternalFetcher) -> AppResult<Vec<CatalogTheme>> {
    let b = external.download(REGISTRY, MAX_JSON).await?;
    let r: Registry = serde_json::from_slice(&b).map_err(|_| invalid("tema"))?;
    Ok(r.items
        .into_iter()
        .filter_map(|i| {
            let id = id_from(&i.name)?;
            let css = to_css(&format!("tw-{id}"), &i.css_vars).ok()?;
            Some(CatalogTheme {
                name: i.title.unwrap_or_else(|| i.name.clone()),
                light: swatches(&i.css_vars.light),
                dark: swatches(&i.css_vars.dark),
                font: i.css_vars.theme.get("font-sans").and_then(|p| {
                    p.split(',')
                        .next()
                        .map(|f| f.trim().trim_matches(['"', '\'']).to_string())
                }),
                css,
                id,
            })
        })
        .collect())
}

/// Any tweakcn theme by its id or its link, to see it before installing it.
pub async fn fetch_remote(external: &ExternalFetcher, text: &str) -> AppResult<CatalogTheme> {
    let id = id_from(text).ok_or_else(|| invalid("tema_enlace"))?;
    let item = item(external, &id).await?;
    Ok(CatalogTheme {
        name: item.title.clone().unwrap_or_else(|| item.name.clone()),
        light: swatches(&item.css_vars.light),
        dark: swatches(&item.css_vars.dark),
        font: item.css_vars.theme.get("font-sans").cloned(),
        css: to_css(&format!("tw-{id}"), &item.css_vars)?,
        id,
    })
}

async fn item(external: &ExternalFetcher, id: &str) -> AppResult<RegistryItem> {
    let b = external
        .download(&format!("{THEME_URL}{id}"), MAX_JSON)
        .await?;
    serde_json::from_slice(&b).map_err(|_| invalid("tema"))
}

/// The `@font-face` (latin) of a Google Fonts family, with its woff2 files downloaded to `fuentes/`
/// and the URL replaced with the protocol one.
async fn fonts_for(external: &ExternalFetcher, dir: &Path, family: &str) -> AppResult<String> {
    // API v1 gives whatever weights there are (v2 fails if one that does not exist is requested).
    let url = format!(
        "https://fonts.googleapis.com/css?family={}:300,400,500,600,700&subset=latin,latin-ext&display=swap",
        family.replace(' ', "+")
    );
    let css = String::from_utf8(external.download_as_browser(&url, MAX_JSON).await?)
        .map_err(|_| invalid("letra"))?;
    let mut out = String::new();
    let mut downloaded: BTreeMap<String, String> = BTreeMap::new();
    for chunk in css.split("/* ").skip(1) {
        let subset = chunk.split(" */").next().unwrap_or("");
        if subset != "latin" && subset != "latin-ext" {
            continue;
        }
        let Some(face) = chunk.split(" */").nth(1) else {
            continue;
        };
        let Some(start) = face.find("url(") else {
            continue;
        };
        let rest = &face[start + 4..];
        let Some(end) = rest.find(')') else {
            continue;
        };
        let woff = &rest[..end];
        let local = match downloaded.get(woff) {
            Some(l) => l.clone(),
            None => {
                let b = external.download(woff, MAX_FONT_BYTES).await?;
                // Only real woff2 (the header), nothing that is not a font.
                if !b.starts_with(b"wOF2") {
                    return Err(invalid("letra"));
                }
                let h = fingerprint(&b);
                write_atomic(&dir.join(format!("{h}.woff2")), &b)?;
                downloaded.insert(woff.to_string(), h.clone());
                h
            }
        };
        out.push_str(&face.replace(woff, &format!("{BASE}f/{local}.woff2")));
    }
    Ok(out)
}

/// Installs a theme (downloads it with its fonts and saves it).
pub async fn install(
    external: &ExternalFetcher,
    data: &Path,
    text: &str,
) -> AppResult<InstalledTheme> {
    let id = id_from(text).ok_or_else(|| invalid("tema_enlace"))?;
    let item = item(external, &id).await?;
    let data_theme = format!("tw-{id}");
    let mut css = to_css(&data_theme, &item.css_vars)?;
    let dir = folder(data);
    let fonts_dir = fonts_folder(data);
    let mut seen_families = HashSet::new();
    for k in ["font-sans", "font-serif", "font-mono"] {
        if let Some(f) = item
            .css_vars
            .theme
            .get(k)
            .and_then(|p| family_to_download(p))
        {
            if seen_families.insert(f.clone()) {
                match fonts_for(external, &fonts_dir, &f).await {
                    Ok(faces) => css.push_str(&faces),
                    // A font that is not on Google Fonts: the fallback one stays.
                    Err(e) => {
                        tracing::warn!(codigo = ?e.code, familia = %f, "theme font not downloaded")
                    }
                }
            }
        }
    }
    let t = InstalledTheme {
        name: item.title.clone().unwrap_or_else(|| item.name.clone()),
        swatch: item
            .css_vars
            .dark
            .get("primary")
            .or_else(|| item.css_vars.light.get("primary"))
            .filter(|c| is_valid_value(c))
            .cloned()
            .unwrap_or_else(|| "#888".into()),
        id: data_theme,
        css,
    };
    let json = serde_json::to_vec(&t)
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?;
    write_atomic(&dir.join(format!("{id}.json")), &json)?;
    Ok(t)
}

/// The installed themes.
pub fn installed(data: &Path) -> Vec<InstalledTheme> {
    let Ok(entries) = std::fs::read_dir(folder(data)) else {
        return Vec::new();
    };
    let mut v: Vec<InstalledTheme> = entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| serde_json::from_slice(&std::fs::read(e.path()).ok()?).ok())
        .collect();
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
}

/// Removes an installed theme (its fonts stay: they may belong to another one).
pub fn remove(data: &Path, id: &str) -> AppResult<()> {
    let id = id.trim_start_matches("tw-");
    let id = id_from(id).ok_or_else(|| invalid("tema_enlace"))?;
    let f = folder(data).join(format!("{id}.json"));
    if f.exists() {
        std::fs::remove_file(f)?;
    }
    Ok(())
}

/// The bytes of a downloaded font (for the protocol).
pub fn font(data: &Path, name: &str) -> AppResult<Vec<u8>> {
    let h = name.trim_end_matches(".woff2");
    if !crate::store::blobs::is_fingerprint(h) {
        return Err(AppError::new(ErrorCode::NotFound));
    }
    Ok(std::fs::read(
        fonts_folder(data).join(format!("{h}.woff2")),
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const JSON: &str = include_str!("fixtures/tweakcn-amethyst-haze.json");

    #[test]
    fn id_from_whatever_is_pasted() {
        for (t, id) in [
            ("amethyst-haze", "amethyst-haze"),
            ("https://tweakcn.com/themes/cmlq1abc23def", "cmlq1abc23def"),
            (
                "https://tweakcn.com/r/themes/cmlq1abc23def.json",
                "cmlq1abc23def",
            ),
            (
                "https://tweakcn.com/editor/theme?theme=claude&x=1",
                "claude",
            ),
            ("https://tweakcn.com/themes/cmlq1abc23def/", "cmlq1abc23def"),
        ] {
            assert_eq!(id_from(t).as_deref(), Some(id), "{t}");
        }
        for bad in [
            "",
            "a",
            "../etc/passwd",
            "hola mundo",
            "x;y",
            "https://malo.com/themes/x1",
        ] {
            assert_eq!(id_from(bad), None, "{bad}");
        }
    }

    #[test]
    fn css_uses_the_app_format() {
        let item: RegistryItem = serde_json::from_str(JSON).unwrap();
        let css = to_css("tw-amethyst-haze", &item.css_vars).unwrap();
        assert!(css.starts_with("[data-theme=\"tw-amethyst-haze\"] {\n"));
        assert!(css.contains("[data-theme=\"tw-amethyst-haze\"].dark {\n"));
        assert!(css.contains("  --background: oklch(0.9777 0.0041 301.4256);\n"));
        assert!(css.contains("  --font-sans: Geist, sans-serif;\n"));
    }

    #[test]
    fn rejects_free_form_css() {
        let mut v = CssVars::default();
        v.light
            .insert("background".into(), "red; } body { display: none".into());
        assert!(to_css("tw-x", &v).is_err());
        let mut v = CssVars::default();
        v.light
            .insert("background".into(), "url(https://malo.com/x.png)".into());
        assert!(to_css("tw-x", &v).is_err());
        let mut v = CssVars::default();
        v.light.insert("Background{".into(), "red".into());
        assert!(to_css("tw-x", &v).is_err());
    }

    #[test]
    fn only_missing_fonts_are_downloaded() {
        assert_eq!(family_to_download("\"Fira Code\", monospace"), None);
        assert_eq!(family_to_download("Geist, sans-serif"), None);
        assert_eq!(family_to_download("ui-sans-serif, system-ui"), None);
        assert_eq!(
            family_to_download("Outfit, sans-serif").as_deref(),
            Some("Outfit")
        );
        assert_eq!(
            family_to_download("'Space Grotesk', sans-serif").as_deref(),
            Some("Space Grotesk")
        );
        assert_eq!(family_to_download("x\"; } body {"), None);
    }
}

/// Live test: `cargo test --lib themes::live_tests -- --ignored --nocapture`.
#[cfg(test)]
mod live_tests {
    use super::*;

    #[tokio::test]
    #[ignore]
    async fn catalog_and_install() {
        let e = ExternalFetcher::new().unwrap();
        let c = catalog(&e).await.unwrap();
        println!("{} themes in the catalog", c.len());
        let dir = tempfile::tempdir().unwrap();
        let t = install(&e, dir.path(), "https://tweakcn.com/themes/soft-pop")
            .await
            .unwrap();
        println!("{} ({}): {} bytes of CSS", t.name, t.id, t.css.len());
        assert!(t.css.contains("@font-face"));
        println!(
            "{:?}",
            installed(dir.path())
                .iter()
                .map(|t| &t.id)
                .collect::<Vec<_>>()
        );
    }
}
