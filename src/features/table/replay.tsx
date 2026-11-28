import { useCallback, useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { SelectField } from "@/components/fields";
import { Icon } from "@/components/icon";
import { standaloneTranslation, useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Slider } from "@/components/ui/slider";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { errorMessage } from "@/lib/errors";
import { call } from "@/lib/ipc";
import { useReplay } from "@/stores/replay-store";
import { useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { isSubscribed, subscribe } from "./connection";
import { forgetPositions } from "./flip";
import { formatDuration } from "./game-end-logic";
import { originalsWithoutImage } from "./originals";
import {
	moveDuration,
	nextMilestone,
	pauseBetween,
	previousMilestone,
	SPEEDS,
} from "./replay-logic";

/**
 * **La repetición de una partida terminada** (H3): la mesa en «solo mirar»
 * con una línea de tiempo. Rust (`mesa/repeticion.rs`) calcula la partida de
 * cada punto; aquí solo se elige a dónde ir, a qué ritmo y como quién se mira.
 */
const EVERYTHING = "todo";

/** Abre una partida del historial y va a la mesa a verla. */
export async function viewHistoryReplay(id: string): Promise<boolean> {
	try {
		const v = await call("replay_open", { id });
		useReplay.getState().poner(v);
		if (!isSubscribed()) await subscribe();
		void originalsWithoutImage();
		useUi.getState().setVista("mesa");
		return true;
	} catch (e) {
		toast.error(errorMessage(e, standaloneTranslation));
		return false;
	}
}

/** Repite la partida que acaba de terminar, sin salir de la mesa. */
export async function viewCurrentReplay(): Promise<boolean> {
	try {
		useReplay.getState().poner(await call("replay_current"));
		void originalsWithoutImage();
		return true;
	} catch (e) {
		toast.error(errorMessage(e, standaloneTranslation));
		return false;
	}
}

export async function leaveReplay() {
	try {
		await call("replay_leave");
	} catch (e) {
		toast.error(errorMessage(e, standaloneTranslation));
	}
	const fromHistory = useReplay.getState().activa?.desdeHistorial ?? false;
	useReplay.getState().poner(null);
	if (fromHistory) useTable.getState().cerrar();
}

/** La barra de abajo: tiempo, reproducir, saltos, velocidad y «ver como». */
export function ReplayBar() {
	const { t } = useLang();
	const rep = useReplay((s) => s.activa);
	const put = useReplay((s) => s.poner);
	const players = useTable((s) => s.jugadores);
	const seats = useTable((s) => s.asientos);
	const [playing, setPlaying] = useState(false);
	const [speed, setSpeed] = useState(1);
	// Se pide solo el último destino mientras se arrastra: no se encolan.
	const requested = useRef<{ pos: number; como: number | null } | null>(null);
	const inProgress = useRef(false);
	const currentSpeed = useRef(speed);
	currentSpeed.current = speed;

	const goTo = useCallback(
		async (pos: number, how: number | null) => {
			requested.current = { pos, como: how };
			if (inProgress.current) return;
			inProgress.current = true;
			try {
				while (requested.current) {
					const p = requested.current;
					requested.current = null;
					// Antes de pedirlo: la vista llega por el canal y las cartas ya tienen
					// que saber si se deslizan hasta su sitio nuevo y cuánto.
					const now = useReplay.getState();
					const ms =
						p.como === (now.activa?.como ?? null)
							? moveDuration(now.activa?.pos ?? p.pos, p.pos, currentSpeed.current)
							: 0;
					// Un salto no se desliza: lo de antes no es de donde vienen las cartas.
					if (ms === 0) forgetPositions();
					now.animar(ms);
					put(await call("replay_seek", { pos: p.pos, asPlayer: p.como }));
				}
			} catch (e) {
				toast.error(errorMessage(e, standaloneTranslation));
				setPlaying(false);
			} finally {
				inProgress.current = false;
			}
		},
		[put],
	);

	const pos = rep?.pos ?? 0;
	const total = rep?.total ?? 0;
	const how = rep?.como ?? null;

	// Reproducir: el siguiente evento llega tras el hueco real, acotado y acelerado.
	useEffect(() => {
		if (!playing || !rep) return;
		if (pos >= total) {
			setPlaying(false);
			return;
		}
		const wait = pauseBetween(rep.tMs[pos - 1], rep.tMs[pos], speed);
		const id = window.setTimeout(() => void goTo(pos + 1, how), wait);
		return () => window.clearTimeout(id);
	}, [playing, rep, pos, total, speed, how, goTo]);

	// Atajos: espacio, flechas, Inicio y Fin.
	useEffect(() => {
		const handleKey = (e: KeyboardEvent) => {
			const t = e.target as HTMLElement | null;
			if (t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.isContentEditable)) return;
			// Un botón o el deslizador con el foco ya responden a esas teclas: no dos veces.
			if (t?.closest("button, [role='slider']")) return;
			if (e.code === "Space") setPlaying((r) => !r);
			else if (e.code === "ArrowRight") void goTo(Math.min(total, pos + 1), how);
			else if (e.code === "ArrowLeft") void goTo(Math.max(0, pos - 1), how);
			else if (e.code === "Home") void goTo(0, how);
			else if (e.code === "End") void goTo(total, how);
			else return;
			e.preventDefault();
		};
		window.addEventListener("keydown", handleKey);
		return () => window.removeEventListener("keydown", handleKey);
	}, [goTo, pos, total, how]);

	if (!rep) return null;
	const milestone = [...rep.hitos].reverse().find((h) => h.pos <= pos);
	const start = rep.tMs[0] ?? 0;
	const now = pos === 0 ? start : (rep.tMs[pos - 1] ?? start);
	const name = (id: number) => players[id]?.nombre ?? "?";

	return (
		<div
			className="absolute bottom-2 left-1/2 z-[7000] flex w-[min(860px,94%)] -translate-x-1/2 flex-col gap-1.5 rounded-xl border border-white/10 bg-black/70 px-3 py-2 text-white shadow-lg backdrop-blur-md"
			data-tutorial="mesa-repeticion"
		>
			<div className="flex items-center gap-2 text-xs">
				<span className="font-medium">{t("Repetición")}</span>
				<span className="truncate text-white/70">
					{milestone
						? t("Turno {n} · ronda {r}", { n: milestone.turno, r: milestone.ronda }) +
							" · " +
							name(milestone.activo)
						: t("Antes del primer turno")}
				</span>
				<span className="ml-auto text-white/60 tabular-nums">
					{formatDuration(now - start)} / {formatDuration((rep.tMs[total - 1] ?? start) - start)}
				</span>
			</div>
			<div className="relative">
				<Slider
					min={0}
					max={Math.max(1, total)}
					step={1}
					value={[pos]}
					onValueChange={([v]) => void goTo(v ?? 0, how)}
					aria-label={t("Línea de tiempo")}
				/>
				{rep.hitos.map((h) => (
					<span
						key={h.pos}
						className="pointer-events-none absolute top-1/2 h-2.5 w-px -translate-y-1/2 bg-white/40"
						style={{ left: `${(h.pos / Math.max(1, total)) * 100}%` }}
					/>
				))}
			</div>
			<div className="flex flex-wrap items-center gap-1">
				<ControlButton ayuda={t("Al principio")} onClick={() => void goTo(0, how)}>
					<Icon icon="lucide:skip-back" className="size-4" />
				</ControlButton>
				<ControlButton
					ayuda={t("Turno anterior")}
					onClick={() => void goTo(previousMilestone(rep.hitos, pos), how)}
				>
					<Icon icon="lucide:chevrons-left" className="size-4" />
				</ControlButton>
				<ControlButton
					ayuda={playing ? t("Pausar") : t("Reproducir")}
					onClick={() => {
						if (!playing && pos >= total) void goTo(0, how);
						setPlaying((r) => !r);
					}}
				>
					{playing ? (
						<Icon icon="lucide:pause" className="size-4" />
					) : (
						<Icon icon="lucide:play" className="size-4" />
					)}
				</ControlButton>
				<ControlButton
					ayuda={t("Turno siguiente")}
					onClick={() => void goTo(nextMilestone(rep.hitos, pos, total), how)}
				>
					<Icon icon="lucide:chevrons-right" className="size-4" />
				</ControlButton>
				<ControlButton ayuda={t("Al final")} onClick={() => void goTo(total, how)}>
					<Icon icon="lucide:skip-forward" className="size-4" />
				</ControlButton>
				<span className="mx-1 whitespace-nowrap text-[11px] text-white/60 tabular-nums">
					{pos} / {total}
				</span>
				<span className="ml-auto flex flex-wrap items-center justify-end gap-1.5 whitespace-nowrap text-[11px]">
					<span className="text-white/60">{t("Velocidad")}</span>
					<SelectField<string>
						valor={String(speed)}
						onChange={(v) => setSpeed(Number(v))}
						opciones={SPEEDS.map((v) => ({ valor: String(v), etiqueta: `${v}×` }))}
						ancho="w-20"
						ariaLabel={t("Velocidad")}
					/>
					<span className="text-white/60">{t("Ver como")}</span>
					<SelectField<string>
						valor={how === null ? EVERYTHING : String(how)}
						onChange={(v) => void goTo(pos, v === EVERYTHING ? null : Number(v))}
						opciones={[
							{ valor: EVERYTHING, etiqueta: t("Todo a la vista") },
							...seats.map((id) => ({ valor: String(id), etiqueta: name(id) })),
						]}
						ancho="w-44"
						ariaLabel={t("Ver como")}
					/>
					<Button
						size="sm"
						variant="outline"
						className="h-7 border-white/20 bg-transparent text-white hover:bg-white/10 hover:text-white"
						onClick={() => void leaveReplay()}
					>
						<Icon icon="lucide:log-out" className="size-4" />
						{t("Salir de la repetición")}
					</Button>
				</span>
			</div>
		</div>
	);
}

function ControlButton({
	ayuda: help,
	onClick,
	children,
}: {
	ayuda: string;
	onClick: () => void;
	children: React.ReactNode;
}) {
	return (
		<WithTooltip content={help}>
			<Button
				size="icon-sm"
				variant="ghost"
				onClick={onClick}
				aria-label={help}
				className="text-white hover:bg-white/10 hover:text-white"
			>
				{children}
			</Button>
		</WithTooltip>
	);
}
