import { useMemo } from "react";
import type { PlayerId } from "@/bindings/PlayerId";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { TapHelp } from "@/components/tap-help";

import { cn } from "@/lib/utils";
import { useTable } from "@/stores/table-store";
import { commandersOf } from "./commander-damage";

/**
 * **Lo que lleva encima un jugador**, a la vista: veneno, el daño de cada
 * comandante, monarca, iniciativa, bendición de la ciudad y, con varios
 * jugadores, la bandera de quien empezó (de ahí se cuentan las rondas). Rojo lo
 * que ya llega al límite (el motor solo avisa; quién queda fuera lo confirma la
 * persona). `pequeno`: la cabecera de las miniaturas.
 */
export function PlayerMarks({
	jugador: player,
	pequeno: small = false,
	className,
}: {
	jugador: PlayerId;
	pequeno?: boolean;
	className?: string;
}) {
	const { t } = useLang();
	const j = useTable((s) => s.jugadores[player]);
	const designations = useTable((s) => s.general?.designaciones);
	const first = useTable((s) => s.asientos.length > 1 && s.general?.turno.primero === player);
	const poisonLimit = useTable((s) => s.opciones?.limiteVeneno ?? 10);
	const commanderLimit = useTable((s) => s.opciones?.limiteComandante ?? 21);
	const cards = useTable((s) => s.cartas);
	const names = useMemo(
		() => Object.fromEntries(commandersOf(cards).map((c) => [c.id, c.nombre])),
		[cards],
	);
	if (!j) return null;
	const commanders = Object.entries(j.danoComandante).filter(([, n]) => n > 0);
	const monarch = designations?.monarca === player;
	const initiative = designations?.iniciativa === player;
	const blessing = designations?.bendicion.includes(player) ?? false;
	if (!j.veneno && commanders.length === 0 && !monarch && !initiative && !blessing && !first) {
		return null;
	}
	const icon = small ? "size-3" : "size-3.5";
	const marker = cn(
		"flex shrink-0 items-center gap-0.5 rounded-full tabular-nums",
		small ? "text-[11px]" : "bg-black/60 px-1.5 py-0.5 text-xs text-white shadow backdrop-blur-sm",
	);
	return (
		<span className={cn("flex items-center gap-1", className)}>
			{first && (
				<TapHelp ayuda={t("Primer jugador")}>
					<span className={marker}>
						<Icon icon="lucide:flag" className={icon} />
					</span>
				</TapHelp>
			)}
			{monarch && (
				<TapHelp ayuda={t("Monarca")}>
					<span className={cn(marker, "text-amber-300")}>
						<Icon icon="game-icons:crown" className={icon} />
					</span>
				</TapHelp>
			)}
			{initiative && (
				<TapHelp ayuda={t("Tiene la iniciativa")}>
					<span className={cn(marker, "text-sky-300")}>
						<Icon icon="game-icons:dungeon-gate" className={icon} />
					</span>
				</TapHelp>
			)}
			{blessing && (
				<TapHelp ayuda={t("Bendición de la ciudad")}>
					<span className={cn(marker, "text-yellow-200")}>
						<Icon icon="game-icons:castle" className={icon} />
					</span>
				</TapHelp>
			)}
			{j.veneno > 0 && (
				<TapHelp ayuda={t("Veneno")}>
					<span className={cn(marker, j.veneno >= poisonLimit ? "text-rose-400" : "text-lime-300")}>
						<Icon icon="game-icons:poison-bottle" className={icon} />
						{j.veneno}
					</span>
				</TapHelp>
			)}
			{commanders.map(([id, n]) => (
				<TapHelp key={id} ayuda={t("Daño de {nombre}", { nombre: names[Number(id)] ?? "" })}>
					<span className={cn(marker, n >= commanderLimit ? "text-rose-400" : "text-orange-200")}>
						<Icon icon="game-icons:crowned-skull" className={icon} />
						{n}
					</span>
				</TapHelp>
			))}
		</span>
	);
}
