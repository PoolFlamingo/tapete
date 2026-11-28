import type { CardLayout } from "@/bindings/CardLayout";
import type { DesignStyle } from "@/bindings/DesignStyle";
import type { DesignWarning } from "@/bindings/DesignWarning";
import type { OriginalName } from "@/bindings/OriginalName";
import type { Palette } from "@/bindings/Palette";
import { markForTranslation } from "@/components/language-provider";
import { languageInfo } from "@/lib/languages";

type T = (es: string, p?: Record<string, string | number>) => string;

export const STYLES: { value: DesignStyle; label: string }[] = [
	{ value: "borderless", label: markForTranslation("Borderless") },
	{ value: "extended", label: markForTranslation("Extended frame") },
	{ value: "classic", label: markForTranslation("Classic frame") },
	{ value: "fullArt", label: markForTranslation("Full art (basic lands)") },
];

export const PALETTES: { value: Palette; label: string; swatch: string }[] = [
	{ value: "W", label: markForTranslation("White"), swatch: "#e3dcc4" },
	{ value: "U", label: markForTranslation("Blue"), swatch: "#1f6fb5" },
	{ value: "B", label: markForTranslation("Black"), swatch: "#4a4446" },
	{ value: "R", label: markForTranslation("Red"), swatch: "#c0392b" },
	{ value: "G", label: markForTranslation("Green"), swatch: "#2f8a4a" },
	{ value: "gold", label: markForTranslation("Gold (multicolour)"), swatch: "#d9ab3c" },
	{ value: "artifact", label: markForTranslation("Artifact"), swatch: "#a9b0b7" },
	{ value: "land", label: markForTranslation("Land"), swatch: "#9a8461" },
	{ value: "colorless", label: markForTranslation("Colourless"), swatch: "#b5b5b5" },
];

export const ORIGINAL_NAMES: { value: OriginalName; label: string }[] = [
	{ value: "auto", label: markForTranslation("Whatever the collection says") },
	{ value: "ribbon", label: markForTranslation("On a ribbon under the title") },
	{ value: "footer", label: markForTranslation("In the footer") },
	{ value: "hidden", label: markForTranslation("Not shown") },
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
		case "noOfficialText":
			return t(
				"This card has no printing in the design language: its rules are the English text. You can write them by hand.",
			);
		case "textDoesNotFit":
			return t("The rules text doesn't fit even at the smallest size: {mm} mm too long.", {
				mm: Math.round(a.excess * 10) / 10,
			});
		case "titleShrunk":
			return a.slot === "tipo"
				? t("The type line didn't fit even squeezed, so the font was made smaller.")
				: t("The title didn't fit even squeezed, so the font was made smaller.");
		case "rulesEdited":
			// The language, by its own name and in parentheses: that way the sentence works in any
			// interface language.
			return t("Rules written by hand ({idioma}).", {
				idioma: languageInfo(a.lang).native,
			});
		case "missingName":
			return t("Missing themed name ({idioma}): the original is used.", {
				idioma: languageInfo(a.lang).native,
			});
		case "fontNotFound":
			return t("The font “{familia}” is missing: the built-in one is used.", {
				familia: a.family,
			});
		case "missingSymbols":
			return t(
				"Mana symbols are missing ({lista}). Download them in “Fonts, frames and symbols”.",
				{
					lista: a.symbols.join(", "),
				},
			);
		case "styleNotInPack":
			return t("The frame pack doesn't have the “{estilo}” style: its standard style is used.", {
				estilo: a.style,
			});
		case "packWithoutLayout":
			return t("The frame pack has no design for “{layout}”: the normal one is used.", {
				layout: a.layout,
			});
		case "unknownLayout":
			return t("A card type the app can't lay out yet ({layout}): the normal one is used.", {
				layout: a.layout,
			});
		case "collectionLost":
			return t("This card's collection no longer exists: the defaults are used.");
		case "noRibbon":
			return t("This style's frame has no ribbon: the original name goes in the footer.");
		case "missingFonts":
			return t("The {idioma} fonts are missing: without them, its characters show as boxes.", {
				idioma: languageInfo(a.lang).native,
			});
	}
}

/** The warnings that prevent calling the card good without looking at it. */
export function isSevere(a: DesignWarning): boolean {
	return a.kind === "textDoesNotFit" || a.kind === "missingSymbols" || a.kind === "missingFonts";
}

/**
 * How important a warning is: error (severe), warning (the frame or the text are degraded) or just
 * information.
 */
export type WarningLevel = "error" | "aviso" | "info";

export function warningLevel(a: DesignWarning): WarningLevel {
	if (isSevere(a)) return "error";
	return a.kind === "noOfficialText" || a.kind === "rulesEdited" ? "info" : "aviso";
}

/** What each layout is called in the editor. */
export const CARD_LAYOUTS: Record<CardLayout, string> = {
	normal: markForTranslation("Normal"),
	token: markForTranslation("Token"),
	planeswalker: markForTranslation("Planeswalker"),
	saga: markForTranslation("Saga"),
	class: markForTranslation("Class"),
	case: markForTranslation("Case"),
	split: markForTranslation("Split##split card"),
	fuse: markForTranslation("Split with Fuse"),
	aftermath: markForTranslation("Aftermath"),
	room: markForTranslation("Room"),
	adventure: markForTranslation("Adventure"),
	prepare: markForTranslation("Prepare"),
	flip: markForTranslation("Flip (Kamigawa)"),
	transform: markForTranslation("Transform (two faces)"),
	mdfc: markForTranslation("Modal double-faced"),
	battle: markForTranslation("Battle (two faces)"),
	meld: markForTranslation("Meld (two faces)"),
	reversible: markForTranslation("Reversible (two faces)"),
	doubleFacedToken: markForTranslation("Double-faced token"),
	leveler: markForTranslation("Leveler"),
	prototype: markForTranslation("Prototype"),
	mutate: markForTranslation("Mutate"),
	station: markForTranslation("Station"),
	emblem: markForTranslation("Emblem"),
	dungeon: markForTranslation("Dungeon"),
	plane: markForTranslation("Plane (large card)"),
	scheme: markForTranslation("Scheme (large card)"),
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
