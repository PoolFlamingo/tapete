//! **Packs de marcos**: cómo es cada estilo de carta. Un pack es un
//! `pack.json` y sus capas, SVG o PNG (marcos de imagen, uno por color). El de la casa (`builtin`) va dentro de la app
//! y se escribe en este mismo formato, así que un pack hecho por cualquiera
//! funciona igual. El formato se documenta en `docs/packs-de-marcos.md`.
//!
//! - Medidas en **milímetros** sobre la carta de 63×88; el motor las escala
//!   al tamaño de la carta y a los píxeles de salida.
//! - Las capas SVG llevan variables `{{nombre}}` que el motor rellena antes
//!   de pintarlas: colores de la paleta, la geometría de la caja de reglas
//!   que crece y los degradados (`{{defs}}`).
//! - Los huecos pueden usar expresiones sencillas con esas variables
//!   (`"yTipo+1.5"`).

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Versión del formato que entiende esta app.
/// La 2 (19/10/2026) trae estilos propios, variantes, símbolos, etiquetas,
/// colores de texto, capas de fondo, escalado `pixel` y mezclas: una app
/// anterior rechaza un pack que los use en vez de pintarlo mal sin avisar.
/// La 3 añade a las capas PNG el trozo (`desde`) y la máscara (`mascara`), y
/// la condición de la caja de reglas elegida (`si.caja`).
pub const PACK_VERSION: u32 = 3;

/// Lo que puede fallar al cargar un pack (códigos, no prosa).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PackError {
    #[error("pack.json no se entiende: {0}")]
    Json(String),
    #[error("versión de pack no admitida: {0}")]
    Version(u32),
    #[error("falta el fichero {0}")]
    MissingFile(String),
    #[error("falta el hueco {slot} en el estilo {style}")]
    MissingSlot { style: String, slot: String },
    #[error("falta el estilo {0}")]
    MissingStyle(String),
    #[error("color mal escrito: {0}")]
    Color(String),
    #[error("expresión no válida: {0}")]
    Expression(String),
}

/// Un número o una expresión con variables (`"yTipo+1.5"`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum NumExpr {
    Num(f32),
    Expr(String),
}

impl NumExpr {
    pub fn evaluate(&self, vars: &BTreeMap<&str, f32>) -> Result<f32, PackError> {
        match self {
            NumExpr::Num(n) => Ok(*n),
            NumExpr::Expr(e) => evaluate(e, vars),
        }
    }
}

/// Suma y resta de números y variables, sin paréntesis.
pub fn evaluate(e: &str, vars: &BTreeMap<&str, f32>) -> Result<f32, PackError> {
    let mut total = 0.0;
    let mut sign = 1.0;
    let mut current = String::new();
    let close = |current: &mut String, sign: f32, total: &mut f32| -> Result<(), PackError> {
        let t = current.trim();
        if t.is_empty() {
            return Err(PackError::Expression(e.to_string()));
        }
        let v = match t.parse::<f32>() {
            Ok(n) => n,
            Err(_) => *vars
                .get(t)
                .ok_or_else(|| PackError::Expression(e.to_string()))?,
        };
        *total += sign * v;
        current.clear();
        Ok(())
    };
    for c in e.chars() {
        match c {
            '+' | '-' if !current.trim().is_empty() => {
                close(&mut current, sign, &mut total)?;
                sign = if c == '+' { 1.0 } else { -1.0 };
            }
            c => current.push(c),
        }
    }
    close(&mut current, sign, &mut total)?;
    Ok(total)
}

/// Un color de una paleta.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaletteDef {
    /// Brillo, cuerpo y sombra del marco (degradado vertical).
    #[serde(rename = "claro")]
    pub light: String,
    #[serde(rename = "medio")]
    pub mid: String,
    #[serde(rename = "oscuro")]
    pub dark: String,
    /// Tinte de la caja de reglas translúcida (despejado).
    #[serde(rename = "tinte")]
    pub tint: String,
    /// Caja de reglas clara (clásico, extendido) y su tinta.
    #[serde(rename = "caja")]
    pub text_box: String,
    #[serde(rename = "tinta")]
    pub ink: String,
}

/// La letra de un papel (título, reglas…).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FontDef {
    #[serde(rename = "familia")]
    pub family: String,
    #[serde(default = "normal_weight")]
    #[serde(rename = "peso")]
    pub weight: f32,
    /// Altura de mayúscula / cuerpo de esta letra (para medir el texto por
    /// la altura de las mayúsculas, que es lo que se ve).
    #[serde(rename = "mayuscula")]
    pub cap_height: f32,
}

fn normal_weight() -> f32 {
    400.0
}

/// Cuándo se pinta una capa.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Condition {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "corona")]
    pub crown: Option<bool>,
    /// Lleva fuerza/resistencia.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "fr")]
    pub pt: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "cinta")]
    pub ribbon: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "emblema")]
    pub emblem: Option<bool>,
    /// Alguno de estos tipos de carta (en inglés y minúsculas: `land`,
    /// `creature`, `planeswalker`, `artifact`, `enchantment`, `instant`,
    /// `sorcery`, `battle`, `token`…).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "tipo")]
    pub card_type: Option<Vec<String>>,
    /// Tierra básica (o no).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "basica")]
    pub basic: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "legendaria")]
    pub legendary: Option<bool>,
    /// Cuántos colores tiene la carta, como rango `[min, max]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "colores")]
    pub colors: Option<[u8; 2]>,
    /// Cuántos símbolos tiene el coste, como rango (`[3, 3]`: solo con tres).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "simbolos")]
    pub symbols: Option<[u8; 2]>,
    /// La variante del estilo que ha elegido el usuario (`variantes`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "variante")]
    pub variant: Option<String>,
    /// Alguna de estas cajas de reglas elegidas en el diseño (`auto`,
    /// `dark`, `light`, `tint`): el pergamino del despejado Original solo
    /// con la automática o la clara, para que la oscura y la de tinte sigan
    /// dejando ver la ilustración.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "caja")]
    pub text_box: Option<Vec<String>>,
    /// La cara lleva texto en la caja (reglas o sabor, en el idioma que se
    /// pinta): la ficha del Original sin texto se queda sin caja.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "reglas")]
    pub rules: Option<bool>,
}

/// Lo que se sabe de la carta que se pinta, para las condiciones (`si`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Facts {
    pub crown: bool,
    pub pt: bool,
    pub ribbon: bool,
    pub emblem: bool,
    /// Los tipos (en inglés y minúsculas).
    pub types: Vec<String>,
    pub basic: bool,
    pub legendary: bool,
    pub colors: u8,
    pub symbols: u8,
    pub variant: Option<String>,
    /// La caja de reglas del diseño (`auto`, `dark`, `light` o `tint`).
    pub text_box: String,
    /// Hay reglas o sabor que pintar.
    pub rules: bool,
}

impl Condition {
    /// ¿Se cumple con estos hechos? Lo que la condición no pide, vale.
    pub fn holds(&self, h: &Facts) -> bool {
        let same = |asks: Option<bool>, has: bool| asks.is_none_or(|p| p == has);
        let range = |asks: Option<[u8; 2]>, has: u8| asks.is_none_or(|[a, b]| has >= a && has <= b);
        same(self.crown, h.crown)
            && same(self.pt, h.pt)
            && same(self.ribbon, h.ribbon)
            && same(self.emblem, h.emblem)
            && same(self.basic, h.basic)
            && same(self.legendary, h.legendary)
            && same(self.rules, h.rules)
            && range(self.colors, h.colors)
            && range(self.symbols, h.symbols)
            && self.card_type.as_ref().is_none_or(|t| {
                t.iter()
                    .any(|x| h.types.iter().any(|y| y.eq_ignore_ascii_case(x)))
            })
            && self
                .variant
                .as_ref()
                .is_none_or(|v| h.variant.as_deref() == Some(v.as_str()))
            && self
                .text_box
                .as_ref()
                .is_none_or(|c| c.contains(&h.text_box))
    }
}

/// Un rectángulo en mm.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Un rectángulo en mm cuyos lados pueden ser expresiones (`"yTipo-1.3"`):
/// la zona de una capa que se mueve con la caja de reglas que crece.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AreaExpr {
    pub x: NumExpr,
    pub y: NumExpr,
    pub w: NumExpr,
    pub h: NumExpr,
}

impl AreaExpr {
    /// La zona en mm con las variables de la carta (las que falten, error).
    pub fn evaluate(&self, vars: &BTreeMap<&str, f32>) -> Result<Area, PackError> {
        Ok(Area {
            x: self.x.evaluate(vars)?,
            y: self.y.evaluate(vars)?,
            w: self.w.evaluate(vars)?,
            h: self.h.evaluate(vars)?,
        })
    }
}

/// Cómo se reescala una capa PNG a su medida en la carta.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Scaling {
    /// Suave (Lanczos3): para marcos pintados o fotografiados.
    #[default]
    #[serde(rename = "suave")]
    Smooth,
    /// Para pixel art: al ampliar, cada píxel se repite (vecino más cercano);
    /// al reducir, la media de lo que cubre cada píxel. Nada de halos ni de
    /// bordes emborronados.
    Pixel,
}

/// Cómo se mezcla una capa con lo que hay debajo.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LayerBlend {
    #[default]
    Normal,
    /// Se queda el más oscuro de los dos (el «Oscurecer» de Photoshop: las
    /// líneas de barrido de un monitor viejo).
    #[serde(rename = "oscurecer")]
    Darken,
    /// Multiplicar.
    #[serde(rename = "multiplicar")]
    Multiply,
}

/// Una capa del marco: un SVG (con variables) o una imagen PNG.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Layer {
    /// Ruta del SVG dentro del pack.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub svg: String,
    /// Ruta de un PNG dentro del pack. `{color}` se cambia por la letra del
    /// color del marco (ver `colores`): `m15/m15Frame{color}.png`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub png: Option<String>,
    /// Dónde va el PNG (estirado a esa zona); sin ella, la carta entera. Sus
    /// lados admiten las variables de la caja que crece (`yTipo`, `yReglas`,
    /// `altoReglas`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub en: Option<AreaExpr>,
    /// Estirar solo por el medio: los mm de arriba y de abajo (a la escala
    /// de su ancho) se pintan sin deformar y lo de en medio se estira hasta
    /// el alto de la zona. Para las cajas de pixel art que crecen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "tramos")]
    pub slices: Option<[f32; 2]>,
    /// Solo este trozo del PNG: un rectángulo en mm medido como si la imagen
    /// cubriera la carta entera. Sin `en`, va en ese mismo sitio de la
    /// carta; con ella, estirado a esa zona. Para sacar una pieza de otro
    /// marco (el pergamino de la caja de reglas del clásico en el despejado).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "desde")]
    pub from: Option<AreaExpr>,
    /// Un PNG del pack de la medida de la carta cuya transparencia recorta
    /// la capa (las máscaras de Card Conjurer: solo la barra del tipo). Con
    /// `desde`, se recorta el mismo trozo de la máscara.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "mascara")]
    pub mask: Option<String>,
    /// No es una imagen: aquí va el tinte de la caja de reglas (en la zona
    /// `en`) cuando el diseño pide uno (oscura, clara u otro tinte). Para los
    /// marcos de imagen, que traen la caja pintada; con ella, el texto de las
    /// reglas cambia de color para que se lea.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[serde(rename = "cajaReglas")]
    pub rules_box_tint: bool,
    /// Letras de color propias de esta capa (paleta → texto de `{color}`);
    /// lo que no diga, como el pack.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[serde(rename = "colores")]
    pub colors: BTreeMap<String, String>,
    #[serde(default)]
    #[serde(rename = "si")]
    pub when: Condition,
    /// Cómo se reescala el PNG (si no lo dice, como el pack).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "escalado")]
    pub scaling: Option<Scaling>,
    /// Cómo se mezcla con lo de debajo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "mezcla")]
    pub blend: Option<LayerBlend>,
    /// Opacidad del PNG (0–1; de partida, entera): el barrido de Balatro va
    /// al 5 %.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "opacidad")]
    pub opacity: Option<f32>,
}

impl Layer {
    /// La ruta del PNG para la paleta `clave` (`W`, `gold`…), si es de PNG.
    /// `{color1}` y `{color2}` son el primer y el segundo color de la carta
    /// (`colores`, en orden WUBRG; sin colores, la letra de incoloro; con uno
    /// solo, los dos el mismo): los cuadros de color junto al título.
    pub fn png_for(&self, pack: &PackDef, key: &str, colors: &[String]) -> Option<String> {
        let template = self.png.as_ref()?;
        let letter_for = |key: &str| -> String {
            self.colors
                .get(key)
                .or_else(|| pack.colors.get(key))
                .cloned()
                .unwrap_or_else(|| default_color_letter(key).to_string())
        };
        let first = colors
            .first()
            .map_or_else(|| letter_for("colorless"), |c| letter_for(c));
        let second = colors
            .get(1)
            .map_or_else(|| first.clone(), |c| letter_for(c));
        Some(
            template
                .replace("{color}", &letter_for(key))
                .replace("{color1}", &first)
                .replace("{color2}", &second),
        )
    }
}

/// La letra de cada paleta si el pack no dice otra (la de Card Conjurer).
pub fn default_color_letter(key: &str) -> &str {
    match key {
        "gold" => "M",
        "artifact" => "A",
        "land" => "L",
        "colorless" => "C",
        other => other,
    }
}

/// Alineación de un texto en su hueco.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SlotAlign {
    #[default]
    #[serde(rename = "inicio")]
    Start,
    #[serde(rename = "centro")]
    Center,
    #[serde(rename = "fin")]
    End,
}

/// Un rectángulo de la carta, con lo que se escribe en él.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameSlot {
    pub x: NumExpr,
    pub y: NumExpr,
    pub w: NumExpr,
    pub h: NumExpr,
    /// Papel de la letra (`titulo`, `tipo`, `reglas`, `fr`, `pie`, `cinta`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "rol")]
    pub role: Option<String>,
    /// Altura de mayúscula en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "mayuscula")]
    pub cap_height: Option<f32>,
    /// Color del texto: `#rrggbb[aa]` o una variable (`{{tintaCaja}}`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default)]
    #[serde(rename = "alinear")]
    pub align: SlotAlign,
    #[serde(default)]
    #[serde(rename = "sombra")]
    pub shadow: bool,
    /// Tabuladores en mm desde el borde izquierdo (pie).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tabs: Vec<f32>,
    /// Separación entre líneas en mm (pie de dos líneas).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "interlinea")]
    pub line_spacing: Option<f32>,
    /// Versalitas (títulos de las fichas).
    #[serde(default)]
    #[serde(rename = "versalitas")]
    pub small_caps: bool,
    /// Todo en mayúsculas (los títulos de algunos marcos).
    #[serde(default)]
    #[serde(rename = "mayusculas")]
    pub uppercase: bool,
    /// Dónde va el texto en vertical en una caja fija (las reglas): de
    /// partida, centrado.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "alinearV")]
    pub vertical_align: Option<SlotAlign>,
    /// En el hueco `etiqueta`, qué lleva: `rareza` (de partida),
    /// `supertipo` («Legendaria») o `subtipoTierra` («Montaña»).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "contenido")]
    pub content: Option<String>,
}

/// Una etiqueta de la línea de tipo (`etiquetas` del pack, por valor:
/// `common`, `uncommon`, `rare`, `mythic`, `special`, `bonus`, `legendary`,
/// `plains`…).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LabelDef {
    /// El texto por idioma (`es`, `en`). Sin el del idioma, el inglés.
    #[serde(default)]
    #[serde(rename = "texto")]
    pub text: BTreeMap<String, String>,
    /// El fondo: un PNG del pack (estirado al hueco) o un color.
    #[serde(rename = "fondo")]
    pub background: String,
    /// El color del texto (si no, el del hueco).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// Cómo se pintan las insignias de las secciones (lealtad, capítulos,
/// niveles) en un pack.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BadgesDef {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "fondo")]
    pub background: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "borde")]
    pub border: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "texto")]
    pub text: Option<String>,
    /// Un PNG del pack en lugar de la forma de la insignia de lealtad.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "pngLealtad")]
    pub loyalty_png: Option<String>,
    /// Colores propios de las de nivel (leveler, estación): en las cartas
    /// impresas son claras aunque la lealtad y los capítulos sean oscuros.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "nivel")]
    pub level: Option<BadgeSkin>,
}

/// Los colores de una clase de insignia; lo que no diga, como las demás.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BadgeSkin {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "fondo")]
    pub background: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "borde")]
    pub border: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "texto")]
    pub text: Option<String>,
}

/// La caja de reglas que crece (§3.7 del plan): de `altoMin` a `altoMax`
/// con el borde de abajo fijo en `fondo`. La barra de tipo va encima.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GrowingBox {
    #[serde(rename = "fondo")]
    pub background: f32,
    #[serde(rename = "altoMin")]
    pub min_height: f32,
    #[serde(rename = "altoMax")]
    pub max_height: f32,
    #[serde(rename = "barraTipo")]
    pub type_bar: f32,
    #[serde(rename = "padArriba")]
    pub pad_top: f32,
    #[serde(rename = "padAbajo")]
    pub pad_bottom: f32,
    /// Hasta dónde crece la caja (mm) antes de bajar un poco la letra (hasta
    /// el 75 %): así un texto largo no se come el arte. Sin él, la caja crece
    /// hasta `altoMax` con la letra entera.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "altoComodo")]
    pub comfort_height: Option<f32>,
    /// La caja mide siempre `altoMax` mientras el usuario no pida la altura
    /// según el texto (ajuste fino `rulesBoxDynamic`). Sin esto, de serie
    /// se adapta al texto.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[serde(rename = "fijaDeSerie")]
    pub fixed_by_default: bool,
}

/// Qué caja de reglas lleva el estilo de serie.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DefaultBox {
    /// Translúcida y teñida del color de la carta (despejado).
    #[default]
    #[serde(rename = "tinte")]
    Tint,
    /// Clara y opaca (clásico, extendido).
    #[serde(rename = "clara")]
    Light,
}

/// Cambios de un layout (ficha…) sobre el estilo.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutDef {
    /// Otra ventana para el arte (la variante alta la acorta).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "arte")]
    pub art: Option<FrameSlot>,
    /// Otra caja de reglas que crece (la variante alta la deja crecer más).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "caja")]
    pub text_box: Option<GrowingBox>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "capas")]
    pub layers: Option<Vec<Layer>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "fondo")]
    pub background: Option<Vec<Layer>>,
    #[serde(default)]
    #[serde(rename = "huecos")]
    pub slots: BTreeMap<String, FrameSlot>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StyleDef {
    /// Medida del lienzo en mm (`[ancho, alto]`); sin ella, 63×88. Los
    /// layouts apaisados (batalla, plano) llevan la suya.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "tamano")]
    pub size: Option<[f32; 2]>,
    /// Dónde va la ilustración.
    #[serde(rename = "arte")]
    pub art: FrameSlot,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "caja")]
    pub text_box: Option<GrowingBox>,
    #[serde(default)]
    #[serde(rename = "cajaPorDefecto")]
    pub default_box: DefaultBox,
    #[serde(rename = "capas")]
    pub layers: Vec<Layer>,
    /// Capas que van **debajo** de la ilustración (el fondo de la ventana
    /// del arte, que se ve a través de una ilustración con transparencia).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(rename = "fondo")]
    pub background: Vec<Layer>,
    #[serde(rename = "huecos")]
    pub slots: BTreeMap<String, FrameSlot>,
    #[serde(default)]
    pub layouts: BTreeMap<String, LayoutDef>,
    /// Radio de las esquinas de la carta en pantalla (mm).
    #[serde(default = "default_radius")]
    #[serde(rename = "radio")]
    pub radius: f32,
    /// ¿Las legendarias llevan corona sin pedirla? Sin decirlo, solo en el
    /// despejado (como el pack de la casa).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "coronaLegendaria")]
    pub legendary_crown: Option<bool>,
    /// Cuánto (mm) se funde con negro el borde de abajo de la ilustración
    /// (el extendido de la casa, para que no acabe en seco). Los ajustes
    /// finos de la carta o de la colección lo cambian.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[serde(rename = "difuminadoArte")]
    pub art_fade: f32,
    /// Cuánto (mm) sigue la ilustración por debajo de su hueco, perdiéndose
    /// (la extensión del difuminado). Va con `difuminadoArte`: si los ajustes
    /// finos ponen un difuminado propio, la extensión es la suya (o ninguna).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub extension_difuminado: f32,
    /// La ventana de la ilustración: fuera de ella, negro, con las esquinas
    /// redondeadas a su radio (o al de los ajustes finos). Se pinta encima
    /// de la ilustración y debajo de las capas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "ventanaArte")]
    pub art_window: Option<ArtWindow>,
    /// El nombre que se enseña de un estilo propio del pack, por idioma
    /// (`{"es": "Tarot", "en": "Tarot"}`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[serde(rename = "nombre")]
    pub name: BTreeMap<String, String>,
    /// En un estilo propio del pack (no uno de los cuatro de serie), de cuál
    /// de serie hereda el comportamiento (`borderless`, `extended`,
    /// `classic` o `fullArt`): lo que el motor decide por el estilo (esquinas
    /// redondeadas, símbolo del paisaje…) y a qué estilo cae si el pack no
    /// está. Sin decirlo, `classic`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    /// Variantes que elige el usuario (id → nombre por idioma): encienden las
    /// capas con `si.variante` y, si hay un layout con su mismo id, ese.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[serde(rename = "variantes")]
    pub variants: BTreeMap<String, BTreeMap<String, String>>,
    /// Layouts que se eligen por la carta (la primera regla que se cumpla):
    /// `[{"si": {"tipo": ["land"], "basica": false}, "layout": "noBasica"}]`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(rename = "layoutSi")]
    pub layout_rules: Vec<LayoutRule>,
}

/// Un layout del estilo que toca cuando la carta cumple una condición.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutRule {
    #[serde(rename = "si")]
    pub when: Condition,
    pub layout: String,
}

/// Los estilos de serie (los de `DesignStyle`).
pub const STOCK_STYLES: &[&str] = &["borderless", "extended", "classic", "fullArt"];

/// La ventana de la ilustración (mm).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtWindow {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    #[serde(rename = "radio")]
    pub radius: f32,
    /// Solo las esquinas de abajo (las de arriba son las de la carta).
    #[serde(default)]
    #[serde(rename = "soloAbajo")]
    pub bottom_only: bool,
    /// Zonas (mm: `[x, y, ancho, alto]`) donde la curva de la ventana viene
    /// dibujada en una capa de imagen: con un radio en los ajustes finos, ahí
    /// se vuelve a pintar la ilustración (o el negro) encima de las capas,
    /// para que la esquina quede con ese radio, mayor o menor.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(rename = "repintar")]
    pub repaint: Vec<[f32; 4]>,
    /// Tras cuántas capas se repinta (para no tapar las de encima, como la
    /// caja de F/R). Sin decirlo, tras todas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "repintarTras")]
    pub repaint_after: Option<usize>,
}

fn default_radius() -> f32 {
    3.0
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

/// El `pack.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackDef {
    pub id: String,
    #[serde(rename = "nombre")]
    pub name: String,
    pub version: u32,
    #[serde(rename = "paletas")]
    pub palettes: BTreeMap<String, PaletteDef>,
    #[serde(rename = "letras")]
    pub fonts: BTreeMap<String, FontDef>,
    #[serde(rename = "estilos")]
    pub styles: BTreeMap<String, StyleDef>,
    /// Layouts completos que valen para cualquier estilo (saga, batalla,
    /// plano…): se usan cuando el estilo no trae el suyo en `layouts`.
    #[serde(default)]
    pub layouts: BTreeMap<String, StyleDef>,
    /// Qué se pone en `{color}` de las capas PNG para cada paleta (`W`,
    /// `gold`…). Lo que no se diga: `W U B R G`, `M`, `A`, `L` y `C`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[serde(rename = "colores")]
    pub colors: BTreeMap<String, String>,
    /// De dónde salen las imágenes, para decirlo en la app.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "origen")]
    pub origin: Option<String>,
    /// Cómo se reescalan sus capas PNG si la capa no dice otra cosa
    /// (`pixel` para un pack de pixel art).
    #[serde(default)]
    #[serde(rename = "escalado")]
    pub scaling: Scaling,
    /// Símbolos propios (código sin llaves → ruta de un SVG o PNG del pack):
    /// tapan a los de Scryfall en el coste y en el texto (`"W"`, `"2"`,
    /// `"T"`…). Los que no trae, los de Scryfall.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[serde(rename = "simbolos")]
    pub symbols: BTreeMap<String, String>,
    /// Las etiquetas de la línea de tipo (hueco `etiqueta`), por valor.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[serde(rename = "etiquetas")]
    pub labels: BTreeMap<String, LabelDef>,
    /// Los colores (y la imagen de la de lealtad) de las insignias.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "insignias")]
    pub badges: Option<BadgesDef>,
    /// Colores dentro de las reglas: lo marcado con `[[…]]` y las palabras de
    /// habilidad. Sin ellos, todo del color normal (y sin las marcas).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "coloresTexto")]
    pub text_colors: Option<TextColors>,
    /// Caracteres que su letra no tiene y por cuáles se cambian al escribir
    /// con este pack (`{"—": "-"}`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[serde(rename = "sustituir")]
    pub substitutions: BTreeMap<String, String>,
    /// El pie de fábrica de este pack por idioma (`es`, `en`), con las mismas
    /// claves que el de las colecciones (`{num}`, `{set}`…). Solo cuando la
    /// colección no pone uno propio.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[serde(rename = "plantillaPie")]
    pub footer_template: BTreeMap<String, String>,
    /// Separación entre los símbolos del coste, en proporción a su lado (de
    /// partida, 0,05).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "separacionCoste")]
    pub cost_spacing: Option<f32>,
    /// El estilo propio que hace de estilo de serie cuando el pack no trae el
    /// que pide la carta (ver `Pack::propio_para`). Sin decirlo, el primero
    /// (por id) de los que se basan en ese estilo de serie.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "estiloPorDefecto")]
    pub default_style: Option<String>,
}

/// Los colores de texto de las reglas de un pack.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextColors {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "resalte")]
    pub highlight: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "habilidad")]
    pub ability: Option<String>,
}

/// Un pack cargado: la definición y sus ficheros.
#[derive(Debug, Clone)]
pub struct Pack {
    pub def: PackDef,
    pub files: BTreeMap<String, String>,
    /// Los PNG de las capas de imagen, tal cual (se decodifican al usarlos).
    pub images: BTreeMap<String, Arc<Vec<u8>>>,
    /// Huella de todo el pack (entra en la huella del render).
    pub fingerprint: String,
    /// Sus símbolos propios, ya cargados (si trae).
    pub symbols: Option<Arc<super::symbols::CustomSymbols>>,
}

/// Los huecos que todo estilo tiene que tener.
pub const REQUIRED_SLOTS: &[&str] = &["titulo", "tipo", "reglas", "pie"];
/// Las paletas que el motor elige solo.
pub const PALETTES: &[&str] = &[
    "W",
    "U",
    "B",
    "R",
    "G",
    "gold",
    "artifact",
    "land",
    "colorless",
];
/// Los papeles de letra.
pub const ROLES: &[&str] = &["titulo", "tipo", "reglas", "fr", "pie", "cinta"];

/// ¿`#rgb`, `#rrggbb` o `#rrggbbaa`?
pub fn is_valid_color(c: &str) -> bool {
    let Some(h) = c.strip_prefix('#') else {
        return false;
    };
    matches!(h.len(), 3 | 6 | 8) && h.chars().all(|c| c.is_ascii_hexdigit())
}

/// Un color `#rrggbb[aa]` a RGBA.
pub fn rgba(c: &str) -> Option<[u8; 4]> {
    let h = c.strip_prefix('#')?;
    let n = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
    match h.len() {
        3 => {
            let d = |i: usize| u8::from_str_radix(&h[i..=i].repeat(2), 16).ok();
            Some([d(0)?, d(1)?, d(2)?, 255])
        }
        6 => Some([n(0)?, n(2)?, n(4)?, 255]),
        8 => Some([n(0)?, n(2)?, n(4)?, n(6)?]),
        _ => None,
    }
}

impl Pack {
    /// Carga y valida un pack desde sus ficheros (ruta relativa → contenido).
    pub fn load(files: BTreeMap<String, String>) -> Result<Pack, PackError> {
        Pack::load_with_images(files, BTreeMap::new())
    }

    /// Como `cargar`, con los PNG de las capas de imagen.
    pub fn load_with_images(
        files: BTreeMap<String, String>,
        images: BTreeMap<String, Arc<Vec<u8>>>,
    ) -> Result<Pack, PackError> {
        let json = files
            .get("pack.json")
            .ok_or_else(|| PackError::MissingFile("pack.json".into()))?;
        let def: PackDef =
            serde_json::from_str(json).map_err(|e| PackError::Json(e.to_string()))?;
        if def.version == 0 || def.version > PACK_VERSION {
            return Err(PackError::Version(def.version));
        }
        for (name, p) in &def.palettes {
            for c in [&p.light, &p.mid, &p.dark, &p.tint, &p.text_box, &p.ink] {
                if !is_valid_color(c) {
                    return Err(PackError::Color(format!("{name}: {c}")));
                }
            }
        }
        for p in PALETTES {
            if !def.palettes.contains_key(*p) {
                return Err(PackError::Color(format!("falta la paleta {p}")));
            }
        }
        // Los fondos de las etiquetas y la imagen de la insignia de lealtad.
        let requested_images = def
            .labels
            .values()
            .map(|e| &e.background)
            .filter(|f| f.ends_with(".png"))
            .chain(def.badges.iter().flat_map(|i| i.loyalty_png.iter()));
        for path in requested_images {
            if !images.contains_key(path) {
                return Err(PackError::MissingFile(path.clone()));
            }
        }
        for e in def.labels.values() {
            for c in std::iter::once(&e.background)
                .filter(|f| !f.ends_with(".png"))
                .chain(e.color.iter())
            {
                if !is_valid_color(c) {
                    return Err(PackError::Color(c.clone()));
                }
            }
        }
        if let Some(d) = &def.default_style {
            if !def.styles.contains_key(d) || STOCK_STYLES.contains(&d.as_str()) {
                return Err(PackError::Json(format!(
                    "el estilo por defecto no es un estilo propio del pack: {d}"
                )));
            }
        }
        for (name, e) in &def.styles {
            if let Some(b) = &e.base {
                if !STOCK_STYLES.contains(&b.as_str()) {
                    return Err(PackError::Json(format!(
                        "el estilo {name} tiene una base que no existe: {b}"
                    )));
                }
            }
            for h in REQUIRED_SLOTS {
                if !e.slots.contains_key(*h) {
                    return Err(PackError::MissingSlot {
                        style: name.clone(),
                        slot: (*h).into(),
                    });
                }
            }
            let layers = e
                .layers
                .iter()
                .chain(e.background.iter())
                .chain(e.layouts.values().flat_map(|l| l.layers.iter().flatten()))
                .chain(
                    e.layouts
                        .values()
                        .flat_map(|l| l.background.iter().flatten()),
                );
            for c in layers {
                check_layer(c, &def, &files, &images)?;
            }
            for h in e
                .slots
                .values()
                .chain(e.layouts.values().flat_map(|l| l.slots.values()))
            {
                if let Some(c) = &h.color {
                    if !c.starts_with("{{") && !is_valid_color(c) {
                        return Err(PackError::Color(c.clone()));
                    }
                }
            }
        }
        for (name, e) in &def.layouts {
            for c in &e.layers {
                check_layer(c, &def, &files, &images)?;
            }
            for h in e.slots.values() {
                if let Some(c) = &h.color {
                    if !c.starts_with("{{") && !is_valid_color(c) {
                        return Err(PackError::Color(format!("{name}: {c}")));
                    }
                }
            }
        }
        let mut h = Sha256::new();
        for (k, v) in &files {
            h.update(k.as_bytes());
            h.update([0]);
            h.update(v.as_bytes());
            h.update([0]);
        }
        for (k, v) in &images {
            h.update(k.as_bytes());
            h.update([0]);
            h.update(v.as_slice());
            h.update([0]);
        }
        // A un estilo de serie que no trae, un pack con estilos propios lo
        // pinta con uno suyo (`propio_para`; antes, con el de la casa): solo
        // las cartas de esos packs se vuelven a pintar.
        let missing_stock = STOCK_STYLES.iter().any(|s| !def.styles.contains_key(*s));
        let has_own_styles = def
            .styles
            .keys()
            .any(|id| !STOCK_STYLES.contains(&id.as_str()));
        if missing_stock && has_own_styles {
            h.update(b"|sustituto-propio");
        }
        let fingerprint = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
        let symbols = if def.symbols.is_empty() {
            None
        } else {
            let mut s = super::symbols::CustomSymbols::empty(def.scaling == Scaling::Pixel);
            for (code, path) in &def.symbols {
                let r = if path.ends_with(".svg") {
                    let svg = files
                        .get(path)
                        .ok_or_else(|| PackError::MissingFile(path.clone()))?;
                    s.load_svg(code, svg.as_bytes())
                } else {
                    let png = images
                        .get(path)
                        .ok_or_else(|| PackError::MissingFile(path.clone()))?;
                    s.load_png(code, png)
                };
                r.map_err(|e| PackError::Json(e.to_string()))?;
            }
            Some(Arc::new(s))
        };
        Ok(Pack {
            def,
            files,
            images,
            fingerprint,
            symbols,
        })
    }

    /// El pack de la casa, cargado una vez (para lo que un pack importado no
    /// trae: los layouts de la Fase 5 en packs de antes).
    pub fn shared_factory_default() -> Option<&'static Pack> {
        static FACTORY: std::sync::LazyLock<Option<Pack>> =
            std::sync::LazyLock::new(|| Pack::factory_default().ok());
        FACTORY.as_ref()
    }

    /// El pack de la casa, dentro de la app.
    pub fn factory_default() -> Result<Pack, PackError> {
        let files = BUILTIN
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();
        Pack::load(files)
    }

    /// Un layout completo del pack (`saga`, `batalla`…), si lo trae.
    pub fn layout(&self, name: &str) -> Option<&StyleDef> {
        self.def.layouts.get(name)
    }

    pub fn style(&self, name: &str) -> Result<&StyleDef, PackError> {
        self.def
            .styles
            .get(name)
            .ok_or_else(|| PackError::MissingStyle(name.into()))
    }

    /// El estilo propio con el que se pinta el estilo de serie `serie` si el
    /// pack no lo trae: uno que se base en él (el `estiloPorDefecto` si es de
    /// esos; si no, el primero por id) o, si ninguno, el `estiloPorDefecto`.
    /// Así un pack temático (Balatro) pinta siempre con sus marcos y no con
    /// los de la casa. `None` si el pack trae el de serie o no tiene propios.
    pub fn substitute_for(&self, stock_style: &str) -> Option<&str> {
        if self.def.styles.contains_key(stock_style) {
            return None;
        }
        let fallback = self.def.default_style.as_deref();
        let based: Vec<&str> = self
            .def
            .styles
            .iter()
            .filter(|(id, e)| {
                !STOCK_STYLES.contains(&id.as_str())
                    && e.base.as_deref().unwrap_or("classic") == stock_style
            })
            .map(|(id, _)| id.as_str())
            .collect();
        fallback
            .filter(|d| based.contains(d))
            .or_else(|| based.first().copied())
            .or(fallback)
    }
}

/// Una capa es SVG o PNG, y lo que nombra está en el pack (los PNG, para
/// cada color que puede tocar).
fn check_layer(
    c: &Layer,
    def: &PackDef,
    files: &BTreeMap<String, String>,
    images: &BTreeMap<String, Arc<Vec<u8>>>,
) -> Result<(), PackError> {
    if c.rules_box_tint {
        return if c.png.is_none() && c.svg.is_empty() && c.en.is_some() {
            Ok(())
        } else {
            Err(PackError::Json(
                "la caja de reglas va sola y con su zona".into(),
            ))
        };
    }
    // El trozo y la máscara son de los PNG, y no se mezclan con los tramos.
    if (c.from.is_some() || c.mask.is_some()) && (c.png.is_none() || c.slices.is_some()) {
        return Err(PackError::Json(
            "desde y mascara van en capas png sin tramos".into(),
        ));
    }
    if let Some(m) = &c.mask {
        if !images.contains_key(m) {
            return Err(PackError::MissingFile(m.clone()));
        }
    }
    match (&c.png, c.svg.is_empty()) {
        (None, false) => {
            if !files.contains_key(&c.svg) {
                return Err(PackError::MissingFile(c.svg.clone()));
            }
        }
        (Some(_), true) => {
            // Cada paleta y, si la ruta lleva `{color1}`/`{color2}`, cada color.
            let colors: Vec<Vec<String>> = std::iter::once(Vec::new())
                .chain(["W", "U", "B", "R", "G"].map(|c| vec![c.to_string()]))
                .collect();
            for key in PALETTES {
                for cs in &colors {
                    if let Some(path) = c.png_for(def, key, cs) {
                        if !images.contains_key(&path) {
                            return Err(PackError::MissingFile(path));
                        }
                    }
                }
            }
        }
        // Las dos o ninguna: no se sabe qué pintar.
        _ => return Err(PackError::Json("capa con svg y png, o sin ninguno".into())),
    }
    Ok(())
}

/// Rellena las variables `{{x}}` de una plantilla. Las que no están se
/// quedan vacías.
pub fn fill_template(template: &str, vars: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(template.len() + 256);
    let mut rest = template;
    while let Some(i) = rest.find("{{") {
        out.push_str(&rest[..i]);
        let after_open = &rest[i + 2..];
        match after_open.find("}}") {
            Some(f) => {
                let name = after_open[..f].trim();
                if let Some(expr) = name.strip_prefix('=') {
                    // `{{= 56.25 - subeCaja}}`: la cuenta con las variables
                    // que son números (la caja de reglas a medida).
                    let nums: BTreeMap<&str, f32> = vars
                        .iter()
                        .filter_map(|(k, v)| Some((k.as_str(), v.parse::<f32>().ok()?)))
                        .collect();
                    if let Ok(v) = evaluate(expr, &nums) {
                        out.push_str(&format!("{v}"));
                    }
                } else if let Some(v) = vars.get(name) {
                    out.push_str(v);
                }
                rest = &after_open[f + 2..];
            }
            None => {
                out.push_str(&rest[i..]);
                return out;
            }
        }
    }
    out.push_str(rest);
    out
}

macro_rules! file {
    ($ruta:literal) => {
        (
            $ruta,
            include_str!(concat!("../../assets/marcos/builtin/", $ruta)),
        )
    };
}

/// Los ficheros del pack de la casa.
const BUILTIN: &[(&str, &str)] = &[
    file!("pack.json"),
    file!("despejado/mascara.svg"),
    file!("despejado/corona.svg"),
    file!("despejado/titulo.svg"),
    file!("despejado/cinta.svg"),
    file!("despejado/reglas.svg"),
    file!("despejado/fr.svg"),
    file!("extendido/marco.svg"),
    file!("extendido/marco-alto.svg"),
    file!("extendido/cinta.svg"),
    file!("extendido/corona.svg"),
    file!("extendido/fr.svg"),
    file!("clasico/marco.svg"),
    file!("clasico/marco-alto.svg"),
    file!("clasico/cinta.svg"),
    file!("clasico/corona.svg"),
    file!("clasico/fr.svg"),
    file!("paisaje/franja.svg"),
    file!("layouts/saga.svg"),
    file!("layouts/mazmorra.svg"),
    file!("layouts/secuela-arriba.svg"),
    file!("layouts/secuela-abajo.svg"),
    file!("layouts/fusionar.svg"),
    file!("layouts/flip.svg"),
    file!("layouts/batalla.svg"),
    file!("layouts/plano.svg"),
    file!("layouts/plan.svg"),
    file!("layouts/vanguard.svg"),
];

/// El pack **«Original»**: los marcos de imagen de Card Conjurer. Aquí van
/// solo su definición y sus SVG; los PNG se descargan la primera vez que se
/// usan (la lista, con la huella de cada uno, en `ORIGINAL_IMAGENES`).
pub const ORIGINAL: &[(&str, &str)] = &[
    (
        "pack.json",
        include_str!("../../assets/marcos/original/pack.json"),
    ),
    (
        "cinta.svg",
        include_str!("../../assets/marcos/original/cinta.svg"),
    ),
    (
        "cubierta-corona.svg",
        include_str!("../../assets/marcos/original/cubierta-corona.svg"),
    ),
    (
        "sombra-pie.svg",
        include_str!("../../assets/marcos/original/sombra-pie.svg"),
    ),
    (
        "refuerzo-caja.svg",
        include_str!("../../assets/marcos/original/refuerzo-caja.svg"),
    ),
];

/// `{ commit, base, imagenes: { ruta: sha256 } }` del pack «Original».
pub const ORIGINAL_IMAGES: &str = include_str!("../../assets/marcos/original/imagenes.json");

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn layer_area_accepts_expressions() {
        let c: Layer = serde_json::from_str(
            r#"{"png": "caja.png", "en": {"x": 2, "y": "yTipo+1.5", "w": 59, "h": "80-yTipo"},
                "tramos": [1.6, 0.5]}"#,
        )
        .unwrap();
        let mut v = BTreeMap::new();
        v.insert("yTipo", 50.0);
        let z = c.en.as_ref().unwrap().evaluate(&v).unwrap();
        assert_eq!((z.x, z.y, z.w, z.h), (2.0, 51.5, 59.0, 30.0));
        assert_eq!(c.slices, Some([1.6, 0.5]));
        // Sin la variable (caja fija), error: la capa no se pinta.
        assert!(c.en.unwrap().evaluate(&BTreeMap::new()).is_err());
    }

    #[test]
    fn expressions() {
        let mut v = BTreeMap::new();
        v.insert("yTipo", 50.0);
        assert_eq!(evaluate("yTipo+1.5", &v).unwrap(), 51.5);
        assert_eq!(evaluate("yTipo - 2 + 0.5", &v).unwrap(), 48.5);
        assert_eq!(evaluate("-3", &v).unwrap(), -3.0);
        assert!(evaluate("yNada+1", &v).is_err());
        assert!(evaluate("", &v).is_err());
    }

    #[test]
    fn colors() {
        assert_eq!(rgba("#ff0080"), Some([255, 0, 128, 255]));
        assert_eq!(rgba("#fff"), Some([255, 255, 255, 255]));
        assert_eq!(rgba("#00000080"), Some([0, 0, 0, 128]));
        assert!(!is_valid_color("rojo"));
        assert!(!is_valid_color("#12345"));
    }

    #[test]
    fn templates() {
        let mut v = BTreeMap::new();
        v.insert("a".to_string(), "1".to_string());
        assert_eq!(fill_template("x{{a}}y{{ b }}z{{", &v), "x1yz{{");
        assert_eq!(fill_template("{{= 5.5 - a}} {{= 2 + b}}", &v), "4.5 ");
    }

    #[test]
    fn house_pack_loads_and_its_svgs_parse() {
        let p = Pack::factory_default().unwrap();
        for e in ["borderless", "extended", "classic", "fullArt"] {
            p.style(e).unwrap();
        }
        // Cada SVG, con sus variables de ejemplo, lo entiende usvg sin quejas.
        let vars = super::super::render::sample_vars();
        for (path, svg) in &p.files {
            if path.ends_with(".svg") {
                let s = fill_template(svg, &vars);
                resvg::usvg::Tree::from_str(&s, &resvg::usvg::Options::default())
                    .unwrap_or_else(|e| panic!("{path}: {e}"));
            }
        }
    }

    pub(crate) fn minimal() -> BTreeMap<String, String> {
        let p = Pack::factory_default().unwrap();
        p.files
    }

    /// Cambia el `pack.json` como JSON (no como texto: el formato da igual).
    pub(crate) fn with_json(
        f: &mut BTreeMap<String, String>,
        change: impl FnOnce(&mut serde_json::Value),
    ) {
        let mut v: serde_json::Value = serde_json::from_str(&f["pack.json"]).unwrap();
        change(&mut v);
        f.insert("pack.json".into(), serde_json::to_string(&v).unwrap());
    }

    #[test]
    fn each_error_gives_its_code() {
        let mut f = minimal();
        f.remove("despejado/corona.svg");
        assert_eq!(
            Pack::load(f).unwrap_err(),
            PackError::MissingFile("despejado/corona.svg".into())
        );

        let mut f = minimal();
        with_json(&mut f, |v| {
            v["estilos"]["borderless"]["huecos"]
                .as_object_mut()
                .unwrap()
                .remove("titulo");
        });
        assert_eq!(
            Pack::load(f).unwrap_err(),
            PackError::MissingSlot {
                style: "borderless".into(),
                slot: "titulo".into()
            }
        );

        let mut f = minimal();
        with_json(&mut f, |v| v["paletas"]["W"]["claro"] = "#zzzzzz".into());
        assert!(matches!(Pack::load(f).unwrap_err(), PackError::Color(_)));

        let mut f = minimal();
        with_json(&mut f, |v| v["version"] = 99.into());
        assert_eq!(Pack::load(f).unwrap_err(), PackError::Version(99));

        let mut f = minimal();
        f.insert("pack.json".into(), "{".into());
        assert!(matches!(Pack::load(f).unwrap_err(), PackError::Json(_)));
    }

    /// Un PNG de 2×2 de un color.
    fn png(c: [u8; 4]) -> Arc<Vec<u8>> {
        let img = image::RgbaImage::from_pixel(2, 2, image::Rgba(c));
        Arc::new(crate::imaging::encode::png(&img).unwrap())
    }

    /// El pack de la casa con una capa PNG por color en el despejado.
    pub(crate) type PngMap = BTreeMap<String, Arc<Vec<u8>>>;

    pub(crate) fn with_png() -> (BTreeMap<String, String>, PngMap) {
        let mut f = minimal();
        with_json(&mut f, |v| {
            v["estilos"]["borderless"]["capas"] = serde_json::json!([
                { "png": "marco{color}.png" },
                { "png": "fr-{color}.png", "en": { "x": 40, "y": 70, "w": 10, "h": 5 },
                  "colores": { "colorless": "c", "land": "c" }, "si": { "fr": true } }
            ]);
        });
        let mut im = BTreeMap::new();
        for l in ["W", "U", "B", "R", "G", "M", "A", "L", "C"] {
            im.insert(format!("marco{l}.png"), png([10, 20, 30, 255]));
        }
        for l in ["W", "U", "B", "R", "G", "M", "A", "c"] {
            im.insert(format!("fr-{l}.png"), png([200, 0, 0, 255]));
        }
        (f, im)
    }

    #[test]
    fn conditions_by_card_data() {
        let land = Facts {
            types: vec!["land".into()],
            basic: false,
            colors: 2,
            symbols: 0,
            ..Facts::default()
        };
        let when: Condition =
            serde_json::from_str(r#"{"tipo": ["land"], "basica": false, "colores": [2, 5]}"#)
                .unwrap();
        assert!(when.holds(&land));
        assert!(!when.holds(&Facts {
            basic: true,
            ..land.clone()
        }));
        assert!(!when.holds(&Facts {
            types: vec!["creature".into()],
            ..land.clone()
        }));
        let three: Condition = serde_json::from_str(r#"{"simbolos": [3, 3]}"#).unwrap();
        assert!(!three.holds(&land));
        assert!(three.holds(&Facts {
            symbols: 3,
            ..Facts::default()
        }));
        let text_box: Condition = serde_json::from_str(r#"{"caja": ["auto", "light"]}"#).unwrap();
        assert!(text_box.holds(&Facts {
            text_box: "light".into(),
            ..Facts::default()
        }));
        assert!(!text_box.holds(&Facts {
            text_box: "tint".into(),
            ..Facts::default()
        }));
        let textless: Condition = serde_json::from_str(r#"{"reglas": false}"#).unwrap();
        assert!(textless.holds(&Facts::default()));
        assert!(!textless.holds(&Facts {
            rules: true,
            ..Facts::default()
        }));
        let variant: Condition = serde_json::from_str(r#"{"variante": "sinDados"}"#).unwrap();
        assert!(!variant.holds(&Facts::default()));
        assert!(variant.holds(&Facts {
            variant: Some("sinDados".into()),
            ..Facts::default()
        }));
        // Sin pedir nada, vale siempre.
        assert!(Condition::default().holds(&Facts::default()));
    }

    #[test]
    fn fragment_and_mask_go_in_png_layers_and_mask_exists() {
        let probe = |layer: serde_json::Value| {
            let (mut f, im) = with_png();
            with_json(&mut f, |v| {
                v["estilos"]["borderless"]["capas"] = serde_json::json!([layer]);
            });
            Pack::load_with_images(f, im).map(|_| ())
        };
        let area = serde_json::json!({ "x": 0, "y": 0, "w": 10, "h": 10 });
        assert!(probe(serde_json::json!({ "png": "marco{color}.png", "desde": area })).is_ok());
        assert!(probe(serde_json::json!({ "svg": "despejado/fr.svg", "desde": area })).is_err());
        assert!(probe(
            serde_json::json!({ "png": "marco{color}.png", "desde": area, "tramos": [1, 1] })
        )
        .is_err());
        assert_eq!(
            probe(serde_json::json!({ "png": "marco{color}.png", "mascara": "no.png" })),
            Err(PackError::MissingFile("no.png".into()))
        );
        assert!(
            probe(serde_json::json!({ "png": "marco{color}.png", "mascara": "frW.png" })).is_err()
        );
        assert!(
            probe(serde_json::json!({ "png": "marco{color}.png", "mascara": "fr-W.png" })).is_ok()
        );
    }

    #[test]
    fn color_boxes_with_color1_and_color2() {
        let (f, im) = with_png();
        let p = Pack::load_with_images(f, im).unwrap();
        let layer = Layer {
            png: Some("cuadro{color1}-{color2}.png".into()),
            ..Layer::default()
        };
        let c = |v: &[&str]| -> Option<String> {
            let v: Vec<String> = v.iter().map(|s| s.to_string()).collect();
            layer.png_for(&p.def, "gold", &v)
        };
        assert_eq!(c(&["U", "R"]).as_deref(), Some("cuadroU-R.png"));
        assert_eq!(c(&["G"]).as_deref(), Some("cuadroG-G.png"));
        assert_eq!(c(&[]).as_deref(), Some("cuadroC-C.png"));
    }

    #[test]
    fn png_layers_per_color() {
        let (f, im) = with_png();
        let p = Pack::load_with_images(f, im).unwrap();
        let layers = &p.style("borderless").unwrap().layers;
        assert_eq!(
            layers[0].png_for(&p.def, "gold", &[]).as_deref(),
            Some("marcoM.png")
        );
        assert_eq!(
            layers[0].png_for(&p.def, "U", &[]).as_deref(),
            Some("marcoU.png")
        );
        assert_eq!(
            layers[1].png_for(&p.def, "land", &[]).as_deref(),
            Some("fr-c.png")
        );
        assert_eq!(
            layers[1].png_for(&p.def, "artifact", &[]).as_deref(),
            Some("fr-A.png")
        );
    }

    #[test]
    fn a_color_png_is_missing() {
        let (f, mut im) = with_png();
        im.remove("marcoL.png");
        assert_eq!(
            Pack::load_with_images(f, im).unwrap_err(),
            PackError::MissingFile("marcoL.png".into())
        );
    }

    #[test]
    fn layer_is_svg_or_png_not_both() {
        let (mut f, im) = with_png();
        with_json(&mut f, |v| {
            v["estilos"]["borderless"]["capas"][0]["svg"] = "despejado/titulo.svg".into();
        });
        assert!(matches!(
            Pack::load_with_images(f, im.clone()).unwrap_err(),
            PackError::Json(_)
        ));
        let (mut f, _) = with_png();
        with_json(&mut f, |v| {
            v["estilos"]["borderless"]["capas"][0] = serde_json::json!({});
        });
        assert!(Pack::load_with_images(f, im).is_err());
    }

    #[test]
    fn images_are_part_of_the_fingerprint() {
        let (f, im) = with_png();
        let a = Pack::load_with_images(f.clone(), im.clone()).unwrap();
        let mut im2 = im;
        im2.insert("marcoW.png".into(), png([1, 2, 3, 255]));
        let b = Pack::load_with_images(f, im2).unwrap();
        assert_ne!(a.fingerprint, b.fingerprint);
    }

    #[test]
    fn original_pack_is_valid_with_its_images() {
        let files: BTreeMap<String, String> = ORIGINAL
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();
        let list: serde_json::Value = serde_json::from_str(ORIGINAL_IMAGES).unwrap();
        let paths: Vec<String> = list["imagenes"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        let im: BTreeMap<String, Arc<Vec<u8>>> = paths
            .iter()
            .map(|r| (r.clone(), png([0, 0, 0, 255])))
            .collect();
        let p = Pack::load_with_images(files.clone(), im.clone()).unwrap();
        assert_eq!(p.def.id, "original");
        for e in ["borderless", "extended", "classic", "fullArt", "ficha"] {
            p.style(e).unwrap();
        }
        // La ficha es un estilo propio que hereda del despejado.
        let token = p.style("ficha").unwrap();
        assert_eq!(token.base.as_deref(), Some("borderless"));
        assert_eq!(token.name.len(), 15);
        // En el despejado, la barra del tipo y la caja van después del
        // repintado de la ventana: un radio propio repinta los lados también
        // junto a la barra del tipo (si no, queda la curva de la imagen como
        // una cuña negra) sin comerse sus extremos.
        let borderless = p.style("borderless").unwrap();
        let after_open = borderless
            .art_window
            .as_ref()
            .and_then(|v| v.repaint_after)
            .unwrap();
        let moved: Vec<usize> = borderless
            .layers
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                c.en.as_ref()
                    .is_some_and(|h| matches!(&h.y, NumExpr::Expr(y) if y.contains("yTipo")))
            })
            .map(|(i, _)| i)
            .collect();
        assert!(!moved.is_empty());
        assert!(
            moved.iter().all(|i| *i >= after_open),
            "{moved:?} < {after_open}"
        );
        // Las tierras básicas (paisaje) llevan el marco del pack, no el de la
        // casa: la barra de mármol, sin la franja oscura.
        let full_art = p.style("fullArt").unwrap();
        assert!(full_art.layers.iter().any(|c| c.png.is_some()));
        assert!(full_art
            .layers
            .iter()
            .all(|c| c.svg != "paisaje/franja.svg"));
        // Las flechas de nivel, claras como las impresas; las demás insignias,
        // las oscuras de siempre.
        let badges = p.def.badges.clone().unwrap();
        assert!(badges.level.is_some_and(|n| n.background.is_some()));
        assert!(badges.background.is_none());
        // La lista trae justo las que piden las capas: ni una de más ni de menos.
        let mut requested = std::collections::BTreeSet::new();
        for e in p.def.styles.values() {
            for c in &e.layers {
                for k in PALETTES {
                    requested.extend(c.png_for(&p.def, k, &[]));
                }
                requested.extend(c.mask.clone());
            }
        }
        let list: std::collections::BTreeSet<String> = paths.into_iter().collect();
        assert_eq!(requested, list);
        // Sin imágenes no carga.
        assert!(Pack::load(files).is_err());
    }
}
