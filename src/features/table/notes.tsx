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
	const notes = useTable((s) => s.general?.notas);
	const me = useTable((s) => s.yo);
	const seats = useTable(useShallow((s) => s.asientos));
	const players = useTable((s) => s.jugadores);
	const replaying = useReplay((s) => s.activa !== null);
	const [text, setText] = useState("");
	const [temporary, setTemporary] = useState(false);
	const [isPrivate, setIsPrivate] = useState(false);
	const canWrite = me !== null && !replaying;
	const { mias: ownNotes, ajenas: others } = useMemo(
		() => splitNotes(notes ?? [], me, seats),
		[notes, me, seats],
	);

	const add = () => {
		const clean = text.trim();
		if (!clean || !canWrite) return;
		void perform({ que: "ponerNota", texto: clean, temporal: temporary, privada: isPrivate }).then(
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
								<OwnNote key={n.id} nota={n} puedeEditar={canWrite} />
							))}
						</>
					)}
					{others.map(({ autor: author, notas: byAuthor }) => (
						<div key={author} className="flex flex-col gap-1.5">
							<SectionHeading>
								<span
									className="mr-1 inline-block size-2 rounded-full align-middle"
									style={{ background: players[author]?.color }}
								/>
								{players[author]?.nombre ?? "?"}
							</SectionHeading>
							{byAuthor.map((n) => (
								<div
									key={n.id}
									className="flex items-start gap-1.5 rounded-lg bg-muted/40 px-2 py-1"
								>
									<span className="min-w-0 flex-1 break-words whitespace-pre-wrap">{n.texto}</span>
									{n.temporal && (
										<NoteMark
											icono="game-icons:hourglass"
											ayuda={t("Cleared when the turn ends")}
										/>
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
							activo={temporary}
							onClick={() => setTemporary((x) => !x)}
							ayuda={
								temporary
									? t("Temporary: cleared when the turn ends")
									: t("Permanent: stays until you delete it")
							}
							icono="game-icons:hourglass"
							etiqueta={temporary ? t("Temporary") : t("Fixed")}
						/>
						<Toggle
							activo={isPrivate}
							onClick={() => setIsPrivate((x) => !x)}
							ayuda={
								isPrivate ? t("Private: only you can see it") : t("Public: everyone can see it")
							}
							icono={isPrivate ? "lucide:lock" : "lucide:lock-open"}
							etiqueta={isPrivate ? t("Private") : t("Public")}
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
function NoteMark({ icono: icon, ayuda: help }: { icono: string; ayuda: string }) {
	return (
		<TapHelp ayuda={help}>
			<span className="mt-0.5 shrink-0 text-muted-foreground">
				<Icon icon={icon} className="size-3.5" />
			</span>
		</TapHelp>
	);
}

function Toggle({
	activo: active,
	onClick,
	ayuda: help,
	icono: icon,
	etiqueta: label,
}: {
	activo: boolean;
	onClick: () => void;
	ayuda: string;
	icono: string;
	etiqueta: string;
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
function OwnNote({ nota: note, puedeEditar: canEdit }: { nota: Note; puedeEditar: boolean }) {
	const { t } = useLang();
	const [editing, setEditing] = useState<string | null>(null);
	const change = (changes: Partial<Pick<Note, "texto" | "temporal" | "privada">>) =>
		perform({
			que: "editarNota",
			id: note.id,
			texto: note.texto,
			temporal: note.temporal,
			privada: note.privada,
			...changes,
		});
	const save = () => {
		const clean = (editing ?? "").trim();
		setEditing(null);
		if (clean && clean !== note.texto) void change({ texto: clean });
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
					{note.texto}
				</span>
			)}
			{canEdit && editing === null && (
				<span className="flex shrink-0 items-center">
					<WithTooltip
						content={
							note.temporal
								? t("Temporary: cleared when the turn ends")
								: t("Permanent: stays until you delete it")
						}
					>
						<Button
							size="icon-sm"
							variant="ghost"
							aria-pressed={note.temporal}
							aria-label={t("Temporary")}
							onClick={() => void change({ temporal: !note.temporal })}
						>
							<Icon
								icon="game-icons:hourglass"
								className={cn("size-3.5", !note.temporal && "opacity-30")}
							/>
						</Button>
					</WithTooltip>
					<WithTooltip
						content={
							note.privada ? t("Private: only you can see it") : t("Public: everyone can see it")
						}
					>
						<Button
							size="icon-sm"
							variant="ghost"
							aria-pressed={note.privada}
							aria-label={t("Private")}
							onClick={() => void change({ privada: !note.privada })}
						>
							{note.privada ? (
								<Icon icon="lucide:lock" className="size-3.5" />
							) : (
								<Icon icon="lucide:lock-open" className="size-3.5 opacity-30" />
							)}
						</Button>
					</WithTooltip>
					<WithTooltip content={t("Edit note")}>
						<Button
							size="icon-sm"
							variant="ghost"
							aria-label={t("Edit note")}
							onClick={() => setEditing(note.texto)}
						>
							<Icon icon="lucide:pencil" className="size-3.5" />
						</Button>
					</WithTooltip>
					<WithTooltip content={t("Delete note")}>
						<Button
							size="icon-sm"
							variant="ghost"
							aria-label={t("Delete note")}
							onClick={() => void perform({ que: "quitarNota", id: note.id })}
						>
							<Icon icon="lucide:trash-2" className="size-3.5" />
						</Button>
					</WithTooltip>
				</span>
			)}
		</div>
	);
}
