import { useState } from "react";
import { useShallow } from "zustand/react/shallow";
import type { CardId } from "@/bindings/CardId";
import type { Note } from "@/bindings/Note";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { ContextualContent } from "@/components/contextual-content";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	ContextMenu,
	ContextMenuItem,
	ContextMenuSeparator,
	ContextMenuTrigger,
} from "@/components/ui/context-menu";
import { Dialog, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { cn } from "@/lib/utils";
import { useReplay } from "@/stores/replay-store";
import { NONE, useTable } from "@/stores/table-store";
import { perform } from "./actions";
import { MAX_NOTE_LENGTH } from "./note-logic";
import { useScreen } from "./screen";
import { useMobileTable } from "./table-format";

const close = () => useScreen.getState().open(null);

/** Changes one of your own notes without touching the rest. */
function edit(n: Note, changes: Partial<Pick<Note, "text" | "temporary" | "private">>) {
	return perform({
		type: "editNote",
		id: n.id,
		text: n.text,
		temporary: n.temporary,
		private: n.private,
		...changes,
	});
}

/** Starts choosing the battlefield card this note is attached to (the next click). */
export function attachNote(note: number) {
	useScreen.getState().setMode({ kind: "note", note: note });
}

/** Detaches from their card all my notes attached to it. */
export function detachNotesFrom(card: CardId) {
	const m = useTable.getState();
	for (const n of m.general?.notes ?? []) {
		if (n.card === card && n.author === m.me)
			void perform({ type: "attachNote", id: n.id, card: null });
	}
}

/**
 * **Writing or changing a note** from the table: loose (right click on the empty
 * battlefield) or already attached to a card (right click on the card). With the
 * text go whether it is temporary (deleted when the turn passes) and whether it
 * is private.
 */
export function NoteDialog({ card, note }: { card: CardId | null; note?: Note }) {
	const { t } = useLang();
	const name = useTable((s) => (card !== null ? s.cards[card]?.origin?.name : undefined));
	const [text, setText] = useState(note?.text ?? "");
	const [temporary, setTemporary] = useState(note?.temporary ?? false);
	const [isPrivate, setIsPrivate] = useState(note?.private ?? false);
	const clean = text.trim();
	const done = () => {
		if (!clean) return;
		close();
		if (note) void edit(note, { text: clean, temporary: temporary, private: isPrivate });
		else
			void perform({
				type: "noteOnCard",
				text: clean,
				temporary: temporary,
				private: isPrivate,
				card: card,
			});
	};
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-sm" unsavedChanges={clean !== (note?.text ?? "")}>
				<DialogHeader>
					<DialogTitle>
						{note ? t("Edit note") : name ? t("Note on {card}", { card: name }) : t("New note")}
					</DialogTitle>
				</DialogHeader>
				<Input
					autoFocus
					value={text}
					maxLength={MAX_NOTE_LENGTH}
					placeholder={t("Jot something down: mana from a Treasure, a reminder…")}
					onChange={(e) => setText(e.target.value)}
					onKeyDown={(e) => {
						if (e.key === "Enter") {
							e.preventDefault();
							done();
						}
					}}
				/>
				<div className="flex flex-wrap gap-1">
					<Button
						size="xs"
						variant={temporary ? "secondary" : "outline"}
						aria-pressed={temporary}
						onClick={() => setTemporary((x) => !x)}
					>
						<Icon icon="game-icons:hourglass" className="size-3" />
						{temporary ? t("Temporary") : t("Fixed")}
					</Button>
					{note?.reminder == null && (
						<Button
							size="xs"
							variant={isPrivate ? "secondary" : "outline"}
							aria-pressed={isPrivate}
							onClick={() => setIsPrivate((x) => !x)}
						>
							<Icon icon={isPrivate ? "lucide:lock" : "lucide:lock-open"} className="size-3" />
							{isPrivate ? t("Private") : t("Public")}
						</Button>
					)}
				</div>
				<DialogFooter>
					<Button size="sm" variant="outline" onClick={close}>
						{t("Cancel")}
					</Button>
					<Button size="sm" onClick={done} disabled={!clean}>
						{note ? t("Save") : t("Add note")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

/**
 * **The loose notes on the table**, at the top left of the battlefield, as
 * sticky notes in their author's color. Mine attach to a card with one click
 * (and then the click on the card) and have their menu; those attached to a card
 * are seen on the card (`badges.tsx`). Escape cancels the attach mode
 * (`shortcuts.ts`).
 */
export function LooseNotes() {
	const { t } = useLang();
	const notes = useTable(
		useShallow((s) => (s.general?.notes ?? NONE).filter((n) => n.card == null)),
	);
	const me = useTable((s) => s.me);
	const players = useTable((s) => s.players);
	const replaying = useReplay((s) => s.isActive !== null);
	const attachingNote = useScreen((s) => (s.mode?.kind === "note" ? s.mode.note : null));
	// On mobile the left belongs to the player bar and the stack: they go on the right,
	// under "Pass turn", narrower and foldable into a pill (they cover the battlefield).
	const mobile = useMobileTable();
	const [areCollapsed, setAreCollapsed] = useState(false);
	if (notes.length === 0) return null;
	return (
		<div
			className={cn(
				"absolute flex max-h-[55%] flex-col gap-1.5 overflow-hidden",
				mobile ? "top-14 right-1 w-32 items-end" : "top-14 left-3 w-44",
			)}
			style={{ zIndex: 5500 }}
		>
			{mobile && (
				<button
					type="button"
					aria-expanded={!areCollapsed}
					onClick={() => setAreCollapsed(!areCollapsed)}
					className="flex h-8 shrink-0 items-center gap-1 rounded-full border border-white/10 bg-black/60 px-2.5 text-[11px] text-white shadow-lg backdrop-blur-md"
				>
					<Icon icon="lucide:sticky-note" className="size-3.5" />
					{t("Notes")}
					<span className="tabular-nums opacity-70">{notes.length}</span>
					<Icon
						icon={areCollapsed ? "lucide:chevron-down" : "lucide:chevron-up"}
						className="size-3.5"
					/>
				</button>
			)}
			{!(mobile && areCollapsed) &&
				notes.map((n) => {
					const mine = n.author === me && !replaying;
					const color = players[n.author]?.color ?? "#facc15";
					const stickyNote = (
						<button
							type="button"
							disabled={!mine}
							onClick={() => mine && attachNote(n.id)}
							className={cn(
								"flex w-full items-start gap-1 rounded-md bg-amber-100 px-2 py-1 text-left text-[11px] leading-snug text-stone-900 shadow-md ring-1 ring-black/10 dark:bg-amber-200",
								mine && "cursor-pointer hover:ring-2 hover:ring-primary",
								attachingNote === n.id && "ring-2 ring-primary",
							)}
							style={{ borderLeft: `4px solid ${color}` }}
						>
							<span className="line-clamp-3 min-w-0 flex-1 break-words whitespace-pre-wrap">
								{n.text}
							</span>
							<span className="flex shrink-0 flex-col items-center gap-0.5 pt-0.5 opacity-60">
								{n.temporary && <Icon icon="game-icons:hourglass" className="size-3" />}
								{n.private && <Icon icon="lucide:lock" className="size-3" />}
							</span>
						</button>
					);
					if (!mine)
						return (
							<WithTooltip key={n.id} content={players[n.author]?.name ?? ""}>
								{stickyNote}
							</WithTooltip>
						);
					return (
						<ContextMenu key={n.id}>
							<WithTooltip content={t("Click, then choose a card to pin it to")}>
								<ContextMenuTrigger asChild>{stickyNote}</ContextMenuTrigger>
							</WithTooltip>
							<NoteMenu note={n} />
						</ContextMenu>
					);
				})}
		</div>
	);
}

/** The menu of a note of mine: edit it, attach it, temporary or fixed, private or public, delete it. */
function NoteMenu({ note }: { note: Note }) {
	const { t } = useLang();
	return (
		<ContextualContent className="w-56 text-xs">
			<ContextMenuItem
				onSelect={() =>
					useScreen.getState().open({ kind: "note", card: note.card ?? null, note: note })
				}
			>
				<Icon icon="lucide:pencil" />
				{t("Edit note…")}
			</ContextMenuItem>
			{note.card == null ? (
				<ContextMenuItem onSelect={() => attachNote(note.id)}>
					<Icon icon="game-icons:pin" />
					{t("Pin to a card")}
				</ContextMenuItem>
			) : (
				<ContextMenuItem
					onSelect={() => void perform({ type: "attachNote", id: note.id, card: null })}
				>
					<Icon icon="lucide:unlink" />
					{t("Unpin from the card")}
				</ContextMenuItem>
			)}
			<ContextMenuSeparator />
			<ContextMenuItem onSelect={() => void edit(note, { temporary: !note.temporary })}>
				<Icon icon="game-icons:hourglass" />
				{note.temporary ? t("Make it permanent##pin") : t("Make it temporary##note")}
			</ContextMenuItem>
			{note.reminder == null && (
				<ContextMenuItem onSelect={() => void edit(note, { private: !note.private })}>
					<Icon icon={note.private ? "lucide:lock-open" : "lucide:lock"} />
					{note.private ? t("Make it public") : t("Make it private")}
				</ContextMenuItem>
			)}
			<ContextMenuSeparator />
			<ContextMenuItem
				variant="destructive"
				onSelect={() => void perform({ type: "removeNote", id: note.id })}
			>
				<Icon icon="lucide:trash-2" />
				{t("Delete note")}
			</ContextMenuItem>
		</ContextualContent>
	);
}

/**
 * The notes part of a battlefield card's menu: write one attached to it and, of
 * mine on it, edit or detach them.
 */
export function CardMenuNotes({ card }: { card: CardId }) {
	const { t } = useLang();
	const me = useTable((s) => s.me);
	const ownNotes = useTable(
		useShallow((s) =>
			(s.general?.notes ?? NONE).filter((n) => n.card === card && n.author === s.me),
		),
	);
	const replaying = useReplay((s) => s.isActive !== null);
	if (me === null || replaying) return null;
	return (
		<>
			<ContextMenuItem onSelect={() => useScreen.getState().open({ kind: "note", card: card })}>
				<Icon icon="lucide:sticky-note" />
				{t("Add note…")}
			</ContextMenuItem>
			<ContextMenuItem onSelect={() => useScreen.getState().open({ kind: "reminder", card: card })}>
				<Icon icon="lucide:bell-ring" />
				{t("Remind me…")}
			</ContextMenuItem>
			{ownNotes.map((n) => (
				<ContextMenuItem
					key={n.id}
					onSelect={() => useScreen.getState().open({ kind: "note", card: card, note: n })}
				>
					<Icon icon="lucide:pencil" />
					<span className="truncate">{t("Edit “{text}”", { text: n.text })}</span>
				</ContextMenuItem>
			))}
			{ownNotes.length > 0 && (
				<ContextMenuItem onSelect={() => detachNotesFrom(card)}>
					<Icon icon="lucide:unlink" />
					{t("Unpin my notes")}
				</ContextMenuItem>
			)}
		</>
	);
}
