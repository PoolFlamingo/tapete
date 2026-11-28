import { useShallow } from "zustand/react/shallow";
import type { CardView } from "@/bindings/CardView";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { cn } from "@/lib/utils";
import { NONE, useTable } from "@/stores/table-store";
import { LABEL_COLORS } from "./colors";
import { counterName, isTemporary, MANA_COLORS, manaOf, withoutTemporary } from "./counters";
import { ptOf } from "./pt";

/** Abreviatura de un contador para la insignia (los de fuerza y resistencia, enteros). */
function shortLabel(kind: string): string {
	if (kind.includes("/")) return kind;
	return kind.slice(0, 5).toUpperCase();
}

/**
 * Lo que se pinta encima de una carta del campo: contadores, fuerza y
 * resistencia cambiadas, etiquetas, palabras clave, cantidad del montón e
 * insignias «Robada» y «Copia» (ficha que copia otra carta).
 */
export function Badges({ c, yo: me }: { c: CardView; yo: number | null }) {
	const { t } = useLang();
	const pt = ptOf(c);
	const players = useTable((s) => s.jugadores);
	const counters = Object.entries(c.contadores);
	const stolen = c.controlador !== c.dueno;
	const isCopy = c.esFicha && c.copiaDe !== null;
	const notes = useTable(
		useShallow((s) => (s.general?.notas ?? NONE).filter((n) => n.carta === c.id)),
	);
	return (
		<>
			{c.etiquetas.length > 0 && (
				<div className="pointer-events-none absolute inset-x-0.5 top-[14%] flex flex-col items-center gap-0.5">
					{c.etiquetas.map((e) => (
						<span
							key={e.texto}
							className="max-w-full truncate rounded px-1 text-[9px] font-semibold text-white shadow"
							style={{ background: LABEL_COLORS[e.color] ?? "#78716c" }}
						>
							{e.texto}
						</span>
					))}
				</div>
			)}
			{counters.length > 0 && (
				<div className="pointer-events-none absolute top-1/2 left-0.5 flex -translate-y-1/2 flex-col gap-0.5">
					{counters.map(([kind, n]) => {
						const mana = manaOf(kind);
						return (
							<span
								key={kind}
								className={cn(
									"flex items-center gap-0.5 rounded-full bg-black/80 px-1.5 text-[10px] leading-4 font-bold text-white ring-1",
									isTemporary(kind) ? "ring-amber-300/80" : "ring-white/30",
								)}
							>
								{isTemporary(kind) && (
									<Icon icon="lucide:clock" className="size-2.5 text-amber-300" />
								)}
								{mana ? (
									<>
										<span
											className="size-2.5 rounded-full ring-1 ring-white/50"
											style={{ background: MANA_COLORS[mana] }}
										/>
										{n}
									</>
								) : (
									<>
										{shortLabel(withoutTemporary(kind))}
										{n > 1 || kind.includes("/") ? ` ×${n}` : ""}
									</>
								)}
							</span>
						);
					})}
				</div>
			)}
			{(stolen ||
				isCopy ||
				c.devolverA !== null ||
				c.noEndereza ||
				c.faseFuera ||
				notes.length > 0) && (
				// Las dos esquinas de arriba, en una capa que mide lo que la carta: `@max-…`
				// quita el texto de una carta pequeña y `cqw` reparte el ancho para que las
				// de un lado nunca pisen las del otro.
				<div className="pointer-events-none absolute inset-0 @container">
					{(stolen || isCopy) && (
						// A la izquierda y apiladas, sin pisarse entre ellas. Abajo taparían la
						// fuerza y resistencia y el texto de una carta pequeña.
						<div className="absolute top-0.5 left-0.5 flex max-w-[50cqw] flex-col items-start gap-0.5">
							{stolen && (
								<StatusLabel
									icono="lucide:hand"
									texto={c.controlador === me ? t("Robada") : t("Prestada")}
									className="bg-rose-600/90 text-white"
								/>
							)}
							{isCopy && (
								<StatusLabel
									icono="lucide:copy"
									texto={t("Copia")}
									className="bg-violet-600/90 text-white"
								/>
							)}
						</div>
					)}
					{(c.devolverA !== null || c.noEndereza || c.faseFuera || notes.length > 0) && (
						// A la derecha, lo que dura sobre la carta: el control prestado, que no se
						// endereza, que está fuera de fase y sus notas.
						<div className="absolute top-0.5 right-0.5 flex max-w-[45cqw] flex-col items-end gap-0.5">
							{c.devolverA !== null && (
								<StatusLabel
									icono="lucide:clock"
									texto={players[c.devolverA]?.nombre ?? ""}
									className="bg-black/80 text-amber-300 ring-1 ring-amber-300/80"
								/>
							)}
							<div className="flex flex-wrap justify-end gap-0.5">
								{c.noEndereza && (
									<StatusBadge icono="game-icons:padlock" ayuda={t("No se endereza")} />
								)}
								{c.faseFuera && (
									<StatusBadge icono="game-icons:portal" ayuda={t("Fuera de fase")} />
								)}
								{notes.length > 0 && (
									<Tooltip>
										<TooltipTrigger asChild>
											<span className="pointer-events-auto flex h-4 items-center gap-0.5 rounded-full bg-amber-300 px-1 text-[9px] font-bold text-black shadow ring-1 ring-black/30">
												<Icon icon="lucide:sticky-note" className="size-2.5" />
												{notes.length > 1 && notes.length}
											</span>
										</TooltipTrigger>
										<TooltipContent className="max-w-60 text-xs">
											{notes.map((n) => (
												<p key={n.id} className="break-words whitespace-pre-wrap">
													<span
														className="mr-1 inline-block size-2 rounded-full align-middle"
														style={{ background: players[n.autor]?.color }}
													/>
													{n.texto}
												</p>
											))}
										</TooltipContent>
									</Tooltip>
								)}
							</div>
						</div>
					)}
				</div>
			)}
			{c.palabrasClave.length > 0 && (
				<div className="pointer-events-none absolute right-0.5 bottom-[22%] flex max-w-[70%] flex-wrap justify-end gap-0.5">
					{c.palabrasClave.map((p) => (
						<span
							key={p}
							className={cn(
								"flex items-center gap-0.5 rounded bg-sky-700/90 px-1 text-[8px] leading-3 text-white",
								isTemporary(p) && "ring-1 ring-amber-300/80",
							)}
						>
							{isTemporary(p) && <Icon icon="lucide:clock" className="size-2 text-amber-300" />}
							{counterName(p, t)}
						</span>
					))}
				</div>
			)}
			{pt && (
				<span
					className={cn(
						"pointer-events-none absolute right-0.5 bottom-0.5 rounded px-1 text-[11px] font-bold tabular-nums",
						pt.cambiada ? "bg-amber-400 text-black" : "bg-black/75 text-white",
					)}
				>
					{pt.f}/{pt.r}
				</span>
			)}
			{c.cantidad > 1 && (
				<span className="pointer-events-none absolute -top-2 -right-2 rounded-full bg-primary px-1.5 text-[11px] font-bold text-primary-foreground shadow">
					×{c.cantidad}
				</span>
			)}
			{c.habilidad && (
				<span className="pointer-events-none absolute inset-x-1 bottom-1 line-clamp-3 rounded bg-black/80 px-1 text-[9px] text-white">
					{c.habilidad}
				</span>
			)}
		</>
	);
}

/** Una etiqueta de símbolo y texto; con la carta pequeña, solo el símbolo. */
function StatusLabel({
	icono: icon,
	texto: text,
	className,
}: {
	icono: string;
	texto: string;
	className: string;
}) {
	return (
		<span
			role="img"
			aria-label={text}
			className={cn(
				"flex max-w-full items-center gap-0.5 rounded px-1 py-px text-[8px] font-semibold",
				className,
			)}
		>
			<Icon icon={icon} className="size-2.5 shrink-0" />
			<span className="min-w-0 truncate @max-[96px]:hidden">{text}</span>
		</span>
	);
}

/** Un estado de la carta que dura (no se endereza, fuera de fase), con su explicación. */
function StatusBadge({ icono: icon, ayuda: help }: { icono: string; ayuda: string }) {
	return (
		<WithTooltip content={help}>
			<span className="pointer-events-auto flex size-4 items-center justify-center rounded-full bg-black/80 text-amber-300 shadow ring-1 ring-amber-300/80">
				<Icon icon={icon} className="size-2.5" />
			</span>
		</WithTooltip>
	);
}
