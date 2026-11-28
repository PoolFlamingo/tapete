import { toast } from "sonner";
import type { DeckCard } from "@/bindings/DeckCard";
import type { DesignLang } from "@/bindings/DesignLang";
import { call } from "@/lib/ipc";
import { runJob } from "@/lib/jobs";
import { languageInfo } from "@/lib/languages";
import { useDeck } from "@/stores/deck-store";
import { useJob } from "@/stores/job-store";
import { useUi } from "@/stores/ui-store";

type T = (es: string, p?: Record<string, string | number>) => string;

/** Pone las cartas que devuelve Rust en el deck, de una vez. */
export function applyChanged(freshCards: DeckCard[]) {
	if (freshCards.length === 0) return;
	const byId = new Map(freshCards.map((c) => [c.id, c]));
	useDeck.getState().setCartas((cs) => cs.map((c) => byId.get(c.id) ?? c));
}

/** «Renumerar»: los números de colección por el orden del deck. */
export async function renumber(t: T, message: (e: unknown) => string) {
	const deck = useDeck.getState().deck;
	if (!deck) return;
	try {
		const freshCards = await call("design_renumber", {
			cards: deck.cards,
			lang: deck.settings.designLang,
		});
		applyChanged(freshCards);
		useUi
			.getState()
			.anunciar(
				freshCards.length
					? t("{n} cartas renumeradas", { n: freshCards.length })
					: t("La numeración ya estaba al día"),
			);
	} catch (e) {
		toast.error(message(e));
	}
}

/**
 * Cambia el idioma de las cartas diseñadas del deck y rehace sus miniaturas
 * (las de la hoja se pintan al guardar el diseño, con el idioma de entonces).
 * En un idioma que no es el español ni el inglés, antes se completa: Rust
 * baja las letras (japonés, coreano, chino) y la impresión de cada carta a
 * la que le falte ese idioma.
 */
export async function setDesignLanguage(lang: DesignLang, t: T, message: (e: unknown) => string) {
	useDeck.getState().setAjustes((a) => ({ ...a, designLang: lang }));
	if (lang !== "es" && lang !== "en") await completeLanguage(lang, t, message);
	await rebuildThumbnails();
}

/**
 * El trabajo de Rust que completa `lang` en las cartas diseñadas del deck
 * (o solo en `ids`). Lo hecho entra en el deck sin historial.
 */
export async function completeLanguage(
	lang: DesignLang,
	t: T,
	message: (e: unknown) => string,
	ids?: Set<string>,
) {
	const deck = useDeck.getState().deck;
	if (!deck || useJob.getState().actual) return;
	const before = deck.cards;
	const designedCards = before.filter((c) => c.design && (!ids || ids.has(c.id)));
	const name = languageInfo(lang).nativo;
	const phase = t("Preparando las cartas en {idioma}…", { idioma: name });
	const notice = toast.loading(phase);
	const completed: DeckCard[] = [];
	const job = useJob.getState();
	job.empezar("idioma", phase);
	try {
		const { jobId, fin: end } = await runJob(
			"designlang://progress",
			"designlang://done",
			() => call("design_complete_lang", { cards: designedCards, lang }),
			(p) => {
				if (p.card) completed.push(p.card);
				useJob.getState().avanzar(phase, p.done, p.total);
				toast.loading(`${phase} ${p.done}/${p.total}`, { id: notice });
			},
		);
		useJob.getState().setId(jobId);
		const final = await end;
		// Sin historial: no es un cambio del usuario, y lo hecho entra aunque
		// se cancelara a medias.
		useDeck.getState().refrescarCartas(before, completed);
		if (final.error && final.error.code !== "Cancelled") toast.error(message(final.error));
	} catch (e) {
		toast.error(message(e));
	} finally {
		toast.dismiss(notice);
		useJob.getState().terminar();
	}
}

/**
 * Rehace las miniaturas de los diseños que se han quedado viejos (cambió una
 * colección, una letra, el pack…). Se llama al abrir un deck y al cerrar los
 * diálogos de colecciones y recursos.
 */
export async function rebuildThumbnails() {
	const deck = useDeck.getState().deck;
	if (!deck?.cards.some((c) => c.design)) return;
	try {
		const freshCards = await call("design_rerender", {
			cards: deck.cards,
			lang: deck.settings.designLang,
		});
		// Sin historial: no es un cambio del usuario.
		useDeck.getState().refrescarCartas(deck.cards, freshCards);
	} catch {
		/* se rehará la próxima vez */
	}
}
