import type { CardLayout } from "@/bindings/CardLayout";
import type { DesignStyle } from "@/bindings/DesignStyle";
import type { DesignWarning } from "@/bindings/DesignWarning";
import type { OriginalName } from "@/bindings/OriginalName";
import type { Palette } from "@/bindings/Palette";
import { markForTranslation } from "@/components/language-provider";
import { languageInfo } from "@/lib/languages";

type T = (es: string, p?: Record<string, string | number>) => string;

export const STYLES: { valor: DesignStyle; etiqueta: string }[] = [
	{ valor: "borderless", etiqueta: markForTranslation("Despejado") },
	{ valor: "extended", etiqueta: markForTranslation("Enmarcado extendido") },
	{ valor: "classic", etiqueta: markForTranslation("Enmarcado clásico") },
	{ valor: "fullArt", etiqueta: markForTranslation("Paisaje (tierras básicas)") },
];

export const PALETTES: { valor: Palette; etiqueta: string; muestra: string }[] = [
	{ valor: "W", etiqueta: markForTranslation("Blanco"), muestra: "#e3dcc4" },
	{ valor: "U", etiqueta: markForTranslation("Azul"), muestra: "#1f6fb5" },
	{ valor: "B", etiqueta: markForTranslation("Negro"), muestra: "#4a4446" },
	{ valor: "R", etiqueta: markForTranslation("Rojo"), muestra: "#c0392b" },
	{ valor: "G", etiqueta: markForTranslation("Verde"), muestra: "#2f8a4a" },
	{ valor: "gold", etiqueta: markForTranslation("Oro (multicolor)"), muestra: "#d9ab3c" },
	{ valor: "artifact", etiqueta: markForTranslation("Artefacto"), muestra: "#a9b0b7" },
	{ valor: "land", etiqueta: markForTranslation("Tierra"), muestra: "#9a8461" },
	{ valor: "colorless", etiqueta: markForTranslation("Incoloro"), muestra: "#b5b5b5" },
];

export const ORIGINAL_NAMES: { valor: OriginalName; etiqueta: string }[] = [
	{ valor: "auto", etiqueta: markForTranslation("Lo que diga la colección") },
	{ valor: "ribbon", etiqueta: markForTranslation("En una cinta bajo el título") },
	{ valor: "footer", etiqueta: markForTranslation("En el pie") },
	{ valor: "hidden", etiqueta: markForTranslation("No se pone") },
];

export const RARITIES: Record<string, string> = {
	common: markForTranslation("Común"),
	uncommon: markForTranslation("Infrecuente"),
	rare: markForTranslation("Rara"),
	mythic: markForTranslation("Mítica"),
	special: markForTranslation("Especial"),
	bonus: markForTranslation("Bonus"),
};

/** Un aviso del motor, en palabras. */
export function warningText(a: DesignWarning, t: T): string {
	switch (a.kind) {
		case "sinTextoOficial":
			return t(
				"No hay impresión de esta carta en el idioma de diseño: sus reglas son el texto en inglés. Puedes escribirlas a mano.",
			);
		case "textoNoCabe":
			return t("El texto de reglas no cabe ni con la letra más pequeña: sobran {mm} mm.", {
				mm: Math.round(a.sobra * 10) / 10,
			});
		case "tituloReducido":
			return a.hueco === "tipo"
				? t("La línea de tipo no cabía ni estrechada y se ha reducido la letra.")
				: t("El título no cabía ni estrechado y se ha reducido la letra.");
		case "reglasEditadas":
			// El idioma, por su nombre propio y entre paréntesis: así la frase
			// vale en cualquier idioma de la interfaz.
			return t("Reglas escritas a mano ({idioma}).", {
				idioma: languageInfo(a.lang).nativo,
			});
		case "faltaNombre":
			return t("Falta el nombre temático ({idioma}): se usa el original.", {
				idioma: languageInfo(a.lang).nativo,
			});
		case "letraNoEncontrada":
			return t("La letra «{familia}» no está: se usa la de la casa.", { familia: a.familia });
		case "faltanSimbolos":
			return t("Faltan símbolos de maná ({lista}). Descárgalos en «Letras, marcos y símbolos».", {
				lista: a.simbolos.join(", "),
			});
		case "estiloNoEnElPack":
			return t("El pack de marcos no tiene el estilo «{estilo}»: se usa su estilo de serie.", {
				estilo: a.estilo,
			});
		case "packSinLayout":
			return t("El pack de marcos no tiene diseño para «{layout}»: se usa el normal.", {
				layout: a.layout,
			});
		case "layoutDesconocido":
			return t("Tipo de carta que la app aún no sabe maquetar ({layout}): se usa el normal.", {
				layout: a.layout,
			});
		case "coleccionPerdida":
			return t("La colección de esta carta ya no existe: se usan los valores de fábrica.");
		case "sinCinta":
			return t("El marco de este estilo no tiene cinta: el nombre original va en el pie.");
		case "faltanLetras":
			return t("Faltan las letras de {idioma}: sin ellas, sus caracteres salen como cuadrados.", {
				idioma: languageInfo(a.lang).nativo,
			});
	}
}

/** Los avisos que impiden dar la carta por buena sin mirarla. */
export function isSevere(a: DesignWarning): boolean {
	return a.kind === "textoNoCabe" || a.kind === "faltanSimbolos" || a.kind === "faltanLetras";
}

/** Cómo de importante es un aviso: error (grave), aviso (el marco o el texto se degradan) o solo información. */
export type WarningLevel = "error" | "aviso" | "info";

export function warningLevel(a: DesignWarning): WarningLevel {
	if (isSevere(a)) return "error";
	return a.kind === "sinTextoOficial" || a.kind === "reglasEditadas" ? "info" : "aviso";
}

/** Cómo se llama cada maquetación en el editor. */
export const CARD_LAYOUTS: Record<CardLayout, string> = {
	normal: markForTranslation("Normal"),
	ficha: markForTranslation("Ficha"),
	planeswalker: markForTranslation("Planeswalker"),
	saga: markForTranslation("Saga"),
	clase: markForTranslation("Clase"),
	caso: markForTranslation("Caso"),
	partida: markForTranslation("Partida"),
	fusionar: markForTranslation("Partida con Fusionar"),
	secuela: markForTranslation("Secuela"),
	habitacion: markForTranslation("Habitación"),
	aventura: markForTranslation("Aventura"),
	preparar: markForTranslation("Preparar"),
	flip: markForTranslation("Flip (Kamigawa)"),
	transformable: markForTranslation("Transformable (dos caras)"),
	mdfc: markForTranslation("Doble cara modal"),
	batalla: markForTranslation("Batalla (dos caras)"),
	meld: markForTranslation("Meld (dos caras)"),
	reversible: markForTranslation("Reversible (dos caras)"),
	fichaDosCaras: markForTranslation("Ficha de dos caras"),
	leveler: markForTranslation("Niveles (leveler)"),
	prototipo: markForTranslation("Prototipo"),
	mutar: markForTranslation("Mutar"),
	estacion: markForTranslation("Estación"),
	emblema: markForTranslation("Emblema"),
	mazmorra: markForTranslation("Mazmorra"),
	plano: markForTranslation("Plano (carta grande)"),
	plan: markForTranslation("Plan (carta grande)"),
	vanguard: markForTranslation("Vanguard (carta grande)"),
};

/** La letra de rareza que pone el motor si nadie la cambia (`efectivo::letra_rareza`). */
export function rarityLetterOf(rarity: string): string {
	const fonts: Record<string, string> = {
		common: "C",
		uncommon: "U",
		rare: "R",
		mythic: "M",
		bonus: "B",
	};
	return fonts[rarity] ?? "S";
}
