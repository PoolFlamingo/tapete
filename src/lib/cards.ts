import type { CardMarker } from "@/bindings/CardMarker";
import type { Deck } from "@/bindings/Deck";
import type { DeckCard } from "@/bindings/DeckCard";
import type { FaceImage } from "@/bindings/FaceImage";
import type { ParsedDecklist } from "@/bindings/ParsedDecklist";
import type { ParsedLine } from "@/bindings/ParsedLine";
import type { SharperCard } from "@/bindings/SharperCard";
import { markForTranslation } from "@/components/language-provider";
import { ownDataOf } from "@/features/design/groups";
import { emptySlots, newId } from "./deck-ops";

/** What goes on the back of a card when printing double-sided (for “Show backs”). */
export function backImage(c: DeckCard, deck: Deck): FaceImage | null {
	if (c.back.kind === "dfc" || c.back.kind === "custom") return c.back.image;
	return deck.defaultBack;
}

/** A custom card from an uploaded image. */
export function customCard(img: FaceImage, name: string): DeckCard {
	const [base] = emptySlots(1);
	return {
		...base,
		id: newId(),
		source: { kind: "custom" },
		front: img,
		meta: { ...base.meta, name: name },
	};
}

/**
 * The card name a file gives: without folder or extension and without the numbering proxy
 * folders usually carry (“0001 - ”, “T003 - ”, “12. ”) or the trailing face or duplicate
 * marks (“(1)”, “~2”), like those “Export images” produces. If nothing is left, the name as
 * is.
 */
export function nameFromFile(path: string): string {
	const f = (path.split(/[\\/]/).pop() ?? path).replace(/\.[^.]+$/, "");
	const clean = f
		.replace(/^[A-Za-z]?\d{1,4}\s*[-–._]\s*/, "")
		.replace(/\s+(\(\d{1,2}\)|~\d+)$/, "")
		.trim();
	return clean || f.trim();
}

export type Badge = {
	text: string;
	tone: "info" | "notice" | "error" | "mark";
	help: string;
};

/** The fixed marks of a deck card (`DeckCard.marca`), with their text. */
export const MARKS: Record<CardMarker, { name: string; insignia: string; help: string }> = {
	variant: {
		name: markForTranslation("Design variant"),
		insignia: markForTranslation("VARIANT"),
		help: markForTranslation(
			"Another version of a card that's already in: one will be chosen. Only one of its copies counts for the deck.",
		),
	},
	optional: {
		name: markForTranslation("Optional"),
		insignia: markForTranslation("OPTIONAL"),
		help: markForTranslation("It may or may not go in: it doesn't count for the deck."),
	},
	sideboard: {
		name: markForTranslation("Sideboard"),
		insignia: markForTranslation("SIDEBOARD"),
		help: markForTranslation("From the sideboard: it doesn't count for the deck."),
	},
	copies: {
		name: markForTranslation("Copy (acts as a token)"),
		insignia: markForTranslation("COPY"),
		help: markForTranslation(
			"A card that acts as a token (the copy of a Clone, a shapeshifter…): it does not count for the deck and on the table it comes among the tokens.",
		),
	},
};

/** The badges drawn over a card (CUSTOM, ↩ EN, LOWRES…). */
export function cardBadges(c: DeckCard): Badge[] {
	const mark: Badge[] = c.mark
		? [{ text: MARKS[c.mark].insignia, tone: "mark", help: MARKS[c.mark].help }]
		: [];
	return [...mark, ...ownBadges(c)];
}

/** Written by hand: experimental or, with only its name, still to be filled in. */
function ownBadge(c: DeckCard): Badge | null {
	const data = ownDataOf(c);
	if (!data) return null;
	return data.faces[0]?.typeLine.en
		? {
				text: markForTranslation("EXPERIMENTAL"),
				tone: "info",
				help: markForTranslation("Experimental card: its data was written by hand"),
			}
		: {
				text: markForTranslation("NO DATA"),
				tone: "notice",
				help: markForTranslation(
					"Experimental card with only its name: fill in its data from its menu",
				),
			};
}

function ownBadges(c: DeckCard): Badge[] {
	const own = ownBadge(c);
	if (own) return [own];
	// A designed card is painted here: the Scryfall image matters do not apply.
	if (c.design)
		return [
			c.design.status === "ready"
				? {
						text: "PROXY",
						tone: "info",
						help: markForTranslation("Designed in the app, ready to print"),
					}
				: {
						text: markForTranslation("DRAFT"),
						tone: "notice",
						help: markForTranslation("Designed in the app, still a draft"),
					},
		];
	const out: Badge[] = [];
	if (c.source.kind === "custom")
		out.push(
			c.source.scryfallId
				? {
						text: "CUSTOM ↔",
						tone: "info",
						help: markForTranslation("Custom image linked to its Scryfall card"),
					}
				: c.source.external
					? {
							// A token Scryfall does not have (Cockatrice): also linked.
							text: "CUSTOM ↔",
							tone: "info",
							help: markForTranslation("Own image linked to a Cockatrice token"),
						}
					: { text: "CUSTOM", tone: "info", help: markForTranslation("Custom image") },
		);
	if (c.meta.langFallback)
		out.push({
			text: "↩ EN",
			tone: "notice",
			help: markForTranslation("Not available in the requested language: kept in English"),
		});
	const st = c.meta.imageStatus;
	if (st === "lowres")
		out.push({
			text: "LOWRES",
			tone: "notice",
			help: markForTranslation("Scryfall only has a low-resolution scan"),
		});
	if (st === "placeholder")
		out.push({
			text: "PLACEHOLDER",
			tone: "error",
			help: markForTranslation("Scryfall doesn't have the real image yet"),
		});
	if (st === "missing")
		out.push({
			text: "MISSING",
			tone: "error",
			help: markForTranslation("Scryfall has no image"),
		});
	return out;
}

/**
 * The list that asks Scryfall again for the unpinned cards, one line per copy, to change
 * their language (“Reapply language”). It also returns which card goes with each line.
 */
export function listToReapply(cards: DeckCard[]): {
	list: ParsedDecklist;
	ids: string[];
} {
	const lines: ParsedLine[] = [];
	const ids: string[] = [];
	for (const c of cards) {
		if (c.locked || c.source.kind !== "scryfall" || !c.meta.name) continue;
		ids.push(c.id);
		lines.push({
			lineNo: lines.length + 1,
			raw: c.meta.name,
			kind: "card",
			qty: 1,
			name: c.meta.name,
			set: c.meta.set,
			collector: c.meta.collectorNumber,
			foil: false,
			section: "main",
			included: true,
			error: null,
		});
	}
	return { list: { lines, cardCount: lines.length, invalidCount: 0 }, ids };
}

/** The cards whose image is blurry: Scryfall only has a small scan of their printing. */
export function blurryCards(cards: readonly DeckCard[]): { card: DeckCard; id: string }[] {
	return cards.flatMap((card) => {
		const { source, meta, design } = card;
		if (design || meta.imageStatus !== "lowres") return [];
		const ofScryfall = source.kind === "scryfall" || source.kind === "token";
		return ofScryfall ? [{ card, id: source.scryfallId }] : [];
	});
}

/** The same cards with the sharp images that were found: nothing else of them changes. */
export function withSharper(cards: DeckCard[], found: readonly SharperCard[]): DeckCard[] {
	const byId = new Map(found.map((f) => [f.scryfallId, f]));
	const blurry = new Map(blurryCards(cards).map((x) => [x.card.id, x.id]));
	return cards.map((c) => {
		const f = byId.get(blurry.get(c.id) ?? "");
		if (!f) return c;
		return {
			...c,
			front: f.front ?? c.front,
			back: f.back && c.back.kind === "dfc" ? { kind: "dfc", image: f.back } : c.back,
			meta: { ...c.meta, imageStatus: f.imageStatus, highres: true },
		};
	});
}

/**
 * Applies the result of “Reapply language”: each resolved line brings the new card in order;
 * unresolved ones (by line number) are skipped and the card stays as it was. Id, edits and
 * pinning are kept.
 */
export function applyReapplied(
	cards: DeckCard[],
	ids: string[],
	fresh: DeckCard[],
	unresolved: number[],
): DeckCard[] {
	const excluded = new Set(unresolved);
	const byId = new Map<string, DeckCard>();
	let k = 0;
	ids.forEach((id, i) => {
		if (excluded.has(i + 1)) return;
		const n = fresh[k++];
		if (n) byId.set(id, n);
	});
	return cards.map((c) => {
		const n = byId.get(c.id);
		if (!n) return c;
		const back = c.back.kind === "custom" ? c.back : n.back;
		return { ...n, id: c.id, edits: c.edits, locked: c.locked, mark: c.mark, back: back };
	});
}
