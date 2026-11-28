import { toast } from "sonner";
import type { CardMarker } from "@/bindings/CardMarker";
import type { DeckCard } from "@/bindings/DeckCard";
import type { FaceImage } from "@/bindings/FaceImage";
import { markForTranslation, standaloneTranslation } from "@/components/language-provider";
import { chooseImages, type T } from "@/features/decklist/actions";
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
 * Lo que se puede hacer con las cartas seleccionadas (menú contextual,
 * teclado y arrastre). Todo pasa por el store del deck: se autoguarda y se
 * deshace con Ctrl+Z.
 */

const cards = () => useDeck.getState().deck?.cards ?? [];

/** Las cartas sobre las que actúa un clic derecho en `id`: la selección si la incluye. */
export function targetIds(id: string): string[] {
	const sel = useUi.getState().seleccion;
	return sel.includes(id) ? sel : [id];
}

/** Abre «Añadir carta» para llenar un hueco en blanco: la carta entra en su sitio. */
export function addAtBlank(id: string) {
	const en = cards().findIndex((c) => c.id === id);
	useUi.getState().abrir({ tipo: "anadir", en: en < 0 ? undefined : en, hueco: id });
}

export function duplicateCards(ids: string[]) {
	useDeck.getState().setCartas((c) => duplicateInDeck(c, ids));
}

export function removeCards(ids: string[]) {
	if (ids.length === 0) return;
	useDeck.getState().setCartas((c) => removeEntries(c, ids));
	useUi.getState().seleccionar([], null);
	withUndo(markForTranslation("Cartas quitadas"));
}

/** Un aviso de algo que cambia mucho el deck, con su «Deshacer» a mano. */
function withUndo(text: string) {
	toast(standaloneTranslation(text), {
		action: {
			label: standaloneTranslation(markForTranslation("Deshacer")),
			onClick: () => useDeck.getState().deshacer(),
		},
	});
}

/**
 * El idioma de la imagen de las cartas propias (y de sus copias con la misma
 * imagen); `null` lo quita. Es el que cuenta en la Biblioteca, no el de la
 * carta vinculada.
 */
export function setImageLanguage(ids: string[], lang: string | null) {
	const cs = cards();
	const set = new Set(ids);
	const blobs = new Set(
		cs.filter((c) => set.has(c.id) && c.front).map((c) => c.front?.blob as string),
	);
	useDeck
		.getState()
		.setCartas((c) =>
			c.map((x) =>
				x.source.kind === "custom" && (set.has(x.id) || (x.front && blobs.has(x.front.blob)))
					? { ...x, meta: { ...x.meta, imageLang: lang ?? undefined } }
					: x,
			),
		);
}

/** Pone (o quita, con `null`) una marca fija a las cartas elegidas. */
export function markCards(ids: string[], mark: CardMarker | null) {
	useDeck
		.getState()
		.setCartas((c) => updateCards(c, ids, (x) => ({ ...x, marca: mark ?? undefined })));
}

export function pinCards(ids: string[], pin: boolean) {
	useDeck.getState().setCartas((c) => updateCards(c, ids, (x) => ({ ...x, locked: pin })));
}

/** Mueve el grupo una posición antes (-1) o después (+1). */
export function moveByOne(ids: string[], dir: -1 | 1) {
	const cs = cards();
	const set = new Set(ids);
	const indices = cs.flatMap((c, i) => (set.has(c.id) ? [i] : []));
	if (indices.length === 0) return;
	const rest = cs.length - indices.length;
	const start = indices[0] + dir;
	useDeck.getState().setCartas((c) => moveGroup(c, ids, Math.max(0, Math.min(rest, start))));
}

/** Mueve el grupo para que empiece en la posición `n` (1 = la primera). */
export function moveTo(ids: string[], n: number) {
	useDeck.getState().setCartas((c) => moveGroup(c, ids, n - 1));
}

/**
 * Soltar `ids` sobre la carta `destino`: si se arrastra hacia delante, quedan
 * detrás de ella; hacia atrás, delante. `null` = al final.
 */
export function dropOnto(ids: string[], destination: string | null) {
	const cs = cards();
	if (destination !== null && ids.includes(destination)) return;
	const set = new Set(ids);
	const rest = cs.filter((c) => !set.has(c.id));
	if (destination === null) {
		useDeck.getState().setCartas((c) => moveGroup(c, ids, rest.length));
		return;
	}
	const origin = cs.findIndex((c) => set.has(c.id));
	const targetIndex = cs.findIndex((c) => c.id === destination);
	const indexInRest = rest.findIndex((c) => c.id === destination);
	const pos = origin < targetIndex ? indexInRest + 1 : indexInRest;
	useDeck.getState().setCartas((c) => moveGroup(c, ids, pos));
}

/** Pone una imagen como frente: la carta pasa a ser propia. */
export function setFront(id: string, img: FaceImage, name?: string) {
	useDeck.getState().setCartas((c) =>
		updateCards(c, [id], (x) => ({
			...x,
			source: { kind: "custom" },
			front: img,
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
	const img = r?.imagenes[0];
	if (r && img) setFront(id, img, nameFromFile(r.rutas[0]));
}

/** Reemplaza el frente con un fichero arrastrado desde el sistema. */
export async function replaceWithFile(id: string, path: string) {
	const [img] = await call("blob_import_files", { paths: [path] });
	if (img) setFront(id, img, nameFromFile(path));
}

export async function changeBack(ids: string[], t: T) {
	const r = await chooseImages(t, false);
	const img = r?.imagenes[0];
	if (!img) return;
	useDeck
		.getState()
		.setCartas((c) => updateCards(c, ids, (x) => ({ ...x, back: { kind: "custom", image: img } })));
}

export function resetToDeckBack(ids: string[]) {
	useDeck
		.getState()
		.setCartas((c) =>
			updateCards(c, ids, (x) =>
				x.back.kind === "custom" ? { ...x, back: { kind: "deckDefault" } } : x,
			),
		);
}

/** «Auto ordenar» (en Rust): agrupa copias, quita huecos y respeta las fijadas. */
export async function autoArrange(t: T) {
	const cs = cards();
	const order = await call("arrange_cards", { cards: cs });
	const byId = new Map(cs.map((c) => [c.id, c]));
	const freshCards = order.flatMap((id) => {
		const c = byId.get(id);
		return c ? [c] : [];
	});
	useDeck.getState().setCartas(() => freshCards);
	useUi.getState().anunciar(t("Cartas ordenadas"));
	withUndo(markForTranslation("Cartas ordenadas"));
}

/** «+ Añadir página»: una página de huecos. */
export function addPage(perPage: number) {
	useDeck.getState().setCartas((c) => [...c, ...emptySlots(perPage)]);
}

/** Selección con Ctrl (añadir/quitar) y Mayús (tramo desde el ancla). */
export function selectWithClick(
	id: string,
	e: { ctrlKey: boolean; metaKey: boolean; shiftKey: boolean },
) {
	const ui = useUi.getState();
	const cs = cards();
	if (e.shiftKey && ui.ancla) {
		const a = cs.findIndex((c) => c.id === ui.ancla);
		const b = cs.findIndex((c) => c.id === id);
		if (a >= 0 && b >= 0) {
			const [i, j] = a < b ? [a, b] : [b, a];
			const span = cs.slice(i, j + 1).map((c) => c.id);
			const base = e.ctrlKey || e.metaKey ? ui.seleccion : [];
			ui.seleccionar([...new Set([...base, ...span])]);
			return;
		}
	}
	if (e.ctrlKey || e.metaKey) {
		const alreadySelected = ui.seleccion.includes(id);
		ui.seleccionar(
			alreadySelected ? ui.seleccion.filter((x) => x !== id) : [...ui.seleccion, id],
			id,
		);
		return;
	}
	ui.seleccionar([id], id);
}

export function cardById(id: string): DeckCard | undefined {
	return cards().find((c) => c.id === id);
}

/** Los formatos en que se guarda una carta; manda la extensión del nombre. */
const IMAGE_FORMATS = [
	{ name: "PNG", extensions: ["png"] },
	{ name: "JPEG", extensions: ["jpg", "jpeg"] },
	{ name: "WebP", extensions: ["webp"] },
	{ name: "TIFF", extensions: ["tif", "tiff"] },
	{ name: "BMP", extensions: ["bmp"] },
];

/**
 * «Exportar imagen…»: guarda una cara de la carta tal como saldría en el PDF
 * (a los PPP de la calidad del PDF y sin sangrado), en el formato de la
 * extensión que se elija.
 */
export async function exportImage(id: string, back: boolean, t: T) {
	const deck = useDeck.getState().deck;
	const card = deck?.cards.find((c) => c.id === id);
	if (!deck || !card) return;
	const base = (card.meta.name || t("carta")).replace(/[\\/:*?"<>|]+/g, " ").trim();
	const name = back ? `${base} (${t("reverso")})` : base;
	const destination = await saveForExport(
		{ title: t("Exportar imagen"), filters: IMAGE_FORMATS },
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
	useUi.getState().anunciar(t("Imagen guardada: {nombre}", { nombre: nameFromFile(path) }));
}

/** ¿Tiene reverso que guardar? (el propio, el de la otra cara o el del deck). */
export function hasBack(card: DeckCard): boolean {
	const deck = useDeck.getState().deck;
	return !!deck && backImage(card, deck) !== null;
}
