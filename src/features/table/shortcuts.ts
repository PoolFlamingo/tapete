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
	contexto: ShortcutContext;
	/** As written in `KeyboardEvent.key` (with `Mayús+` or `Ctrl+` in front). */
	tecla: string;
	nombre: string;
	hacer: (card: CardId | null) => void;
};

const withCard = (f: (id: CardId) => unknown) => (id: CardId | null) => {
	if (id !== null) void f(id);
};

/** Whose library is under the mouse: the big board's. */
const libraryOwner = () => boardOf(useTable.getState());

export const SHORTCUTS: Shortcut[] = [
	// ── Card (under the mouse or chosen) ──
	{
		contexto: "carta",
		tecla: "t",
		nombre: markForTranslation("Tap / untap"),
		hacer: withCard(op.tap),
	},
	{
		contexto: "carta",
		tecla: "r",
		nombre: markForTranslation("Transform"),
		hacer: withCard(op.transform),
	},
	{
		contexto: "carta",
		tecla: "f",
		nombre: markForTranslation("Face down"),
		hacer: withCard(op.turnFaceDown),
	},
	{
		contexto: "carta",
		tecla: "c",
		nombre: markForTranslation("Add counter"),
		hacer: withCard((id) =>
			useScreen.getState().abrir({ tipo: "contador", cartas: actionTargets(id) }),
		),
	},
	{
		contexto: "carta",
		tecla: "+",
		nombre: markForTranslation("Add +1/+1"),
		hacer: withCard((id) => op.plusOne(id, 1)),
	},
	{
		contexto: "carta",
		tecla: "=",
		nombre: markForTranslation("Add +1/+1"),
		hacer: withCard((id) => op.plusOne(id, 1)),
	},
	{
		contexto: "carta",
		tecla: "-",
		nombre: markForTranslation("Remove +1/+1"),
		hacer: withCard((id) => op.plusOne(id, -1)),
	},
	{
		contexto: "carta",
		tecla: "m",
		nombre: markForTranslation("Show to everyone / stop showing"),
		hacer: withCard(op.toggleShown),
	},
	{
		contexto: "carta",
		tecla: "x",
		nombre: markForTranslation("Power and toughness"),
		hacer: withCard((id) => useScreen.getState().abrir({ tipo: "pt", carta: id })),
	},
	{
		contexto: "carta",
		tecla: "g",
		nombre: markForTranslation("To graveyard"),
		hacer: withCard((id) => op.moveToZone(id, "cementerio")),
	},
	{
		contexto: "carta",
		tecla: "h",
		nombre: markForTranslation("To hand"),
		hacer: withCard((id) => op.moveToZone(id, "mano")),
	},
	{
		contexto: "carta",
		tecla: "e",
		nombre: markForTranslation("To exile"),
		hacer: withCard((id) => op.moveToZone(id, "exilio")),
	},
	{
		contexto: "carta",
		tecla: "Mayús+E",
		nombre: markForTranslation("To exile face down"),
		hacer: withCard(op.exileFaceDown),
	},
	{
		contexto: "carta",
		tecla: "s",
		nombre: markForTranslation("Shuffle into library"),
		hacer: withCard(op.shuffleIn),
	},
	{
		contexto: "carta",
		tecla: "b",
		nombre: markForTranslation("Bottom of library"),
		hacer: withCard((id) => op.moveToZone(id, "biblioteca", positions.abajo)),
	},
	{
		contexto: "carta",
		tecla: "i",
		nombre: markForTranslation("Inspect"),
		hacer: withCard(op.inspect),
	},
	{
		contexto: "carta",
		tecla: "p",
		nombre: markForTranslation("Highlight"),
		hacer: withCard(op.toggleHighlight),
	},
	{
		contexto: "carta",
		tecla: "a",
		nombre: markForTranslation("Attach to…"),
		hacer: withCard(op.startAttaching),
	},
	{
		contexto: "carta",
		tecla: "d",
		nombre: markForTranslation("Attack / target"),
		hacer: withCard((id) => op.arrow(id)),
	},
	{
		contexto: "carta",
		tecla: "o",
		nombre: markForTranslation("Take one from the pile"),
		hacer: withCard((id) => op.takeFromPile(id)),
	},
	// ── Library (with the mouse over it: the big board's, which over the network may
	// be someone else's, as in its menu) ──
	{
		contexto: "biblioteca",
		tecla: "d",
		nombre: markForTranslation("Draw"),
		hacer: () => op.drawCards(1, libraryOwner()),
	},
	{
		contexto: "biblioteca",
		tecla: "s",
		nombre: markForTranslation("Scry"),
		hacer: () => op.look("escrutar", "arriba", libraryOwner()),
	},
	{
		contexto: "biblioteca",
		tecla: "u",
		nombre: markForTranslation("Surveil"),
		hacer: () => op.look("vigilar", "arriba", libraryOwner()),
	},
	{
		contexto: "biblioteca",
		tecla: "m",
		nombre: markForTranslation("Mill"),
		hacer: () => op.mill(1, libraryOwner()),
	},
	{
		contexto: "biblioteca",
		tecla: "e",
		nombre: markForTranslation("Exile the top card"),
		hacer: () => op.exileFromTop("normal", 1, libraryOwner()),
	},
	{
		contexto: "biblioteca",
		tecla: "Mayús+E",
		nombre: markForTranslation("Exile the top card face down"),
		hacer: () => op.exileFromTop("bocaAbajo", 1, libraryOwner()),
	},
	{
		contexto: "biblioteca",
		tecla: "v",
		nombre: markForTranslation("View library"),
		hacer: () => op.search("todo", libraryOwner()),
	},
	{
		contexto: "biblioteca",
		tecla: "t",
		nombre: markForTranslation("Search for a card"),
		hacer: () => op.search("todo", libraryOwner()),
	},
	{
		contexto: "biblioteca",
		tecla: "l",
		nombre: markForTranslation("Search for a land"),
		hacer: () => op.search("tierra", libraryOwner()),
	},
	{
		contexto: "biblioteca",
		tecla: "h",
		nombre: markForTranslation("Shuffle"),
		hacer: () => op.shuffle(libraryOwner()),
	},
	{
		contexto: "biblioteca",
		tecla: "o",
		nombre: markForTranslation("Look at the top card"),
		hacer: () => op.look("mirar", "arriba", libraryOwner()),
	},
	// ── Whole table ──
	{
		contexto: "mesa",
		tecla: "u",
		nombre: markForTranslation("Untap all"),
		hacer: () => op.untapAll(),
	},
	{
		contexto: "mesa",
		tecla: "Ctrl+z",
		nombre: markForTranslation("Undo"),
		hacer: () => op.undo(),
	},
	{
		contexto: "mesa",
		tecla: "Ctrl+y",
		nombre: markForTranslation("Redo"),
		hacer: () => op.redo(),
	},
	{
		contexto: "mesa",
		tecla: "Mayús+R",
		nombre: markForTranslation("Respond / back to the turn"),
		hacer: () => void toggleResponse(),
	},
	{
		contexto: "mesa",
		tecla: "Ctrl+Enter",
		nombre: markForTranslation("Pass the turn"),
		hacer: () => op.passTurn(),
	},
	{
		contexto: "mesa",
		tecla: "Ctrl+a",
		nombre: markForTranslation("Select the whole battlefield"),
		hacer: () => {
			const m = useTable.getState();
			const me = m.yo ?? 0;
			m.seleccionar(m.zonas[`${me}:campo`]?.cartas ?? []);
		},
	},
	// ── Chat, quick messages and signals (handled by `chat.tsx`: key by physical code) ──
	{
		contexto: "mesa",
		tecla: "Enter",
		nombre: markForTranslation("Write in the chat"),
		hacer: () => useScreen.getState().setPanel("chat"),
	},
	...QUICK_MESSAGES.map(
		(a): Shortcut => ({
			contexto: "mesa",
			tecla: a.tecla,
			nombre: a.texto,
			hacer: () => void perform({ que: "aviso", tipo: a.tipo }),
		}),
	),
	...PINGS.map(
		(s): Shortcut => ({
			contexto: "mesa",
			tecla: s.tecla,
			nombre: s.atajo,
			hacer: () => {
				const m = useTable.getState();
				const me = m.yo;
				if (me === null) return;
				const next = pingAfterChoosing(m.jugadores[me]?.senal ?? null, s.senal);
				void perform({ que: "senal", senal: next });
			},
		}),
	),
	{
		contexto: "mesa",
		tecla: "Escape",
		nombre: markForTranslation("Clear selection"),
		hacer: () => {
			useTable.getState().seleccionar([]);
			useScreen.getState().setModo(null);
		},
	},
	{
		contexto: "mesa",
		tecla: "?",
		nombre: markForTranslation("Keyboard shortcuts"),
		hacer: () => useScreen.getState().abrir({ tipo: "atajos" }),
	},
	{
		contexto: "mesa",
		tecla: "Mayús+?",
		nombre: markForTranslation("Keyboard shortcuts"),
		hacer: () => useScreen.getState().abrir({ tipo: "atajos" }),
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
	const a = SHORTCUTS.find((x) => x.contexto === context && x.nombre === name);
	return a ? prettyKey(a.tecla) : undefined;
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
		SHORTCUTS.find((a) => a.contexto === c && a.tecla === keyName);
	const a =
		(card !== null ? search("carta") : undefined) ??
		(overLibrary ? search("biblioteca") : undefined) ??
		search("mesa");
	if (!a) return null;
	return () => a.hacer(card);
}
