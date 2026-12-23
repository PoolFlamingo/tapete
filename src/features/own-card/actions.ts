import type { DeckCard } from "@/bindings/DeckCard";
import type { OwnName } from "@/bindings/OwnName";
import type { OwnPaint } from "@/bindings/OwnPaint";
import type { OwnSheet } from "@/bindings/OwnSheet";
import type { ReleasedCard } from "@/bindings/ReleasedCard";
import { isUnlinked, ownDataOf, ownKeyOf, usedNumbers } from "@/features/design/groups";
import { rememberedCollection } from "@/features/design/use-draft";
import { fetchCard } from "@/features/variants/fetch-card";
import { link } from "@/features/variants/link";
import { insertCards, newId, removeEntries } from "@/lib/deck-ops";
import { call } from "@/lib/ipc";
import { useDeck } from "@/stores/deck-store";
import { renameInList } from "./list-text";

/**
 * **Experimental cards of the open deck**: what the sheet, the list panel and «Is it out yet?» do.
 * Rust builds the card and paints its proxy; here it goes into the deck (one single «undo»).
 */

const cards = () => useDeck.getState().deck?.cards ?? [];

/** With what a new proxy is painted: the last collection used, as in the editor. */
function paint(): OwnPaint {
	const deck = useDeck.getState().deck;
	return {
		collection: rememberedCollection() ?? undefined,
		used: usedNumbers(deck?.cards ?? []),
		lang: deck?.settings.designLang ?? "en",
	};
}

/** The card and its copies: the ones with the same data or, without any, with the same image. */
export function copiesOf(all: DeckCard[], id: string): DeckCard[] {
	const card = all.find((c) => c.id === id);
	if (!card) return [];
	const key = ownKeyOf(card);
	const blob = card.front?.blob;
	return all.filter(
		(c) =>
			c.id === id ||
			(isUnlinked(c) &&
				(key !== null ? ownKeyOf(c) === key : !!blob && !c.ownData && c.front?.blob === blob)),
	);
}

/** Says which card `id` and its copies are. */
export async function writeCard(id: string, sheet: OwnSheet) {
	const before = copiesOf(cards(), id);
	const written = await call("own_card_write", { cards: before, sheet, paint: paint() });
	const byId = new Map(written.map((c) => [c.id, c]));
	const from = before[0]?.meta.name ?? "";
	const to = written[0]?.meta.name ?? "";
	const deck = useDeck.getState();
	deck.setCards((cs) => cs.map((c) => byId.get(c.id) ?? c));
	if (from !== to) {
		const text = useDeck.getState().deck?.decklistText ?? "";
		const renamed = renameInList(text, from, to);
		if (renamed !== text) deck.setWithoutHistory({ decklistText: renamed });
	}
}

/** Makes a new card; returns the id of the first copy. */
export async function createCard(
	sheet: OwnSheet,
	copies: number,
	where: { at?: number; slot?: string },
): Promise<string | null> {
	const fresh = await call("own_card_create", { sheet, copies, paint: paint() });
	useDeck
		.getState()
		.setCards((cs) =>
			insertCards(where.slot ? removeEntries(cs, [where.slot]) : cs, fresh, where.at),
		);
	return fresh[0]?.id ?? null;
}

/** A proxy with only its name for each copy of what a list names and was not found. */
const proxiesFor = (names: OwnName[]): Promise<DeckCard[]> =>
	names.length === 0 ? Promise.resolve([]) : call("own_cards_from_list", { names, paint: paint() });

const lower = (name: string) => name.trim().toLowerCase();

/** Is there an experimental card with that name in the open deck? */
export const hasOwnCard = (name: string) =>
	cards().some((c) => ownDataOf(c) && lower(c.meta.name) === lower(name));

/**
 * The cards of the names of a list that were not found, in its order. 🛑 One the deck already had
 * goes on as it was, with the data, the design and the image it was given: loading the list again
 * must not empty it. If the list `replaces` the cards, it is the same card; otherwise, a copy.
 * `blank`: the names of those still to be filled in.
 */
export async function proxiesForList(
	names: OwnName[],
	replaces: boolean,
): Promise<{ cards: DeckCard[]; blank: string[] }> {
	const had = new Map<string, DeckCard[]>();
	for (const c of cards()) {
		if (!ownDataOf(c)) continue;
		const key = lower(c.meta.name);
		had.set(key, [...(had.get(key) ?? []), c]);
	}
	const made = await proxiesFor(names.filter((n) => !had.has(lower(n.name))));
	const used = new Set<string>();
	const out: DeckCard[] = [];
	const blank = new Set<string>();
	for (const n of names) {
		const mine = had.get(lower(n.name));
		for (let i = 0; i < n.copies; i++) {
			const before = mine && (mine.find((c) => !used.has(c.id)) ?? mine[0]);
			const next = before ?? made.shift();
			if (!next) continue;
			const same = replaces || !before;
			out.push(same && !used.has(next.id) ? next : { ...next, id: newId() });
			used.add(next.id);
			if (!ownDataOf(next)?.faces[0]?.typeLine.en) blank.add(n.name);
		}
	}
	return { cards: out, blank: [...blank] };
}

/** The names, one per copy, with how many there are of each. */
export function countNames(names: string[]): OwnName[] {
	const n = new Map<string, number>();
	for (const x of names) n.set(x, (n.get(x) ?? 0) + 1);
	return [...n].map(([name, copies]) => ({ name, copies }));
}

/** The proxies of the cards that an earlier load of the list did not find. */
export async function createMissing(names: string[]): Promise<number> {
	const deck = useDeck.getState().deck;
	if (!deck) return 0;
	const fresh = await proxiesFor(countNames(names));
	useDeck.getState().setCards((cs) => insertCards(cs, fresh));
	// They are cards of the deck now: noted too, renaming one would count it twice.
	await call("deck_missing_note", { deck: deck.id, lines: [], replace: true });
	return fresh.length;
}

/** The names of the experimental cards of the deck, once each. */
export function ownNames(all: DeckCard[]): string[] {
	const names = all.filter((c) => ownDataOf(c)).map((c) => c.meta.name);
	return [...new Set(names)];
}

/** What is done with a card that is out: link it keeping its image or design, or change it for the
 *  official one. */
export type OnRelease = "keep" | "replace";

/** Links or changes the copies of an experimental card that is already out. */
export async function release(r: ReleasedCard, what: OnRelease) {
	const wanted = r.name.toLowerCase();
	const own = cards().filter((c) => ownDataOf(c) && c.meta.name.toLowerCase() === wanted);
	const [first] = own;
	if (!first) return;
	if (what === "keep") {
		// `link` takes the copies with the same image: once for each different one.
		const seen = new Set<string>();
		for (const c of own) {
			const image = c.front?.blob ?? c.id;
			if (seen.has(image)) continue;
			seen.add(image);
			await link(c.id, r.card.id);
		}
		return;
	}
	const official = await fetchCard(r.card);
	const ids = new Set(own.map((c) => c.id));
	useDeck.getState().setCards((cs) =>
		cs.map((c) =>
			ids.has(c.id)
				? {
						...official,
						id: c.id,
						locked: c.locked,
						mark: c.mark,
						back: c.back.kind === "custom" ? c.back : official.back,
					}
				: c,
		),
	);
}
