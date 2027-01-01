import type { DeckCard } from "@/bindings/DeckCard";
import type { ParsedDecklist } from "@/bindings/ParsedDecklist";
import type { ParsedLine } from "@/bindings/ParsedLine";
import type { ResolvePhase } from "@/bindings/ResolvePhase";
import type { ResolveResult } from "@/bindings/ResolveResult";
import type { Section } from "@/bindings/Section";
import { markForTranslation } from "@/components/language-provider";
import { hasOwnCard, proxiesForList } from "@/features/own-card/actions";
import {
	applyReapplied,
	blurryCards,
	customCard,
	listToReapply,
	nameFromFile,
	withSharper,
} from "@/lib/cards";
import { insertCards } from "@/lib/deck-ops";
import { openForImport, remember } from "@/lib/dialogs";
import { call } from "@/lib/ipc";
import { runJob } from "@/lib/jobs";
import { useDeck } from "@/stores/deck-store";
import { isExperimental } from "@/stores/experimental-store";
import { useJob } from "@/stores/job-store";
import { useUi } from "@/stores/ui-store";

/**
 * What the list panel buttons do. They live outside the components so that the card menu and file
 * drag and drop use the same ones.
 */
export type T = (es: string, vars?: Record<string, string | number>) => string;

const PHASES: Record<ResolvePhase, string> = {
	lookup: markForTranslation("Looking up cards…"),
	language: markForTranslation("Finding the language…"),
	tokens: markForTranslation("Finding tokens…"),
	images: markForTranslation("Downloading images…"),
};

export const IMAGE_EXTENSIONS = ["png", "jpg", "jpeg", "webp"];

/** Resolves a list with the panel preferences. `null` if cancelled. */
export async function resolveDecklist(
	list: ParsedDecklist,
	t: T,
	options?: { addTokens?: boolean },
): Promise<ResolveResult | null> {
	const ui = useUi.getState();
	const job = useJob.getState();
	if (job.current) throw { code: "Busy", params: {} };
	job.start("resolve", t(PHASES.lookup));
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
				useJob.getState().advance(t(PHASES[p.progress.phase]), p.progress.done, p.progress.total),
		);
		useJob.getState().setId(jobId);
		const d = await finished;
		if (d.error) {
			if (d.error.code === "Cancelled") return null;
			throw d.error;
		}
		return d.result;
	} finally {
		useJob.getState().finish();
	}
}

export function cancelJob() {
	const a = useJob.getState().current;
	if (!a?.jobId) return;
	void call(a.kind === "export" ? "export_cancel" : "job_cancel", { jobId: a.jobId });
}

/** The sections of a list that are played. */
const PLAYED: ReadonlySet<Section> = new Set<Section>(["main", "commander", "companion"]);

/** The cards found and the proxies of the ones that were not, in the order of the list (what does not
 *  come from a line, the tokens, at the end). */
function inListOrder(
	lines: ParsedLine[],
	r: ResolveResult,
	made: DeckCard[],
	unresolved: ReadonlySet<number>,
): DeckCard[] {
	if (made.length === 0) return r.cards;
	const found = [...r.cards];
	const proxies = [...made];
	const out: DeckCard[] = [];
	for (const l of lines) {
		if (l.kind !== "card" || !l.included) continue;
		if (!unresolved.has(l.lineNo)) out.push(...found.splice(0, l.qty));
		else if (PLAYED.has(l.section)) out.push(...proxies.splice(0, l.qty));
	}
	return [...out, ...proxies, ...found];
}

const shortNames = (names: string[]) =>
	names.slice(0, 5).join(", ") + (names.length > 5 ? ` (+${names.length - 5})` : "");

function warnUnresolved(r: ResolveResult, t: T): string | null {
	if (r.unresolved.length === 0) return null;
	return t("Not found: {names}", { names: shortNames(r.unresolved.map((u) => u.name)) });
}

/**
 * “Load list” (replaces the cards) or “+ Add” (at the end). Returns the notice about the ones that
 * were not found, if any.
 */
export async function loadList(
	text: string,
	mode: "replace" | "add",
	t: T,
): Promise<string | null> {
	const list = await call("parse_decklist", { text: text });
	if (list.cardCount === 0) {
		useUi.getState().announce(t("The list has no cards"));
		return null;
	}
	const r = await resolveDecklist(list, t);
	if (!r) {
		useUi.getState().announce(t("Cancelled: nothing was changed"));
		return null;
	}
	const lineOf = new Map(list.lines.map((l) => [l.lineNo, l]));
	const missing = r.unresolved.flatMap((u) => {
		const l = lineOf.get(u.lineNo);
		return l ? [{ name: l.name, qty: l.qty, section: l.section }] : [];
	});
	// In an experimental deck, what does not exist yet goes in as a proxy with its name, to be filled
	// in; the rest (a sideboard, a maybeboard) is noted like in any other deck. One the deck already
	// had stays, whatever the deck is.
	const proxies = missing.filter(
		(m) => PLAYED.has(m.section) && (isExperimental() || hasOwnCard(m.name)),
	);
	const noted = missing.filter((m) => !proxies.includes(m));
	const { cards: made, blank } = await proxiesForList(
		proxies.map((m) => ({ name: m.name, copies: m.qty })),
		mode === "replace",
	);
	const loaded = inListOrder(
		list.lines,
		r,
		made,
		new Set(proxies.length > 0 ? r.unresolved.map((u) => u.lineNo) : []),
	);
	const deck = useDeck.getState();
	if (mode === "replace") {
		deck.apply(() => ({ cards: loaded }));
		useUi.getState().select([], null);
	} else {
		deck.setCards((c) => insertCards(c, loaded));
	}
	// What was not found is noted apart from the deck: a game may play it with only its name.
	if (deck.deck && (mode === "replace" || noted.length > 0))
		await call("deck_missing_note", {
			deck: deck.deck.id,
			lines: noted,
			replace: mode === "replace",
		});
	useUi
		.getState()
		.announce(
			mode === "replace"
				? t("{n} cards loaded", { n: loaded.length })
				: t("{n} cards added", { n: loaded.length }),
		);
	if (made.length > 0) {
		const rest = r.unresolved.filter((u) => {
			const l = lineOf.get(u.lineNo);
			return !l || !PLAYED.has(l.section);
		});
		const notices = [
			blank.length > 0
				? t("Not found, added as proxies to fill in: {names}", { names: shortNames(blank) })
				: null,
			warnUnresolved({ ...r, unresolved: rest }, t),
		].filter((x) => x !== null);
		return notices.length > 0 ? notices.join(". ") : null;
	}
	return warnUnresolved(r, t);
}

/** “Reapply language”: requests the unpinned cards again in the chosen language. */
export async function reapplyLanguage(t: T): Promise<string | null> {
	const deck = useDeck.getState().deck;
	if (!deck) return null;
	const { list, ids } = listToReapply(deck.cards);
	if (ids.length === 0) {
		useUi.getState().announce(t("There are no unlocked Scryfall cards"));
		return null;
	}
	const r = await resolveDecklist(list, t, { addTokens: false });
	if (!r) return null;
	useDeck.getState().setCards((c) =>
		applyReapplied(
			c,
			ids,
			r.cards,
			r.unresolved.map((u) => u.lineNo),
		),
	);
	useUi.getState().announce(t("Language reapplied to {n} cards", { n: r.cards.length }));
	return warnUnresolved(r, t);
}

/**
 * “Sharpen blurry images”: of the cards Scryfall only has in low resolution, the sharp image of
 * the same printing (Gatherer's). It changes nothing else, pinned cards included.
 */
export async function sharpenImages(t: T): Promise<string | null> {
	const blurry = blurryCards(useDeck.getState().deck?.cards ?? []);
	if (blurry.length === 0) return null;
	const job = useJob.getState();
	if (job.current) throw { code: "Busy", params: {} };
	job.start("resolve", t(PHASES.images));
	try {
		const { jobId, fin: finished } = await runJob(
			"resolve://progress",
			"sharpen://done",
			() => call("cards_sharpen", { ids: [...new Set(blurry.map((x) => x.id))] }),
			(p) => useJob.getState().advance(t(PHASES.images), p.progress.done, p.progress.total),
		);
		useJob.getState().setId(jobId);
		const d = await finished;
		if (d.error) throw d.error;
		const found = new Set(d.cards.map((c) => c.scryfallId));
		const n = blurry.filter((x) => found.has(x.id)).length;
		if (n === 0) return t("There is no sharper image of those cards");
		useDeck.getState().setCards((c) => withSharper(c, d.cards));
		useUi.getState().announce(t("{n} cards now have a sharp image", { n }));
		return null;
	} finally {
		useJob.getState().finish();
	}
}

/** Asks for images with the system dialog and puts them in the store. */
export async function chooseImages(t: T, multiple = true) {
	const paths = await openForImport({
		multiple: multiple,
		directory: false,
		title: t("Choose images"),
		filters: [{ name: t("Images"), extensions: IMAGE_EXTENSIONS }],
	});
	if (!paths || paths.length === 0) return null;
	const images = await call("blob_import_files", { paths: paths });
	return { paths: paths, images: images };
}

/** Creates custom cards from disk paths (dialog or drag and drop). */
export async function addCustomImages(paths: string[], t: T, en?: number) {
	if (paths[0]) remember("import", paths[0]);
	const images = await call("blob_import_files", { paths: paths });
	const fresh: DeckCard[] = images.map((img, i) => customCard(img, nameFromFile(paths[i])));
	useDeck.getState().setCards((c) => insertCards(c, fresh, en));
	useUi.getState().announce(t("{n} custom images added", { n: fresh.length }));
}

export async function uploadCustomCards(t: T) {
	const r = await chooseImages(t);
	if (!r) return;
	const fresh = r.images.map((img, i) => customCard(img, nameFromFile(r.paths[i])));
	useDeck.getState().setCards((c) => insertCards(c, fresh));
	useUi.getState().announce(t("{n} custom images added", { n: fresh.length }));
}

/** “Upload backs”: the first one becomes the deck's default back. */
export async function uploadCardBack(t: T) {
	const r = await chooseImages(t, false);
	const img = r?.images[0];
	if (!img) return;
	useDeck.getState().apply(() => ({ defaultBack: img }));
	useUi.getState().announce(t("Deck back changed"));
}

export async function genericCardBack(t: T) {
	const img = await call("blob_generic_back", {});
	useDeck.getState().apply(() => ({ defaultBack: img }));
	useUi.getState().announce(t("Generic back restored"));
}
