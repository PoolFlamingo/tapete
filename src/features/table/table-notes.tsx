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

const close = () => useScreen.getState().abrir(null);

/** Cambia una nota propia sin tocar lo demás. */
function edit(n: Note, changes: Partial<Pick<Note, "texto" | "temporal" | "privada">>) {
	return perform({
		que: "editarNota",
		id: n.id,
		texto: n.texto,
		temporal: n.temporal,
		privada: n.privada,
		...changes,
	});
}

/** Empieza a elegir la carta del campo a la que se ata esta nota (el siguiente clic). */
export function attachNote(note: number) {
	useScreen.getState().setModo({ tipo: "nota", nota: note });
}

/** Suelta de su carta todas mis notas atadas a ella. */
export function detachNotesFrom(card: CardId) {
	const m = useTable.getState();
	for (const n of m.general?.notas ?? []) {
		if (n.carta === card && n.autor === m.yo)
			void perform({ que: "atarNota", id: n.id, carta: null });
	}
}

/**
 * **Escribir o cambiar una nota** desde la mesa: suelta (clic derecho en el
 * campo vacío) o ya atada a una carta (clic derecho en la carta). Con el texto
 * van si es temporal (se borra al pasar el turno) y si es privada.
 */
export function NoteDialog({ carta: card, nota: note }: { carta: CardId | null; nota?: Note }) {
	const { t } = useLang();
	const name = useTable((s) => (card !== null ? s.cartas[card]?.origen?.nombre : undefined));
	const [text, setText] = useState(note?.texto ?? "");
	const [temporary, setTemporary] = useState(note?.temporal ?? false);
	const [isPrivate, setIsPrivate] = useState(note?.privada ?? false);
	const clean = text.trim();
	const done = () => {
		if (!clean) return;
		close();
		if (note) void edit(note, { texto: clean, temporal: temporary, privada: isPrivate });
		else
			void perform({
				que: "notaEnCarta",
				texto: clean,
				temporal: temporary,
				privada: isPrivate,
				carta: card,
			});
	};
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-sm" cambiosSinGuardar={clean !== (note?.texto ?? "")}>
				<DialogHeader>
					<DialogTitle>
						{note
							? t("Editar nota")
							: name
								? t("Nota en {carta}", { carta: name })
								: t("Nueva nota")}
					</DialogTitle>
				</DialogHeader>
				<Input
					autoFocus
					value={text}
					maxLength={MAX_NOTE_LENGTH}
					placeholder={t("Apunta algo: el maná de un tesoro, un recordatorio…")}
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
						{temporary ? t("Temporal") : t("Fija")}
					</Button>
					<Button
						size="xs"
						variant={isPrivate ? "secondary" : "outline"}
						aria-pressed={isPrivate}
						onClick={() => setIsPrivate((x) => !x)}
					>
						<Icon icon={isPrivate ? "lucide:lock" : "lucide:lock-open"} className="size-3" />
						{isPrivate ? t("Privada") : t("Pública")}
					</Button>
				</div>
				<DialogFooter>
					<Button size="sm" variant="outline" onClick={close}>
						{t("Cancelar")}
					</Button>
					<Button size="sm" onClick={done} disabled={!clean}>
						{note ? t("Guardar") : t("Añadir nota")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

/**
 * **Las notas sueltas sobre la mesa**, arriba a la izquierda del campo, como
 * pósits del color de su autor. Las mías se atan a una carta con un clic (y
 * luego el clic en la carta) y tienen su menú; las atadas a una carta se ven
 * en la carta (`insignias.tsx`). Escape cancela el modo de atar (`atajos.ts`).
 */
export function LooseNotes() {
	const { t } = useLang();
	const notes = useTable(
		useShallow((s) => (s.general?.notas ?? NONE).filter((n) => n.carta == null)),
	);
	const me = useTable((s) => s.yo);
	const players = useTable((s) => s.jugadores);
	const replaying = useReplay((s) => s.activa !== null);
	const attachingNote = useScreen((s) => (s.modo?.tipo === "nota" ? s.modo.nota : null));
	// En el móvil la izquierda es de la barra de jugadores y de la pila: van a la derecha,
	// bajo «Pasar turno», más estrechas y plegables a una pastilla (tapan el campo).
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
					{t("Notas")}
					<span className="tabular-nums opacity-70">{notes.length}</span>
					<Icon
						icon={areCollapsed ? "lucide:chevron-down" : "lucide:chevron-up"}
						className="size-3.5"
					/>
				</button>
			)}
			{!(mobile && areCollapsed) &&
				notes.map((n) => {
					const mine = n.autor === me && !replaying;
					const color = players[n.autor]?.color ?? "#facc15";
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
								{n.texto}
							</span>
							<span className="flex shrink-0 flex-col items-center gap-0.5 pt-0.5 opacity-60">
								{n.temporal && <Icon icon="game-icons:hourglass" className="size-3" />}
								{n.privada && <Icon icon="lucide:lock" className="size-3" />}
							</span>
						</button>
					);
					if (!mine)
						return (
							<WithTooltip key={n.id} content={players[n.autor]?.nombre ?? ""}>
								{stickyNote}
							</WithTooltip>
						);
					return (
						<ContextMenu key={n.id}>
							<WithTooltip content={t("Pulsa y elige una carta para atarla")}>
								<ContextMenuTrigger asChild>{stickyNote}</ContextMenuTrigger>
							</WithTooltip>
							<NoteMenu nota={n} />
						</ContextMenu>
					);
				})}
		</div>
	);
}

/** El menú de una nota mía: editarla, atarla, temporal o fija, privada o pública, borrarla. */
function NoteMenu({ nota: note }: { nota: Note }) {
	const { t } = useLang();
	return (
		<ContextualContent className="w-56 text-xs">
			<ContextMenuItem
				onSelect={() =>
					useScreen.getState().abrir({ tipo: "nota", carta: note.carta ?? null, nota: note })
				}
			>
				<Icon icon="lucide:pencil" />
				{t("Editar nota…")}
			</ContextMenuItem>
			{note.carta == null ? (
				<ContextMenuItem onSelect={() => attachNote(note.id)}>
					<Icon icon="game-icons:pin" />
					{t("Atar a una carta")}
				</ContextMenuItem>
			) : (
				<ContextMenuItem
					onSelect={() => void perform({ que: "atarNota", id: note.id, carta: null })}
				>
					<Icon icon="lucide:unlink" />
					{t("Soltar de la carta")}
				</ContextMenuItem>
			)}
			<ContextMenuSeparator />
			<ContextMenuItem onSelect={() => void edit(note, { temporal: !note.temporal })}>
				<Icon icon="game-icons:hourglass" />
				{note.temporal ? t("Hacerla fija") : t("Hacerla temporal")}
			</ContextMenuItem>
			<ContextMenuItem onSelect={() => void edit(note, { privada: !note.privada })}>
				<Icon icon={note.privada ? "lucide:lock-open" : "lucide:lock"} />
				{note.privada ? t("Hacerla pública") : t("Hacerla privada")}
			</ContextMenuItem>
			<ContextMenuSeparator />
			<ContextMenuItem
				variant="destructive"
				onSelect={() => void perform({ que: "quitarNota", id: note.id })}
			>
				<Icon icon="lucide:trash-2" />
				{t("Borrar nota")}
			</ContextMenuItem>
		</ContextualContent>
	);
}

/**
 * Lo de las notas en el menú de una carta del campo: escribir una atada a
 * ella y, de las mías que lleva, editarlas o soltarlas.
 */
export function CardMenuNotes({ carta: card }: { carta: CardId }) {
	const { t } = useLang();
	const me = useTable((s) => s.yo);
	const ownNotes = useTable(
		useShallow((s) =>
			(s.general?.notas ?? NONE).filter((n) => n.carta === card && n.autor === s.yo),
		),
	);
	const replaying = useReplay((s) => s.activa !== null);
	if (me === null || replaying) return null;
	return (
		<>
			<ContextMenuItem onSelect={() => useScreen.getState().abrir({ tipo: "nota", carta: card })}>
				<Icon icon="lucide:sticky-note" />
				{t("Añadir nota…")}
			</ContextMenuItem>
			{ownNotes.map((n) => (
				<ContextMenuItem
					key={n.id}
					onSelect={() => useScreen.getState().abrir({ tipo: "nota", carta: card, nota: n })}
				>
					<Icon icon="lucide:pencil" />
					<span className="truncate">{t("Editar «{texto}»", { texto: n.texto })}</span>
				</ContextMenuItem>
			))}
			{ownNotes.length > 0 && (
				<ContextMenuItem onSelect={() => detachNotesFrom(card)}>
					<Icon icon="lucide:unlink" />
					{t("Soltar mis notas")}
				</ContextMenuItem>
			)}
		</>
	);
}
