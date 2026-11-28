import type { CardLayout } from "@/bindings/CardLayout";
import type { DesignStyle } from "@/bindings/DesignStyle";
import type { DesignWarning } from "@/bindings/DesignWarning";
import type { OriginalName } from "@/bindings/OriginalName";
import type { Palette } from "@/bindings/Palette";
import { markForTranslation } from "@/components/language-provider";
import { languageInfo } from "@/lib/languages";

type T = (es: string, p?: Record<string, string | number>) => string;

export const STYLES: { valor: DesignStyle; etiqueta: string }[] = [
	{ valor: "borderless", etiqueta: markForTranslation("Borderless") },
	{ valor: "extended", etiqueta: markForTranslation("Extended frame") },
	{ valor: "classic", etiqueta: markForTranslation("Classic frame") },
	{ valor: "fullArt", etiqueta: markForTranslation("Full art (basic lands)") },
];

export const PALETTES: { valor: Palette; etiqueta: string; muestra: string }[] = [
	{ valor: "W", etiqueta: markForTranslation("White"), muestra: "#e3dcc4" },
	{ valor: "U", etiqueta: markForTranslation("Blue"), muestra: "#1f6fb5" },
	{ valor: "B", etiqueta: markForTranslation("Black"), muestra: "#4a4446" },
	{ valor: "R", etiqueta: markForTranslation("Red"), muestra: "#c0392b" },
	{ valor: "G", etiqueta: markForTranslation("Green"), muestra: "#2f8a4a" },
	{ valor: "gold", etiqueta: markForTranslation("Gold (multicolour)"), muestra: "#d9ab3c" },
	{ valor: "artifact", etiqueta: markForTranslation("Artifact"), muestra: "#a9b0b7" },
	{ valor: "land", etiqueta: markForTranslation("Land"), muestra: "#9a8461" },
	{ valor: "colorless", etiqueta: markForTranslation("Colourless"), muestra: "#b5b5b5" },
];

export const ORIGINAL_NAMES: { valor: OriginalName; etiqueta: string }[] = [
	{ valor: "auto", etiqueta: markForTranslation("Whatever the collection says") },
	{ valor: "ribbon", etiqueta: markForTranslation("On a ribbon under the title") },
	{ valor: "footer", etiqueta: markForTranslation("In the footer") },
	{ valor: "hidden", etiqueta: markForTranslation("Not shown") },
];

export const RARITIES: Record<string, string> = {
	common: markForTranslation("Common"),
	uncommon: markForTranslation("Uncommon"),
	rare: markForTranslation("Rare"),
	mythic: markForTranslation("Mythic"),
	special: markForTranslation("Special"),
	bonus: markForTranslation("Bonus"),
};

/** An engine warning, in words. */
export function warningText(a: DesignWarning, t: T): string {
	switch (a.kind) {
		case "sinTextoOficial":
			return t(
				"This card has no printing in the design language: its rules are the English text. You can write them by hand.",
			);
		case "textoNoCabe":
			return t("The rules text doesn't fit even at the smallest size: {mm} mm too long.", {
				mm: Math.round(a.sobra * 10) / 10,
			});
		case "tituloReducido":
			return a.hueco === "tipo"
				? t("The type line didn't fit even squeezed, so the font was made smaller.")
				: t("The title didn't fit even squeezed, so the font was made smaller.");
		case "reglasEditadas":
			// The language, by its own name and in parentheses: that way the sentence works in any
			// interface language.
			return t("Rules written by hand ({idioma}).", {
				idioma: languageInfo(a.lang).nativo,
			});
		case "faltaNombre":
			return t("Missing themed name ({idioma}): the original is used.", {
				idioma: languageInfo(a.lang).nativo,
			});
		case "letraNoEncontrada":
			return t("The font “{familia}” is missing: the built-in one is used.", {
				familia: a.familia,
			});
		case "faltanSimbolos":
			return t(
				"Mana symbols are missing ({lista}). Download them in “Fonts, frames and symbols”.",
				{
					lista: a.simbolos.join(", "),
				},
			);
		case "estiloNoEnElPack":
			return t("The frame pack doesn't have the “{estilo}” style: its standard style is used.", {
				estilo: a.estilo,
			});
		case "packSinLayout":
			return t("The frame pack has no design for “{layout}”: the normal one is used.", {
				layout: a.layout,
			});
		case "layoutDesconocido":
			return t("A card type the app can't lay out yet ({layout}): the normal one is used.", {
				layout: a.layout,
			});
		case "coleccionPerdida":
			return t("This card's collection no longer exists: the defaults are used.");
		case "sinCinta":
			return t("This style's frame has no ribbon: the original name goes in the footer.");
		case "faltanLetras":
			return t("The {idioma} fonts are missing: without them, its characters show as boxes.", {
				idioma: languageInfo(a.lang).nativo,
			});
	}
}

/** The warnings that prevent calling the card good without looking at it. */
export function isSevere(a: DesignWarning): boolean {
	return a.kind === "textoNoCabe" || a.kind === "faltanSimbolos" || a.kind === "faltanLetras";
}

/**
 * How important a warning is: error (severe), warning (the frame or the text are degraded) or just
 * information.
 */
export type WarningLevel = "error" | "aviso" | "info";

export function warningLevel(a: DesignWarning): WarningLevel {
	if (isSevere(a)) return "error";
	return a.kind === "sinTextoOficial" || a.kind === "reglasEditadas" ? "info" : "aviso";
}

/** What each layout is called in the editor. */
export const CARD_LAYOUTS: Record<CardLayout, string> = {
	normal: markForTranslation("Normal"),
	ficha: markForTranslation("Token"),
	planeswalker: markForTranslation("Planeswalker"),
	saga: markForTranslation("Saga"),
	clase: markForTranslation("Class"),
	caso: markForTranslation("Case"),
	partida: markForTranslation("Split##split card"),
	fusionar: markForTranslation("Split with Fuse"),
	secuela: markForTranslation("Aftermath"),
	habitacion: markForTranslation("Room"),
	aventura: markForTranslation("Adventure"),
	preparar: markForTranslation("Prepare"),
	flip: markForTranslation("Flip (Kamigawa)"),
	transformable: markForTranslation("Transform (two faces)"),
	mdfc: markForTranslation("Modal double-faced"),
	batalla: markForTranslation("Battle (two faces)"),
	meld: markForTranslation("Meld (two faces)"),
	reversible: markForTranslation("Reversible (two faces)"),
	fichaDosCaras: markForTranslation("Double-faced token"),
	leveler: markForTranslation("Leveler"),
	prototipo: markForTranslation("Prototype"),
	mutar: markForTranslation("Mutate"),
	estacion: markForTranslation("Station"),
	emblema: markForTranslation("Emblem"),
	mazmorra: markForTranslation("Dungeon"),
	plano: markForTranslation("Plane (large card)"),
	plan: markForTranslation("Scheme (large card)"),
	vanguard: markForTranslation("Vanguard (large card)"),
};

/** The rarity letter the engine puts if nobody changes it (`effective::rarity_letter`). */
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
