import type { CardId } from "@/bindings/CardId";
import { markForTranslation, standaloneTranslation } from "@/components/language-provider";
import { boardOf, useTable } from "@/stores/table-store";
import { actionTargets, perform, positions } from "./actions";
import { PINGS, pingAfterChoosing, QUICK_MESSAGES } from "./chat-logic";
import * as op from "./operations";
import { useScreen } from "./screen";
import { toggleResponse } from "./viewing";

/**
 * **The table's keyboard shortcuts**, in a single table (Playgroup's,
 * `inventario-playgroup.md` §17). Each applies in a context: with the mouse over
 * a card (or with cards chosen), over the library or on the whole table. The
 * menus show the key to the right of each option; `?` opens the whole list. The
 * test checks that no key is repeated in the same context.
 */

export type ShortcutContext = "card" | "library" | "table";

export type Shortcut = {
	context: ShortcutContext;
	/** As written in `KeyboardEvent.key` (with `Shift+` or `Ctrl+` in front). */
	keyName: string;
	name: string;
	run: (card: CardId | null) => void;
};

const withCard = (f: (id: CardId) => unknown) => (id: CardId | null) => {
	if (id !== null) void f(id);
};

/** Whose library is under the mouse: the big board's. */
const libraryOwner = () => boardOf(useTable.getState());

export const SHORTCUTS: Shortcut[] = [
	// ── Card (under the mouse or chosen) ──
	{
		context: "card",
		keyName: "t",
		name: markForTranslation("Tap / untap"),
		run: withCard(op.tap),
	},
	{
		context: "card",
		keyName: "r",
		name: markForTranslation("Transform"),
		run: withCard(op.transform),
	},
	{
		context: "card",
		keyName: "f",
		name: markForTranslation("Face down"),
		run: withCard(op.turnFaceDown),
	},
	{
		context: "card",
		keyName: "c",
		name: markForTranslation("Add counter"),
		run: withCard((id) => useScreen.getState().open({ kind: "counter", cards: actionTargets(id) })),
	},
	{
		context: "card",
		keyName: "+",
		name: markForTranslation("Add +1/+1"),
		run: withCard((id) => op.plusOne(id, 1)),
	},
	{
		context: "card",
		keyName: "=",
		name: markForTranslation("Add +1/+1"),
		run: withCard((id) => op.plusOne(id, 1)),
	},
	{
		context: "card",
		keyName: "-",
		name: markForTranslation("Remove +1/+1"),
		run: withCard((id) => op.plusOne(id, -1)),
	},
	{
		context: "card",
		keyName: "m",
		name: markForTranslation("Show to everyone / stop showing"),
		run: withCard(op.toggleShown),
	},
	{
		context: "card",
		keyName: "x",
		name: markForTranslation("Power and toughness"),
		run: withCard((id) => useScreen.getState().open({ kind: "pt", cards: actionTargets(id) })),
	},
	{
		context: "card",
		keyName: "g",
		name: markForTranslation("To graveyard"),
		run: withCard((id) => op.moveToZone(id, "graveyard")),
	},
	{
		context: "card",
		keyName: "h",
		name: markForTranslation("To hand"),
		run: withCard((id) => op.moveToZone(id, "hand")),
	},
	{
		context: "card",
		keyName: "e",
		name: markForTranslation("To exile"),
		run: withCard((id) => op.moveToZone(id, "exile")),
	},
	{
		context: "card",
		keyName: "Shift+E",
		name: markForTranslation("To exile face down"),
		run: withCard(op.exileFaceDown),
	},
	{
		context: "card",
		keyName: "s",
		name: markForTranslation("Shuffle into library"),
		run: withCard(op.shuffleIn),
	},
	{
		context: "card",
		keyName: "b",
		name: markForTranslation("Bottom of library"),
		run: withCard((id) => op.moveToZone(id, "library", positions.bottom)),
	},
	{
		context: "card",
		keyName: "i",
		name: markForTranslation("Inspect"),
		run: withCard(op.inspect),
	},
	{
		context: "card",
		keyName: "p",
		name: markForTranslation("Highlight"),
		run: withCard(op.toggleHighlight),
	},
	{
		context: "card",
		keyName: "a",
		name: markForTranslation("Attach to…"),
		run: withCard(op.startAttaching),
	},
	{
		context: "card",
		keyName: "d",
		name: markForTranslation("Attack / target"),
		run: withCard((id) => op.arrow(id)),
	},
	{
		context: "card",
		keyName: "o",
		name: markForTranslation("Take one from the pile"),
		run: withCard((id) => op.takeFromPile(id)),
	},
	// ── Library (with the mouse over it: the big board's, which over the network may
	// be someone else's, as in its menu) ──
	{
		context: "library",
		keyName: "d",
		name: markForTranslation("Draw"),
		run: () => op.drawCards(1, libraryOwner()),
	},
	{
		context: "library",
		keyName: "s",
		name: markForTranslation("Scry"),
		run: () => op.look("scry", "top", libraryOwner()),
	},
	{
		context: "library",
		keyName: "u",
		name: markForTranslation("Surveil"),
		run: () => op.look("surveil", "top", libraryOwner()),
	},
	{
		context: "library",
		keyName: "m",
		name: markForTranslation("Mill"),
		run: () => op.mill(1, libraryOwner()),
	},
	{
		context: "library",
		keyName: "e",
		name: markForTranslation("Exile the top card"),
		run: () => op.exileFromTop("normal", 1, libraryOwner()),
	},
	{
		context: "library",
		keyName: "Shift+E",
		name: markForTranslation("Exile the top card face down"),
		run: () => op.exileFromTop("faceDown", 1, libraryOwner()),
	},
	{
		context: "library",
		keyName: "v",
		name: markForTranslation("View library"),
		run: () => op.search("all", libraryOwner()),
	},
	{
		context: "library",
		keyName: "t",
		name: markForTranslation("Search for a card"),
		run: () => op.search("all", libraryOwner()),
	},
	{
		context: "library",
		keyName: "l",
		name: markForTranslation("Search for a land"),
		run: () => op.search("land", libraryOwner()),
	},
	{
		context: "library",
		keyName: "h",
		name: markForTranslation("Shuffle"),
		run: () => op.shuffle(libraryOwner()),
	},
	{
		context: "library",
		keyName: "o",
		name: markForTranslation("Look at the top card"),
		run: () => op.look("look", "top", libraryOwner()),
	},
	// ── Whole table ──
	{
		context: "table",
		keyName: "u",
		name: markForTranslation("Untap all"),
		run: () => op.untapAll(),
	},
	{
		context: "table",
		keyName: "Ctrl+z",
		name: markForTranslation("Undo"),
		run: () => op.undo(),
	},
	{
		context: "table",
		keyName: "Ctrl+y",
		name: markForTranslation("Redo"),
		run: () => op.redo(),
	},
	{
		context: "table",
		keyName: "Shift+R",
		name: markForTranslation("Respond / back to the turn"),
		run: () => void toggleResponse(),
	},
	{
		context: "table",
		keyName: "Ctrl+Enter",
		name: markForTranslation("Pass the turn"),
		run: () => op.passTurn(),
	},
	{
		context: "table",
		keyName: "Ctrl+a",
		name: markForTranslation("Select the whole battlefield"),
		run: () => {
			const m = useTable.getState();
			const me = m.me ?? 0;
			m.select(m.zones[`${me}:battlefield`]?.cards ?? []);
		},
	},
	{
		context: "table",
		keyName: "Ctrl+Shift+A",
		name: markForTranslation("Select by criteria"),
		run: () => {
			const m = useTable.getState();
			useScreen.getState().open({ kind: "select", player: m.me ?? 0, among: false });
		},
	},
	// ── Chat, quick messages and signals (handled by `chat.tsx`: key by physical code) ──
	{
		context: "table",
		keyName: "Enter",
		name: markForTranslation("Write in the chat"),
		run: () => useScreen.getState().setPanel("chat"),
	},
	...QUICK_MESSAGES.map(
		(a): Shortcut => ({
			context: "table",
			keyName: a.keyName,
			name: a.text,
			run: () => void perform({ type: "quickNotice", kind: a.kind }),
		}),
	),
	...PINGS.map(
		(s): Shortcut => ({
			context: "table",
			keyName: s.keyName,
			name: s.shortcut,
			run: () => {
				const m = useTable.getState();
				const me = m.me;
				if (me === null) return;
				const next = pingAfterChoosing(m.players[me]?.signal ?? null, s.signal);
				void perform({ type: "signal", signal: next });
			},
		}),
	),
	{
		context: "table",
		keyName: "Escape",
		name: markForTranslation("Clear selection"),
		run: () => {
			useTable.getState().select([]);
			useScreen.getState().setMode(null);
		},
	},
	{
		context: "table",
		keyName: "?",
		name: markForTranslation("Keyboard shortcuts"),
		run: () => useScreen.getState().open({ kind: "shortcuts" }),
	},
	{
		context: "table",
		keyName: "Shift+?",
		name: markForTranslation("Keyboard shortcuts"),
		run: () => useScreen.getState().open({ kind: "shortcuts" }),
	},
];

/** How an event's key is written in the table. */
export function keyOf(e: Pick<KeyboardEvent, "key" | "ctrlKey" | "metaKey" | "shiftKey">): string {
	const letter = e.key.length === 1 ? e.key.toLowerCase() : e.key;
	const mods =
		(e.ctrlKey || e.metaKey ? "Ctrl+" : "") +
		(e.shiftKey && e.key.length === 1 && /[a-z]/i.test(e.key) ? "Shift+" : "");
	// Shift with a letter is written with the uppercase letter.
	return mods.includes("Shift+") ? `${mods}${letter.toUpperCase()}` : `${mods}${letter}`;
}

/** An action's key to show it in a menu. */
export function shortcutKeyFor(context: ShortcutContext, name: string): string | undefined {
	const a = SHORTCUTS.find((x) => x.context === context && x.name === name);
	return a ? prettyKey(a.keyName) : undefined;
}

/** The Shift key as it is named in the interface language. */
const SHIFT = markForTranslation("Shift##key");

export function prettyKey(keyName: string): string {
	return keyName
		.replace(/(^|\+)([a-z])$/, (_, plus: string, letter: string) => plus + letter.toUpperCase())
		.replace("Shift+", () => `${standaloneTranslation(SHIFT)}+`);
}

/**
 * A key's shortcut: first the card's (if there is one under the mouse or
 * chosen), then the library's (with the mouse over it) and then the table's.
 * 1–9 over the library draws that many.
 */
export function shortcutFor(
	keyName: string,
	card: CardId | null,
	overLibrary: boolean,
): (() => void) | null {
	if (overLibrary && /^[1-9]$/.test(keyName))
		return () => void op.drawCards(Number(keyName), libraryOwner());
	const search = (c: ShortcutContext) =>
		SHORTCUTS.find((a) => a.context === c && a.keyName === keyName);
	const a =
		(card !== null ? search("card") : undefined) ??
		(overLibrary ? search("library") : undefined) ??
		search("table");
	if (!a) return null;
	return () => a.run(card);
}
