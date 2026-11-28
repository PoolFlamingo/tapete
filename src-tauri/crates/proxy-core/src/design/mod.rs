//! **Diseño de cartas** (la 2.0): el motor que pinta una carta proxy a partir
//! de los datos de la carta real y de lo temático que pone el usuario.
//!
//! - `letras`: las letras cargadas (las de la casa y las importadas).
//! - `texto`: el texto enriquecido (reglas, sabor, símbolos) y su maquetación
//!   con `parley`, incluido el ajuste para que quepa.
//! - `simbolos`: los símbolos de maná (SVG de Scryfall) y cómo se pintan.
//! - `pintar`: pasar un bloque maquetado a píxeles con `tiny-skia`.
//!
//! Todo trabaja en píxeles de la imagen de salida: quien llama convierte de
//! milímetros con `px_por_mm`. Nada lee letras del sistema: solo las que se
//! cargan aquí, para que el resultado sea igual en cualquier equipo.

pub mod bodies;
pub mod compose;
pub mod draft;
pub mod effective;
pub mod emoji;
pub mod engine_texts;
pub mod fonts;
pub mod language_types;
pub mod layout_engine;
pub mod model;
pub mod pack;
pub mod paint;
pub mod render;
pub mod structure;
pub mod symbols;
pub mod text;

/// Lo que puede fallar al diseñar.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DesignError {
    #[error("el fichero no es una letra válida")]
    InvalidFont,
    #[error("símbolo dañado: {0}")]
    InvalidSymbol(String),
    #[error("lienzo de tamaño imposible")]
    Canvas,
}

/// Versión del motor de render: entra en la huella, así que subirla rehace
/// todos los renders de diseños.
pub const ENGINE_VERSION: u32 = 5;

/// Puntos tipográficos a milímetros.
pub const MM_PER_PT: f32 = 25.4 / 72.0;

/// Un color RGBA sin premultiplicar.
pub type Color = [u8; 4];
