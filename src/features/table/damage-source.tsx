import { useEffect, useRef } from "react";
import { create } from "zustand";
import { useShallow } from "zustand/react/shallow";
import type { PlayerId } from "@/bindings/PlayerId";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import { useNet } from "@/stores/net-store";
import { useTable } from "@/stores/table-store";
import { DAMAGE_SETTLE_MS, lifeLost, PROMPT_MS, shouldAskDamage } from "./death-logic";

type DamagePrompt = { jugador: PlayerId; dano: number };

/**
 * Lo que se sabe de quién hizo el último daño a cada jugador (solo en esta
 * pantalla: sirve para apuntar quién lo eliminó) y la pregunta abierta.
 */
export const useDamageSource = create<{
	ultimo: Record<number, PlayerId>;
	pregunta: DamagePrompt | null;
	apuntar: (player: PlayerId, who: PlayerId) => void;
	preguntar: (p: DamagePrompt | null) => void;
	limpiar: () => void;
}>((set) => ({
	ultimo: {},
	pregunta: null,
	apuntar: (player, who) =>
		set((s) => ({ ultimo: { ...s.ultimo, [player]: who }, pregunta: null })),
	preguntar: (prompt) => set({ pregunta: prompt }),
	limpiar: () => set({ ultimo: {}, pregunta: null }),
}));

/** La vida que cuenta de cada asiento (la del equipo si es compartida). */
function livesOf(s: ReturnType<typeof useTable.getState>): number[] {
	return s.asientos.map((id) => {
		const j = s.jugadores[id];
		const e = j?.equipo != null ? s.general?.equipos.find((x) => x.id === j.equipo) : undefined;
		return e?.vidaCompartida ?? j?.vida ?? 0;
	});
}

/**
 * **¿De quién fue el daño?** Cuando a alguien le hacen mucho daño de golpe
 * en el turno de otro, se le pregunta de quién vino, con un clic para el del
 * turno. Si no se contesta, no se apunta nada (como antes).
 */
export function DamageSourcePrompt() {
	const { t } = useLang();
	const lives = useTable(useShallow(livesOf));
	const prompt = useDamageSource((s) => s.pregunta);
	const previous = useRef<number[] | null>(null);
	const accumulated = useRef<Record<number, number>>({});
	const timer = useRef<number | null>(null);

	// Una partida nueva: se olvida lo de la anterior. También al reiniciar o en
	// la siguiente de un encuentro, que siguen en la misma mesa y empiezan por el
	// mulligan.
	const isActive = useTable((s) => s.activa);
	const inMulligan = useTable((s) => s.general?.mulligan != null);
	useEffect(() => {
		if (!isActive || inMulligan) {
			useDamageSource.getState().limpiar();
			previous.current = null;
			accumulated.current = {};
		}
	}, [isActive, inMulligan]);

	useEffect(() => {
		const before = previous.current;
		previous.current = lives;
		if (!before || before.length !== lives.length) return;
		let any = false;
		lives.forEach((v, i) => {
			const lost = lifeLost(before[i] ?? v, v);
			if (lost > 0) {
				accumulated.current[i] = (accumulated.current[i] ?? 0) + lost;
				any = true;
			} else if (v > (before[i] ?? v)) {
				// Si se recupera vida, lo de antes ya no cuenta.
				accumulated.current[i] = 0;
			}
		});
		if (!any) return;
		if (timer.current !== null) window.clearTimeout(timer.current);
		timer.current = window.setTimeout(() => {
			timer.current = null;
			const m = useTable.getState();
			const total = accumulated.current;
			accumulated.current = {};
			const active = m.general?.turno.activo ?? 0;
			const living = m.asientos.filter((id) => m.jugadores[id]?.eliminado == null);
			const online = useNet.getState().papel !== null;
			const me = m.yo ?? 0;
			const seen = new Set<number>();
			for (const [i, id] of m.asientos.entries()) {
				const damage = total[i] ?? 0;
				const team = m.jugadores[id]?.equipo;
				// Con vida compartida, una pregunta por equipo basta.
				if (team != null) {
					if (seen.has(team)) continue;
					seen.add(team);
				}
				if (
					shouldAskDamage({
						total: damage,
						jugador: id,
						activo: active,
						vivos: living,
						controlado: !online || id === me,
						terminada: m.general?.fin != null || m.general?.mulligan != null,
					})
				) {
					useDamageSource.getState().preguntar({ jugador: id, dano: damage });
					return;
				}
			}
		}, DAMAGE_SETTLE_MS);
	}, [lives]);

	useEffect(
		() => () => {
			if (timer.current !== null) window.clearTimeout(timer.current);
		},
		[],
	);

	// Sin contestar, la pregunta se va sola.
	useEffect(() => {
		if (!prompt) return;
		const id = window.setTimeout(() => useDamageSource.getState().preguntar(null), PROMPT_MS);
		return () => window.clearTimeout(id);
	}, [prompt]);

	const seats = useTable(useShallow((s) => s.asientos));
	const players = useTable((s) => s.jugadores);
	const active = useTable((s) => s.general?.turno.activo ?? 0);
	if (!prompt) return null;
	const who = players[prompt.jugador];
	if (!who) return null;
	const candidates = seats
		.filter((id) => id !== prompt.jugador && players[id]?.eliminado == null)
		.sort((a, b) => Number(b === active) - Number(a === active));
	return (
		<div className="absolute top-14 left-1/2 z-[7500] flex max-w-[90%] -translate-x-1/2 flex-col gap-1.5 rounded-xl border border-white/15 bg-black/85 p-2.5 text-xs text-white shadow-lg backdrop-blur-md">
			<div className="flex items-center gap-2">
				<Icon icon="game-icons:crossed-swords" className="size-3.5 text-amber-400" />
				<span>
					{t("{quien} ha recibido {dano} de daño en el turno de otro. ¿De quién fue?", {
						quien: who.nombre,
						dano: prompt.dano,
					})}
				</span>
				<button
					type="button"
					aria-label={t("Cerrar")}
					className="ml-auto rounded p-0.5 text-white/60 hover:bg-white/10 [[data-tactil]_&]:flex [[data-tactil]_&]:size-11 [[data-tactil]_&]:items-center [[data-tactil]_&]:justify-center"
					onClick={() => useDamageSource.getState().preguntar(null)}
				>
					<Icon icon="lucide:x" className="size-3.5" />
				</button>
			</div>
			<div className="flex flex-wrap gap-1.5">
				{candidates.map((id) => (
					<Button
						key={id}
						size="sm"
						variant={id === active ? "default" : "secondary"}
						className={cn("gap-1.5", id !== active && "text-foreground")}
						onClick={() => useDamageSource.getState().apuntar(prompt.jugador, id)}
					>
						<span
							className="size-2 rounded-full"
							style={{ background: players[id]?.color ?? "transparent" }}
						/>
						{players[id]?.nombre}
					</Button>
				))}
				<Button
					size="sm"
					variant="ghost"
					className="text-white/70"
					onClick={() => useDamageSource.getState().preguntar(null)}
				>
					{t("No importa")}
				</Button>
			</div>
		</div>
	);
}
