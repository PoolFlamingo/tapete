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

/** Puts the cards Rust returns into the deck, all at once. */
export function applyChanged(freshCards: DeckCard[]) {
	if (freshCards.length === 0) return;
	const byId = new Map(freshCards.map((c) => [c.id, c]));
	useDeck.getState().setCartas((cs) => cs.map((c) => byId.get(c.id) ?? c));
}

/** “Renumber”: the collection numbers following the deck order. */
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
					? t("{n} cards renumbered", { n: freshCards.length })
					: t("Numbering was already up to date"),
			);
	} catch (e) {
		toast.error(message(e));
	}
}

/**
 * Changes the language of the deck's designed cards and rebuilds their thumbnails (the sheet ones
 * are painted on saving the design, with the language at that time). In a language other than
 * Spanish or English, it is completed first: Rust downloads the fonts (Japanese, Korean, Chinese)
 * and the printing of each card missing that language.
 */
export async function setDesignLanguage(lang: DesignLang, t: T, message: (e: unknown) => string) {
	useDeck.getState().setAjustes((a) => ({ ...a, designLang: lang }));
	if (lang !== "es" && lang !== "en") await completeLanguage(lang, t, message);
	await rebuildThumbnails();
}

/**
 * The Rust job that completes `lang` on the deck's designed cards (or only on `ids`). What is done
 * enters the deck without history.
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
	const phase = t("Preparing the cards in {idioma}…", { idioma: name });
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
		// Without history: it is not a user change, and what was done goes in even if it was cancelled
		// halfway.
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
 * Rebuilds the thumbnails of the designs that have gone stale (a collection, a font, the pack…
 * changed). Called on opening a deck and on closing the collections and resources dialogs.
 */
export async function rebuildThumbnails() {
	const deck = useDeck.getState().deck;
	if (!deck?.cards.some((c) => c.design)) return;
	try {
		const freshCards = await call("design_rerender", {
			cards: deck.cards,
			lang: deck.settings.designLang,
		});
		// Without history: it is not a user change.
		useDeck.getState().refrescarCartas(deck.cards, freshCards);
	} catch {
		/* it will be redone next time */
	}
}
