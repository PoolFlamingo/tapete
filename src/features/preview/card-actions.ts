import { toast } from "sonner";
import type { CardMarker } from "@/bindings/CardMarker";
import type { DeckCard } from "@/bindings/DeckCard";
import type { FaceImage } from "@/bindings/FaceImage";
import { markForTranslation, standaloneTranslation } from "@/components/language-provider";
import { chooseImages, type T } from "@/features/decklist/actions";
import { designIsItsImage } from "@/features/design/groups";
import { backImage, nameFromFile } from "@/lib/cards";
import {
	duplicateCards as duplicateInDeck,
	emptySlots,
	moveGroup,
	removeEntries,
	updateCards,
} from "@/lib/deck-ops";
import { saveForExport } from "@/lib/dialogs";
import { call } from "@/lib/ipc";
import { useDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";

/**
 * What can be done with the selected cards (context menu, keyboard and drag and drop). Everything
 * goes through the deck store: it autosaves and is undone with Ctrl+Z.
 */

const cards = () => useDeck.getState().deck?.cards ?? [];

/** The cards a right click on `id` acts on: the selection if it includes it. */
export function targetIds(id: string): string[] {
	const sel = useUi.getState().selection;
	return sel.includes(id) ? sel : [id];
}

/** Opens “Add card” to fill a blank slot: the card goes into its place. */
export function addAtBlank(id: string) {
	const en = cards().findIndex((c) => c.id === id);
	useUi.getState().open({ kind: "add", at: en < 0 ? undefined : en, slot: id });
}

/** Opens the sheet of a new card made from nothing, for the blank slot `id`. */
export function createAtBlank(id: string) {
	const at = cards().findIndex((c) => c.id === id);
	useUi.getState().open({ kind: "ownCard", at: at < 0 ? undefined : at, slot: id });
}

export function duplicateCards(ids: string[]) {
	useDeck.getState().setCards((c) => duplicateInDeck(c, ids));
}

export function removeCards(ids: string[]) {
	if (ids.length === 0) return;
	useDeck.getState().setCards((c) => removeEntries(c, ids));
	useUi.getState().select([], null);
	withUndo(markForTranslation("Cards removed"));
}

/** A notice of something that changes the deck a lot, with its “Undo” at hand. */
function withUndo(text: string) {
	toast(standaloneTranslation(text), {
		action: {
			label: standaloneTranslation(markForTranslation("Undo")),
			onClick: () => useDeck.getState().undo(),
		},
	});
}

/**
 * The language of the image of custom cards (and of their copies with the same image); `null`
 * removes it. It is the one that counts in the Library, not that of the linked card.
 */
export function setImageLanguage(ids: string[], lang: string | null) {
	const cs = cards();
	const set = new Set(ids);
	const blobs = new Set(
		cs.filter((c) => set.has(c.id) && c.front).map((c) => c.front?.blob as string),
	);
	useDeck
		.getState()
		.setCards((c) =>
			c.map((x) =>
				x.source.kind === "custom" && (set.has(x.id) || (x.front && blobs.has(x.front.blob)))
					? { ...x, meta: { ...x.meta, imageLang: lang ?? undefined } }
					: x,
			),
		);
}

/** Sets (or removes, with `null`) a fixed mark on the chosen cards. */
export function markCards(ids: string[], mark: CardMarker | null) {
	useDeck
		.getState()
		.setCards((c) => updateCards(c, ids, (x) => ({ ...x, mark: mark ?? undefined })));
}

export function pinCards(ids: string[], pin: boolean) {
	useDeck.getState().setCards((c) => updateCards(c, ids, (x) => ({ ...x, locked: pin })));
}

/** Moves the group one position earlier (-1) or later (+1). */
export function moveByOne(ids: string[], dir: -1 | 1) {
	const cs = cards();
	const set = new Set(ids);
	const indices = cs.flatMap((c, i) => (set.has(c.id) ? [i] : []));
	if (indices.length === 0) return;
	const rest = cs.length - indices.length;
	const start = indices[0] + dir;
	useDeck.getState().setCards((c) => moveGroup(c, ids, Math.max(0, Math.min(rest, start))));
}

/** Moves the group so that it starts at position `n` (1 = the first one). */
export function moveTo(ids: string[], n: number) {
	useDeck.getState().setCards((c) => moveGroup(c, ids, n - 1));
}

/**
 * Dropping `ids` on the card `destination`: if dragged forwards, they end up behind it; backwards,
 * in front. `null` = at the end.
 */
export function dropOnto(ids: string[], destination: string | null) {
	const cs = cards();
	if (destination !== null && ids.includes(destination)) return;
	const set = new Set(ids);
	const rest = cs.filter((c) => !set.has(c.id));
	if (destination === null) {
		useDeck.getState().setCards((c) => moveGroup(c, ids, rest.length));
		return;
	}
	const origin = cs.findIndex((c) => set.has(c.id));
	const targetIndex = cs.findIndex((c) => c.id === destination);
	const indexInRest = rest.findIndex((c) => c.id === destination);
	const pos = origin < targetIndex ? indexInRest + 1 : indexInRest;
	useDeck.getState().setCards((c) => moveGroup(c, ids, pos));
}

/** Sets an image as the front: the card becomes a custom one. */
export function setFront(id: string, img: FaceImage, name?: string) {
	useDeck.getState().setCards((c) =>
		updateCards(c, [id], (x) => ({
			...x,
			source: { kind: "custom" },
			front: img,
			// A proxy made from nothing gets its photo: the image is that one now, not the design.
			design: designIsItsImage(x) ? undefined : x.design,
			edits: { ...x.edits, crop: { zoom: 1, offsetX: 0, offsetY: 0 }, rotation: "r0" },
			meta: {
				...x.meta,
				name: x.meta.name || name || "",
				imageStatus: null,
				langFallback: false,
			},
		})),
	);
}

export async function replaceImage(id: string, t: T) {
	const r = await chooseImages(t, false);
	const img = r?.images[0];
	if (r && img) setFront(id, img, nameFromFile(r.paths[0]));
}

/** Replaces the front with a file dragged from the system. */
export async function replaceWithFile(id: string, path: string) {
	const [img] = await call("blob_import_files", { paths: [path] });
	if (img) setFront(id, img, nameFromFile(path));
}

export async function changeBack(ids: string[], t: T) {
	const r = await chooseImages(t, false);
	const img = r?.images[0];
	if (!img) return;
	useDeck
		.getState()
		.setCards((c) => updateCards(c, ids, (x) => ({ ...x, back: { kind: "custom", image: img } })));
}

export function resetToDeckBack(ids: string[]) {
	useDeck
		.getState()
		.setCards((c) =>
			updateCards(c, ids, (x) =>
				x.back.kind === "custom" ? { ...x, back: { kind: "deckDefault" } } : x,
			),
		);
}

/** “Auto sort” (in Rust): groups copies, removes empty slots and respects pinned ones. */
export async function autoArrange(t: T) {
	const cs = cards();
	const order = await call("arrange_cards", { cards: cs });
	const byId = new Map(cs.map((c) => [c.id, c]));
	const freshCards = order.flatMap((id) => {
		const c = byId.get(id);
		return c ? [c] : [];
	});
	useDeck.getState().setCards(() => freshCards);
	useUi.getState().announce(t("Cards arranged"));
	withUndo(markForTranslation("Cards arranged"));
}

/** “+ Add page”: a page of empty slots. */
export function addPage(perPage: number) {
	useDeck.getState().setCards((c) => [...c, ...emptySlots(perPage)]);
}

/** Selection with Ctrl (add/remove) and Shift (range from the anchor). */
export function selectWithClick(
	id: string,
	e: { ctrlKey: boolean; metaKey: boolean; shiftKey: boolean },
) {
	const ui = useUi.getState();
	const cs = cards();
	if (e.shiftKey && ui.anchor) {
		const a = cs.findIndex((c) => c.id === ui.anchor);
		const b = cs.findIndex((c) => c.id === id);
		if (a >= 0 && b >= 0) {
			const [i, j] = a < b ? [a, b] : [b, a];
			const span = cs.slice(i, j + 1).map((c) => c.id);
			const base = e.ctrlKey || e.metaKey ? ui.selection : [];
			ui.select([...new Set([...base, ...span])]);
			return;
		}
	}
	if (e.ctrlKey || e.metaKey) {
		const alreadySelected = ui.selection.includes(id);
		ui.select(alreadySelected ? ui.selection.filter((x) => x !== id) : [...ui.selection, id], id);
		return;
	}
	ui.select([id], id);
}

export function cardById(id: string): DeckCard | undefined {
	return cards().find((c) => c.id === id);
}

/** The formats a card can be saved in; the file name extension decides. */
const IMAGE_FORMATS = [
	{ name: "PNG", extensions: ["png"] },
	{ name: "JPEG", extensions: ["jpg", "jpeg"] },
	{ name: "WebP", extensions: ["webp"] },
	{ name: "TIFF", extensions: ["tif", "tiff"] },
	{ name: "BMP", extensions: ["bmp"] },
];

/**
 * “Export image…”: saves one face of the card as it would come out in the PDF (at the PDF quality's
 * DPI and without bleed), in the format of the chosen extension.
 */
export async function exportImage(id: string, back: boolean, t: T) {
	const deck = useDeck.getState().deck;
	const card = deck?.cards.find((c) => c.id === id);
	if (!deck || !card) return;
	const base = (card.meta.name || t("card")).replace(/[\\/:*?"<>|]+/g, " ").trim();
	const name = back ? `${base} (${t("back")})` : base;
	const destination = await saveForExport(
		{ title: t("Export image"), filters: IMAGE_FORMATS },
		`${name}.png`,
	);
	if (!destination) return;
	const path = await call("card_export_image", {
		card: card,
		back: back,
		settings: deck.settings,
		deckBack: deck.defaultBack,
		path: destination,
	});
	useUi.getState().announce(t("Image saved: {name}", { name: nameFromFile(path) }));
}

/** Is there a back to save? (its own, the other face's or the deck's). */
export function hasBack(card: DeckCard): boolean {
	const deck = useDeck.getState().deck;
	return !!deck && backImage(card, deck) !== null;
}
