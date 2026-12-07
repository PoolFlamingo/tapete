import { useMemo, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import type { Note } from "@/bindings/Note";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { TapHelp } from "@/components/tap-help";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { ScrollArea } from "@/components/ui/scroll-area";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { cn } from "@/lib/utils";
import { useReplay } from "@/stores/replay-store";
import { useTable } from "@/stores/table-store";
import { perform } from "./actions";
import { MAX_NOTE_LENGTH, splitNotes } from "./note-logic";
import { MOMENT_NAMES } from "./reminders";

/**
 * **The table notes**: what each player writes down to remember (the mana left by
 * sacrificing a treasure, an effect lasting until end of turn…). They are the
 * engine's `Action::AddNote` / `EditNote` / `RemoveNote`; a **private** one is
 * only read by whoever wrote it (Rust does not even send it to the others in the
 * view) and a **temporary** one deletes itself when the turn passes. Each one
 * only touches their own.
 */
export function NotesPanel() {
	const { t } = useLang();
	const notes = useTable((s) => s.general?.notes);
	const me = useTable((s) => s.me);
	const seats = useTable(useShallow((s) => s.seats));
	const players = useTable((s) => s.players);
	const replaying = useReplay((s) => s.isActive !== null);
	const [text, setText] = useState("");
	const [temporary, setTemporary] = useState(false);
	const [isPrivate, setIsPrivate] = useState(false);
	const canWrite = me !== null && !replaying;
	const { mine: ownNotes, foreignOnes: others } = useMemo(
		() => splitNotes(notes ?? [], me, seats),
		[notes, me, seats],
	);

	const add = () => {
		const clean = text.trim();
		if (!clean || !canWrite) return;
		void perform({ type: "addNote", text: clean, temporary: temporary, private: isPrivate }).then(
			(ok) => ok && setText(""),
		);
	};

	return (
		<div className="flex min-h-0 flex-1 flex-col gap-2">
			<ScrollArea className="min-h-0 flex-1" viewportClassName="h-full">
				<div className="flex flex-col gap-1.5 p-1 text-xs">
					{ownNotes.length === 0 && others.length === 0 && (
						<p className="p-4 text-center text-muted-foreground">{t("No notes yet.")}</p>
					)}
					{ownNotes.length > 0 && (
						<>
							<SectionHeading>{t("My notes")}</SectionHeading>
							{ownNotes.map((n) => (
								<OwnNote key={n.id} note={n} canEdit={canWrite} />
							))}
						</>
					)}
					{others.map(({ author, notes: byAuthor }) => (
						<div key={author} className="flex flex-col gap-1.5">
							<SectionHeading>
								<span
									className="mr-1 inline-block size-2 rounded-full align-middle"
									style={{ background: players[author]?.color }}
								/>
								{players[author]?.name ?? "?"}
							</SectionHeading>
							{byAuthor.map((n) => (
								<div
									key={n.id}
									className="flex items-start gap-1.5 rounded-lg bg-muted/40 px-2 py-1"
								>
									<span className="min-w-0 flex-1 break-words whitespace-pre-wrap">{n.text}</span>
									{n.temporary && (
										<NoteMark icon="game-icons:hourglass" help={t("Cleared when the turn ends")} />
									)}
								</div>
							))}
						</div>
					))}
				</div>
			</ScrollArea>
			{canWrite ? (
				<div className="flex flex-col gap-1.5">
					<div className="flex gap-1.5">
						<Input
							value={text}
							maxLength={MAX_NOTE_LENGTH}
							placeholder={t("Jot something down: mana from a Treasure, a reminder…")}
							aria-label={t("New note")}
							onChange={(e) => setText(e.target.value)}
							onKeyDown={(e) => {
								if (e.key === "Enter") {
									e.preventDefault();
									add();
								} else if (e.key === "Escape") {
									e.currentTarget.blur();
								}
							}}
						/>
						<Button size="icon" onClick={add} disabled={!text.trim()} aria-label={t("Add note")}>
							<Icon icon="lucide:plus" className="size-4" />
						</Button>
					</div>
					<div className="flex flex-wrap gap-1">
						<Toggle
							isActive={temporary}
							onClick={() => setTemporary((x) => !x)}
							help={
								temporary
									? t("Temporary: cleared when the turn ends")
									: t("Permanent: stays until you delete it")
							}
							icon="game-icons:hourglass"
							label={temporary ? t("Temporary") : t("Fixed")}
						/>
						<Toggle
							isActive={isPrivate}
							onClick={() => setIsPrivate((x) => !x)}
							help={
								isPrivate ? t("Private: only you can see it") : t("Public: everyone can see it")
							}
							icon={isPrivate ? "lucide:lock" : "lucide:lock-open"}
							label={isPrivate ? t("Private") : t("Public")}
						/>
					</div>
				</div>
			) : (
				<p className="px-1 text-center text-[11px] text-muted-foreground">
					{replaying ? t("You can't write during a replay.") : t("Spectators can't write.")}
				</p>
			)}
		</div>
	);
}

function SectionHeading({ children }: { children: React.ReactNode }) {
	return (
		<div className="px-1 pt-1 text-[10px] font-semibold tracking-wider text-muted-foreground uppercase">
			{children}
		</div>
	);
}

/** An icon without action, with its explanation. */
function NoteMark({ icon, help }: { icon: string; help: string }) {
	return (
		<TapHelp help={help}>
			<span className="mt-0.5 shrink-0 text-muted-foreground">
				<Icon icon={icon} className="size-3.5" />
			</span>
		</TapHelp>
	);
}

function Toggle({
	isActive: active,
	onClick,
	help,
	icon,
	label,
}: {
	isActive: boolean;
	onClick: () => void;
	help: string;
	icon: string;
	label: string;
}) {
	return (
		<WithTooltip content={help}>
			<Button
				size="xs"
				variant={active ? "secondary" : "outline"}
				className="gap-1"
				aria-pressed={active}
				onClick={onClick}
			>
				<Icon icon={icon} className="size-3" />
				{label}
			</Button>
		</WithTooltip>
	);
}

/** A note of mine: edited in place, temporary and private are toggled with a click, and deleted. */
function OwnNote({ note, canEdit }: { note: Note; canEdit: boolean }) {
	const { t } = useLang();
	const [editing, setEditing] = useState<string | null>(null);
	const change = (changes: Partial<Pick<Note, "text" | "temporary" | "private">>) =>
		perform({
			type: "editNote",
			id: note.id,
			text: note.text,
			temporary: note.temporary,
			private: note.private,
			...changes,
		});
	const save = () => {
		const clean = (editing ?? "").trim();
		setEditing(null);
		if (clean && clean !== note.text) void change({ text: clean });
	};
	return (
		<div className="flex items-start gap-1 rounded-lg bg-muted/40 px-2 py-1">
			{editing !== null ? (
				<Input
					autoFocus
					value={editing}
					maxLength={MAX_NOTE_LENGTH}
					aria-label={t("Edit note")}
					className="h-7"
					onChange={(e) => setEditing(e.target.value)}
					onBlur={save}
					onKeyDown={(e) => {
						if (e.key === "Enter") {
							e.preventDefault();
							save();
						} else if (e.key === "Escape") {
							setEditing(null);
						}
					}}
				/>
			) : (
				<span className="min-w-0 flex-1 self-center break-words whitespace-pre-wrap">
					{note.reminder != null && (
						<span className="mb-0.5 flex items-center gap-1 text-[10px] text-muted-foreground">
							<Icon icon="lucide:bell-ring" className="size-3" />
							{t(MOMENT_NAMES[note.reminder])}
						</span>
					)}
					{note.text}
				</span>
			)}
			{canEdit && editing === null && (
				<span className="flex shrink-0 items-center">
					<WithTooltip
						content={
							note.temporary
								? t("Temporary: cleared when the turn ends")
								: t("Permanent: stays until you delete it")
						}
					>
						<Button
							size="icon-sm"
							variant="ghost"
							aria-pressed={note.temporary}
							aria-label={t("Temporary")}
							onClick={() => void change({ temporary: !note.temporary })}
						>
							<Icon
								icon="game-icons:hourglass"
								className={cn("size-3.5", !note.temporary && "opacity-30")}
							/>
						</Button>
					</WithTooltip>
					{note.reminder == null && (
						<WithTooltip
							content={
								note.private ? t("Private: only you can see it") : t("Public: everyone can see it")
							}
						>
							<Button
								size="icon-sm"
								variant="ghost"
								aria-pressed={note.private}
								aria-label={t("Private")}
								onClick={() => void change({ private: !note.private })}
							>
								{note.private ? (
									<Icon icon="lucide:lock" className="size-3.5" />
								) : (
									<Icon icon="lucide:lock-open" className="size-3.5 opacity-30" />
								)}
							</Button>
						</WithTooltip>
					)}
					<WithTooltip content={t("Edit note")}>
						<Button
							size="icon-sm"
							variant="ghost"
							aria-label={t("Edit note")}
							onClick={() => setEditing(note.text)}
						>
							<Icon icon="lucide:pencil" className="size-3.5" />
						</Button>
					</WithTooltip>
					<WithTooltip content={t("Delete note")}>
						<Button
							size="icon-sm"
							variant="ghost"
							aria-label={t("Delete note")}
							onClick={() => void perform({ type: "removeNote", id: note.id })}
						>
							<Icon icon="lucide:trash-2" className="size-3.5" />
						</Button>
					</WithTooltip>
				</span>
			)}
		</div>
	);
}
