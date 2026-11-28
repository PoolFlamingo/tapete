import type { CardId } from "@/bindings/CardId";
import { markForTranslation } from "@/components/language-provider";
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

export type ShortcutContext = "carta" | "biblioteca" | "mesa";

export type Shortcut = {
	context: ShortcutContext;
	/** As written in `KeyboardEvent.key` (with `Mayús+` or `Ctrl+` in front). */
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
		context: "carta",
		keyName: "t",
		name: markForTranslation("Tap / untap"),
		run: withCard(op.tap),
	},
	{
		context: "carta",
		keyName: "r",
		name: markForTranslation("Transform"),
		run: withCard(op.transform),
	},
	{
		context: "carta",
		keyName: "f",
		name: markForTranslation("Face down"),
		run: withCard(op.turnFaceDown),
	},
	{
		context: "carta",
		keyName: "c",
		name: markForTranslation("Add counter"),
		run: withCard((id) =>
			useScreen.getState().open({ kind: "contador", cards: actionTargets(id) }),
		),
	},
	{
		context: "carta",
		keyName: "+",
		name: markForTranslation("Add +1/+1"),
		run: withCard((id) => op.plusOne(id, 1)),
	},
	{
		context: "carta",
		keyName: "=",
		name: markForTranslation("Add +1/+1"),
		run: withCard((id) => op.plusOne(id, 1)),
	},
	{
		context: "carta",
		keyName: "-",
		name: markForTranslation("Remove +1/+1"),
		run: withCard((id) => op.plusOne(id, -1)),
	},
	{
		context: "carta",
		keyName: "m",
		name: markForTranslation("Show to everyone / stop showing"),
		run: withCard(op.toggleShown),
	},
	{
		context: "carta",
		keyName: "x",
		name: markForTranslation("Power and toughness"),
		run: withCard((id) => useScreen.getState().open({ kind: "pt", card: id })),
	},
	{
		context: "carta",
		keyName: "g",
		name: markForTranslation("To graveyard"),
		run: withCard((id) => op.moveToZone(id, "graveyard")),
	},
	{
		context: "carta",
		keyName: "h",
		name: markForTranslation("To hand"),
		run: withCard((id) => op.moveToZone(id, "hand")),
	},
	{
		context: "carta",
		keyName: "e",
		name: markForTranslation("To exile"),
		run: withCard((id) => op.moveToZone(id, "exile")),
	},
	{
		context: "carta",
		keyName: "Mayús+E",
		name: markForTranslation("To exile face down"),
		run: withCard(op.exileFaceDown),
	},
	{
		context: "carta",
		keyName: "s",
		name: markForTranslation("Shuffle into library"),
		run: withCard(op.shuffleIn),
	},
	{
		context: "carta",
		keyName: "b",
		name: markForTranslation("Bottom of library"),
		run: withCard((id) => op.moveToZone(id, "library", positions.abajo)),
	},
	{
		context: "carta",
		keyName: "i",
		name: markForTranslation("Inspect"),
		run: withCard(op.inspect),
	},
	{
		context: "carta",
		keyName: "p",
		name: markForTranslation("Highlight"),
		run: withCard(op.toggleHighlight),
	},
	{
		context: "carta",
		keyName: "a",
		name: markForTranslation("Attach to…"),
		run: withCard(op.startAttaching),
	},
	{
		context: "carta",
		keyName: "d",
		name: markForTranslation("Attack / target"),
		run: withCard((id) => op.arrow(id)),
	},
	{
		context: "carta",
		keyName: "o",
		name: markForTranslation("Take one from the pile"),
		run: withCard((id) => op.takeFromPile(id)),
	},
	// ── Library (with the mouse over it: the big board's, which over the network may
	// be someone else's, as in its menu) ──
	{
		context: "biblioteca",
		keyName: "d",
		name: markForTranslation("Draw"),
		run: () => op.drawCards(1, libraryOwner()),
	},
	{
		context: "biblioteca",
		keyName: "s",
		name: markForTranslation("Scry"),
		run: () => op.look("escrutar", "top", libraryOwner()),
	},
	{
		context: "biblioteca",
		keyName: "u",
		name: markForTranslation("Surveil"),
		run: () => op.look("vigilar", "top", libraryOwner()),
	},
	{
		context: "biblioteca",
		keyName: "m",
		name: markForTranslation("Mill"),
		run: () => op.mill(1, libraryOwner()),
	},
	{
		context: "biblioteca",
		keyName: "e",
		name: markForTranslation("Exile the top card"),
		run: () => op.exileFromTop("normal", 1, libraryOwner()),
	},
	{
		context: "biblioteca",
		keyName: "Mayús+E",
		name: markForTranslation("Exile the top card face down"),
		run: () => op.exileFromTop("faceDown", 1, libraryOwner()),
	},
	{
		context: "biblioteca",
		keyName: "v",
		name: markForTranslation("View library"),
		run: () => op.search("todo", libraryOwner()),
	},
	{
		context: "biblioteca",
		keyName: "t",
		name: markForTranslation("Search for a card"),
		run: () => op.search("todo", libraryOwner()),
	},
	{
		context: "biblioteca",
		keyName: "l",
		name: markForTranslation("Search for a land"),
		run: () => op.search("tierra", libraryOwner()),
	},
	{
		context: "biblioteca",
		keyName: "h",
		name: markForTranslation("Shuffle"),
		run: () => op.shuffle(libraryOwner()),
	},
	{
		context: "biblioteca",
		keyName: "o",
		name: markForTranslation("Look at the top card"),
		run: () => op.look("mirar", "top", libraryOwner()),
	},
	// ── Whole table ──
	{
		context: "mesa",
		keyName: "u",
		name: markForTranslation("Untap all"),
		run: () => op.untapAll(),
	},
	{
		context: "mesa",
		keyName: "Ctrl+z",
		name: markForTranslation("Undo"),
		run: () => op.undo(),
	},
	{
		context: "mesa",
		keyName: "Ctrl+y",
		name: markForTranslation("Redo"),
		run: () => op.redo(),
	},
	{
		context: "mesa",
		keyName: "Mayús+R",
		name: markForTranslation("Respond / back to the turn"),
		run: () => void toggleResponse(),
	},
	{
		context: "mesa",
		keyName: "Ctrl+Enter",
		name: markForTranslation("Pass the turn"),
		run: () => op.passTurn(),
	},
	{
		context: "mesa",
		keyName: "Ctrl+a",
		name: markForTranslation("Select the whole battlefield"),
		run: () => {
			const m = useTable.getState();
			const me = m.me ?? 0;
			m.select(m.zones[`${me}:battlefield`]?.cards ?? []);
		},
	},
	// ── Chat, quick messages and signals (handled by `chat.tsx`: key by physical code) ──
	{
		context: "mesa",
		keyName: "Enter",
		name: markForTranslation("Write in the chat"),
		run: () => useScreen.getState().setPanel("chat"),
	},
	...QUICK_MESSAGES.map(
		(a): Shortcut => ({
			context: "mesa",
			keyName: a.keyName,
			name: a.text,
			run: () => void perform({ type: "quickNotice", kind: a.kind }),
		}),
	),
	...PINGS.map(
		(s): Shortcut => ({
			context: "mesa",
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
		context: "mesa",
		keyName: "Escape",
		name: markForTranslation("Clear selection"),
		run: () => {
			useTable.getState().select([]);
			useScreen.getState().setMode(null);
		},
	},
	{
		context: "mesa",
		keyName: "?",
		name: markForTranslation("Keyboard shortcuts"),
		run: () => useScreen.getState().open({ kind: "atajos" }),
	},
	{
		context: "mesa",
		keyName: "Mayús+?",
		name: markForTranslation("Keyboard shortcuts"),
		run: () => useScreen.getState().open({ kind: "atajos" }),
	},
];

/** How an event's key is written in the table. */
export function keyOf(e: Pick<KeyboardEvent, "key" | "ctrlKey" | "metaKey" | "shiftKey">): string {
	const letter = e.key.length === 1 ? e.key.toLowerCase() : e.key;
	const mods =
		(e.ctrlKey || e.metaKey ? "Ctrl+" : "") +
		(e.shiftKey && e.key.length === 1 && /[a-z]/i.test(e.key) ? "Mayús+" : "");
	// Shift with a letter is written with the uppercase letter.
	return mods.includes("Mayús+") ? `${mods}${letter.toUpperCase()}` : `${mods}${letter}`;
}

/** An action's key to show it in a menu. */
export function shortcutKeyFor(context: ShortcutContext, name: string): string | undefined {
	const a = SHORTCUTS.find((x) => x.context === context && x.name === name);
	return a ? prettyKey(a.keyName) : undefined;
}

export function prettyKey(keyName: string): string {
	return keyName.length === 1 ? keyName.toUpperCase() : keyName;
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
		(card !== null ? search("carta") : undefined) ??
		(overLibrary ? search("biblioteca") : undefined) ??
		search("mesa");
	if (!a) return null;
	return () => a.run(card);
}
