import type { DeckCard } from "@/bindings/DeckCard";
import type { ParsedDecklist } from "@/bindings/ParsedDecklist";
import type { ResolvePhase } from "@/bindings/ResolvePhase";
import type { ResolveResult } from "@/bindings/ResolveResult";
import { markForTranslation } from "@/components/language-provider";
import { applyReapplied, customCard, listToReapply, nameFromFile } from "@/lib/cards";
import { insertCards } from "@/lib/deck-ops";
import { openForImport, remember } from "@/lib/dialogs";
import { call } from "@/lib/ipc";
import { runJob } from "@/lib/jobs";
import { useDeck } from "@/stores/deck-store";
import { useJob } from "@/stores/job-store";
import { useUi } from "@/stores/ui-store";

/**
 * Lo que hacen los botones del panel de la lista. Viven fuera de los
 * componentes para que el menú de las cartas y el arrastre de ficheros usen
 * las mismas.
 */
export type T = (es: string, vars?: Record<string, string | number>) => string;

const PHASES: Record<ResolvePhase, string> = {
	lookup: markForTranslation("Buscando cartas…"),
	language: markForTranslation("Buscando el idioma…"),
	tokens: markForTranslation("Buscando tokens…"),
	images: markForTranslation("Descargando imágenes…"),
};

export const IMAGE_EXTENSIONS = ["png", "jpg", "jpeg", "webp"];

/** Resuelve una lista con las preferencias del panel. `null` si se canceló. */
export async function resolveDecklist(
	list: ParsedDecklist,
	t: T,
	options?: { addTokens?: boolean },
): Promise<ResolveResult | null> {
	const ui = useUi.getState();
	const job = useJob.getState();
	if (job.actual) throw { code: "Busy", params: {} };
	job.empezar("resolver", t(PHASES.lookup));
	try {
		const { jobId, fin: finished } = await runJob(
			"resolve://progress",
			"resolve://done",
			() =>
				call("resolve_decklist", {
					list: list,
					options: {
						lang: ui.lang,
						imagePolicy: ui.imagePolicy,
						addTokens: options?.addTokens ?? ui.addTokens,
					},
				}),
			(p) =>
				useJob.getState().avanzar(t(PHASES[p.progress.phase]), p.progress.done, p.progress.total),
		);
		useJob.getState().setId(jobId);
		const d = await finished;
		if (d.error) {
			if (d.error.code === "Cancelled") return null;
			throw d.error;
		}
		return d.result;
	} finally {
		useJob.getState().terminar();
	}
}

export function cancelJob() {
	const a = useJob.getState().actual;
	if (!a?.jobId) return;
	void call(a.tipo === "exportar" ? "export_cancel" : "job_cancel", { jobId: a.jobId });
}

function warnUnresolved(r: ResolveResult, t: T): string | null {
	if (r.unresolved.length === 0) return null;
	const names = r.unresolved
		.slice(0, 5)
		.map((u) => u.name)
		.join(", ");
	const more = r.unresolved.length > 5 ? ` (+${r.unresolved.length - 5})` : "";
	return t("Sin encontrar: {nombres}", { nombres: names + more });
}

/**
 * «Cargar lista» (reemplaza las cartas) o «+ Añadir» (al final). Devuelve el
 * aviso de las que no se encontraron, si hay.
 */
export async function loadList(
	text: string,
	mode: "reemplazar" | "anadir",
	t: T,
): Promise<string | null> {
	const list = await call("parse_decklist", { text: text });
	if (list.cardCount === 0) {
		useUi.getState().anunciar(t("La lista no tiene cartas"));
		return null;
	}
	const r = await resolveDecklist(list, t);
	if (!r) {
		useUi.getState().anunciar(t("Cancelado: no se ha cambiado nada"));
		return null;
	}
	const deck = useDeck.getState();
	if (mode === "reemplazar") {
		deck.aplicar(() => ({ cards: r.cards }));
		useUi.getState().seleccionar([], null);
	} else {
		deck.setCartas((c) => insertCards(c, r.cards));
	}
	useUi
		.getState()
		.anunciar(
			mode === "reemplazar"
				? t("{n} cartas cargadas", { n: r.cards.length })
				: t("{n} cartas añadidas", { n: r.cards.length }),
		);
	return warnUnresolved(r, t);
}

/** «Reaplicar idioma»: vuelve a pedir las cartas no fijadas en el idioma elegido. */
export async function reapplyLanguage(t: T): Promise<string | null> {
	const deck = useDeck.getState().deck;
	if (!deck) return null;
	const { lista: list, ids } = listToReapply(deck.cards);
	if (ids.length === 0) {
		useUi.getState().anunciar(t("No hay cartas de Scryfall sin fijar"));
		return null;
	}
	const r = await resolveDecklist(list, t, { addTokens: false });
	if (!r) return null;
	useDeck.getState().setCartas((c) =>
		applyReapplied(
			c,
			ids,
			r.cards,
			r.unresolved.map((u) => u.lineNo),
		),
	);
	useUi.getState().anunciar(t("Idioma reaplicado a {n} cartas", { n: r.cards.length }));
	return warnUnresolved(r, t);
}

/** Pide imágenes con el diálogo del sistema y las mete en el almacén. */
export async function chooseImages(t: T, multiple = true) {
	const paths = await openForImport({
		multiple: multiple,
		directory: false,
		title: t("Elegir imágenes"),
		filters: [{ name: t("Imágenes"), extensions: IMAGE_EXTENSIONS }],
	});
	if (!paths || paths.length === 0) return null;
	const images = await call("blob_import_files", { paths: paths });
	return { rutas: paths, imagenes: images };
}

/** Crea cartas propias a partir de rutas del disco (diálogo o arrastre). */
export async function addCustomImages(paths: string[], t: T, en?: number) {
	if (paths[0]) remember("importar", paths[0]);
	const images = await call("blob_import_files", { paths: paths });
	const fresh: DeckCard[] = images.map((img, i) => customCard(img, nameFromFile(paths[i])));
	useDeck.getState().setCartas((c) => insertCards(c, fresh, en));
	useUi.getState().anunciar(t("{n} imágenes propias añadidas", { n: fresh.length }));
}

export async function uploadCustomCards(t: T) {
	const r = await chooseImages(t);
	if (!r) return;
	const fresh = r.imagenes.map((img, i) => customCard(img, nameFromFile(r.rutas[i])));
	useDeck.getState().setCartas((c) => insertCards(c, fresh));
	useUi.getState().anunciar(t("{n} imágenes propias añadidas", { n: fresh.length }));
}

/** «Subir reversos»: el primero pasa a ser el reverso por defecto del deck. */
export async function uploadCardBack(t: T) {
	const r = await chooseImages(t, false);
	const img = r?.imagenes[0];
	if (!img) return;
	useDeck.getState().aplicar(() => ({ defaultBack: img }));
	useUi.getState().anunciar(t("Reverso del deck cambiado"));
}

export async function genericCardBack(t: T) {
	const img = await call("blob_generic_back", {});
	useDeck.getState().aplicar(() => ({ defaultBack: img }));
	useUi.getState().anunciar(t("Reverso genérico restablecido"));
}
