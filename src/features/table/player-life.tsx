import { useRef, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import type { PlayerId } from "@/bindings/PlayerId";
import { ContextualContent } from "@/components/contextual-content";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	ContextMenu,
	ContextMenuItem,
	ContextMenuSeparator,
	ContextMenuSub,
	ContextMenuSubContent,
	ContextMenuSubTrigger,
	ContextMenuTrigger,
} from "@/components/ui/context-menu";
import { cn } from "@/lib/utils";
import { useNet } from "@/stores/net-store";
import { useOriginals } from "@/stores/originals-store";
import { useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { perform } from "./actions";
import { PLAYER_COUNTERS } from "./colors";
import { safeDelta } from "./commander-damage";
import * as op from "./operations";
import { toggleOriginals } from "./originals";
import { PlayerMarks } from "./player-marks";
import { askNumber, useScreen } from "./screen";
import { useMobileTable } from "./table-format";

/** Los «−» y «+» de la vida con el dedo (44 px) y en el móvil (~39 px: dos marcadores de
 * 44 px se comían el campo de un teléfono de lado). */
export const PLUS_MINUS_TOUCH = "[[data-tactil]_&]:min-h-11 [[data-tactil]_&]:min-w-11";
export const PLUS_MINUS_MOBILE = "min-h-9 min-w-9";

/** Lo que se espera a que paren los clics de vida para mandarlos juntos, en ms. */
const BATCH_MS = 700;

/**
 * **La vida de un jugador** (`capturas/pablo/05`): clic en − y + (o la
 * rueda) suma; los clics seguidos se juntan en un solo evento y se enseña
 * la suma («40 + 2 = 42»). Con su menú: daño, veneno, comandante,
 * contadores, designaciones, revelar la mano y conceder. Junto a ella, el
 * botón de pasar el turno y los contadores que se hayan elegido.
 *
 * `ajena`: la de otro jugador, sobre su tablero cuando se le mira (en red);
 * sin el botón de pasar el turno ni lo que solo hace uno mismo (drenar,
 * revelar la mano, terminar). `conNombre`: con su nombre delante, para que
 * se sepa de quién es.
 */
export function PlayerLife({
	jugador: player,
	ajena: isOthers = false,
	conNombre: withName = false,
}: {
	jugador: PlayerId;
	ajena?: boolean;
	conNombre?: boolean;
}) {
	const { t } = useLang();
	const j = useTable((s) => s.jugadores[player]);
	const active = useTable((s) => s.general?.turno.activo === player);
	const mulligan = useTable((s) => s.general?.mulligan != null);
	const team = useTable((s) =>
		j?.equipo != null ? s.general?.equipos.find((e) => e.id === j.equipo) : undefined,
	);
	const trackers = useUi((s) => s.mesa.trackers);
	// En el móvil, «Pasar turno» es el botón redondo de arriba (`movil/controles.tsx`).
	const mobile = useMobileTable();
	// Quien solo mira ve la vida y los contadores, sin −/+ ni menú: no puede cambiarlos.
	const viewOnly = useNet((s) => s.papel === "espectador");
	const [pending, setPending] = useState(0);
	const timer = useRef<number | null>(null);
	const accumulated = useRef(0);
	if (!j) return null;
	const life = team?.vidaCompartida ?? j.vida;

	const add = (d: number) => {
		accumulated.current += d;
		setPending(accumulated.current);
		if (timer.current) window.clearTimeout(timer.current);
		timer.current = window.setTimeout(() => {
			const n = accumulated.current;
			accumulated.current = 0;
			timer.current = null;
			setPending(0);
			if (n !== 0) void perform({ que: "vida", jugador: player, delta: n });
		}, BATCH_MS);
	};

	const visibleItems = PLAYER_COUNTERS.filter(
		(c) => trackers.includes(c.tipo) || (j.contadores[c.tipo] ?? 0) !== 0,
	);
	return (
		<div
			className="flex flex-col items-end gap-1.5"
			data-tutorial={isOthers ? undefined : "mesa-vida"}
		>
			<PlayerMarks jugador={player} />
			{visibleItems.length > 0 && (
				<div className="flex flex-wrap justify-end gap-1">
					{visibleItems.map((c) => (
						<span
							key={c.tipo}
							className="flex items-center gap-1 rounded-full bg-black/60 px-1.5 py-0.5 text-[10px] text-white"
						>
							{t(c.nombre)}
							{!viewOnly && (
								<button
									type="button"
									className={cn("px-0.5", mobile ? PLUS_MINUS_MOBILE : PLUS_MINUS_TOUCH)}
									onClick={() =>
										void perform({
											que: "contadorJugador",
											jugador: player,
											tipo: c.tipo,
											delta: -1,
										})
									}
								>
									−
								</button>
							)}
							<b className="tabular-nums">{j.contadores[c.tipo] ?? 0}</b>
							{!viewOnly && (
								<button
									type="button"
									className={cn("px-0.5", mobile ? PLUS_MINUS_MOBILE : PLUS_MINUS_TOUCH)}
									onClick={() =>
										void perform({
											que: "contadorJugador",
											jugador: player,
											tipo: c.tipo,
											delta: 1,
										})
									}
								>
									+
								</button>
							)}
						</span>
					))}
				</div>
			)}
			<div className="flex items-center gap-2">
				{withName && (
					<span
						className="max-w-32 truncate rounded-full px-2 py-0.5 text-[11px] font-medium text-white shadow"
						style={{ background: team?.color || j.color }}
					>
						{j.nombre}
					</span>
				)}
				{active && !mulligan && !isOthers && !mobile && (
					<Button
						size="sm"
						onClick={() => void op.passTurn()}
						className="rounded-full shadow-lg"
						data-tutorial="mesa-pasar"
					>
						{t("Pass turn")}
					</Button>
				)}
				<PlayerMenu jugador={player} ajena={isOthers}>
					<div
						// Ahí apuntan las flechas que me atacan (`flechas.tsx`).
						data-vida-de={player}
						className={cn(
							"flex items-center gap-1 rounded-full border border-white/15 bg-black/60 text-white shadow-lg backdrop-blur-md",
							mobile ? "px-1 py-0" : "px-2 py-1",
							life <= 0 && "ring-2 ring-rose-500",
						)}
						onWheel={(e) => !viewOnly && add(e.deltaY < 0 ? 1 : -1)}
					>
						{!viewOnly && (
							<button
								type="button"
								className={cn(
									"px-1.5 text-lg leading-none",
									mobile ? PLUS_MINUS_MOBILE : PLUS_MINUS_TOUCH,
								)}
								onClick={() => add(-1)}
							>
								−
							</button>
						)}
						<div
							className={cn(
								"flex flex-col items-center leading-none",
								mobile ? "min-w-9" : "min-w-12",
							)}
							// En el móvil, tocar el número abre la pantalla de vida (con veneno y comandante).
							onClick={() => mobile && useScreen.getState().setCapa("vida")}
						>
							<span className={cn("font-bold tabular-nums", mobile ? "text-xl" : "text-2xl")}>
								{life + pending}
							</span>
							{pending !== 0 && (
								<span className="text-[10px] text-white/70 tabular-nums">
									{life} {pending > 0 ? "+" : "−"} {Math.abs(pending)}
								</span>
							)}
						</div>
						{!viewOnly && (
							<button
								type="button"
								className={cn(
									"px-1.5 text-lg leading-none",
									mobile ? PLUS_MINUS_MOBILE : PLUS_MINUS_TOUCH,
								)}
								onClick={() => add(1)}
							>
								+
							</button>
						)}
					</div>
				</PlayerMenu>
			</div>
		</div>
	);
}

function PlayerMenu({
	jugador: player,
	ajena: isOthers,
	children,
}: {
	jugador: PlayerId;
	ajena: boolean;
	children: React.ReactNode;
}) {
	const { t } = useLang();
	const j = useTable((s) => s.jugadores[player]);
	const designations = useTable((s) => s.general?.designaciones);
	const commanders = useTable(
		useShallow((s) => Object.values(s.cartas).filter((c) => c.origen?.info.esComandante)),
	);
	const trackers = useUi((s) => s.mesa.trackers);
	const originals = useOriginals((s) => s.modos[player] === true);
	// Terminar la partida de todos es del anfitrión (como en la barra).
	const canManage = useNet((s) => s.papel === null || s.papel === "anfitrion");
	if (!j) return <>{children}</>;
	const toggleTracker = (kind: string) =>
		useUi.getState().setMesa({
			trackers: trackers.includes(kind) ? trackers.filter((x) => x !== kind) : [...trackers, kind],
		});
	return (
		<ContextMenu>
			<ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
			<ContextualContent className="w-64 text-xs">
				<LifeOptions jugador={player}>
					{!isOthers && (
						<>
							<ContextMenuItem
								onSelect={() =>
									askNumber(t("Drain (each opponent loses, you gain)"), 1, (n) =>
										perform({ que: "drenar", n: Math.abs(n) }),
									)
								}
							>
								<Icon icon="game-icons:flame" />
								{t("Drain…")}
							</ContextMenuItem>
							<ContextMenuItem
								onSelect={() =>
									askNumber(t("Life to everyone (negative: damage)"), -1, (n) =>
										perform({ que: "vidaATodos", delta: n, soloOponentes: false }),
									)
								}
							>
								<Icon icon="game-icons:hearts" />
								{t("Life to everyone…")}
							</ContextMenuItem>
						</>
					)}
				</LifeOptions>
				{commanders.length > 0 && (
					<ContextMenuSub>
						<ContextMenuSubTrigger>
							<Icon icon="game-icons:crown" />
							{t("Commander damage")}
						</ContextMenuSubTrigger>
						<ContextMenuSubContent className="text-xs">
							{commanders.map((c) => (
								<ContextMenuItem
									key={c.id}
									onSelect={() =>
										askNumber(
											t("Damage from {nombre}", { nombre: c.origen?.nombre ?? "" }),
											1,
											(n) =>
												perform({
													que: "danoComandante",
													jugador: player,
													comandante: c.id,
													delta: safeDelta(j.danoComandante[c.id] ?? 0, n),
												}),
										)
									}
								>
									{c.origen?.nombre} · {j.danoComandante[c.id] ?? 0}
								</ContextMenuItem>
							))}
							<ContextMenuSeparator />
							<ContextMenuItem
								onSelect={() => useScreen.getState().abrir({ tipo: "danoComandante" })}
							>
								{t("Commander damage table…")}
							</ContextMenuItem>
						</ContextMenuSubContent>
					</ContextMenuSub>
				)}
				<ContextMenuSub>
					<ContextMenuSubTrigger>
						<Icon icon="lucide:hash" />
						{t("Counters")}
					</ContextMenuSubTrigger>
					<ContextMenuSubContent className="w-52 text-xs">
						{PLAYER_COUNTERS.map((c) => (
							<ContextMenuItem key={c.tipo} onSelect={() => toggleTracker(c.tipo)}>
								{trackers.includes(c.tipo) ? "✓ " : ""}
								{t(c.nombre)}
							</ContextMenuItem>
						))}
					</ContextMenuSubContent>
				</ContextMenuSub>
				<ContextMenuSeparator />
				<ContextMenuItem
					onSelect={() =>
						perform({
							que: "designar",
							tipo: "monarca",
							a: designations?.monarca === player ? null : player,
						})
					}
				>
					<Icon icon="game-icons:crown" />
					{designations?.monarca === player ? t("Stop being the monarch") : t("Become the monarch")}
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() =>
						perform({
							que: "designar",
							tipo: "iniciativa",
							a: designations?.iniciativa === player ? null : player,
						})
					}
				>
					<Icon icon="game-icons:dungeon-gate" />
					{designations?.iniciativa === player
						? t("Lose the initiative")
						: t("Take the initiative")}
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() => perform({ que: "designar", tipo: "bendicion", a: player })}
				>
					<Icon icon="game-icons:castle" />
					{designations?.bendicion.includes(player)
						? t("Remove the city's blessing")
						: t("City's blessing")}
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() =>
						perform({
							que: "diaNoche",
							valor: designations?.diaNoche === "dia" ? "noche" : "dia",
						})
					}
				>
					{designations?.diaNoche === "dia" ? (
						<Icon icon="game-icons:moon" />
					) : (
						<Icon icon="game-icons:sun" />
					)}
					{designations?.diaNoche === "dia" ? t("Make it night") : t("Make it day")}
				</ContextMenuItem>
				<ContextMenuSeparator />
				{!isOthers && (
					<ContextMenuItem onSelect={() => perform({ que: "revelarMano", si: !j.manoRevelada })}>
						{j.manoRevelada ? <Icon icon="lucide:eye-off" /> : <Icon icon="lucide:eye" />}
						{j.manoRevelada ? t("Hide hand") : t("Reveal hand")}
					</ContextMenuItem>
				)}
				<ContextMenuItem onSelect={() => toggleOriginals(player)}>
					<Icon icon="lucide:languages" />
					{originals ? "✓ " : ""}
					{t("Original cards in my language")}
				</ContextMenuItem>
				{!isOthers && canManage && (
					<ContextMenuItem onSelect={() => useScreen.getState().abrir({ tipo: "terminar" })}>
						<Icon icon="game-icons:checkered-flag" />
						{t("End the game…")}
					</ContextMenuItem>
				)}
			</ContextualContent>
		</ContextMenu>
	);
}

/**
 * Lo de la vida de un jugador en un menú contextual: daño, ganar vidas (y lo
 * que se pase entre medias, `children`) y veneno. Lo usan su marcador de vida
 * y su miniatura (`tablero-mini.tsx`), así el daño va siempre a quien se
 * señala y no a quien mira.
 */
export function LifeOptions({
	jugador: player,
	children,
}: {
	jugador: PlayerId;
	children?: React.ReactNode;
}) {
	const { t } = useLang();
	const poison = useTable((s) => s.jugadores[player]?.veneno ?? 0);
	return (
		<>
			<ContextMenuItem
				onSelect={() =>
					askNumber(t("Damage"), 1, (n) =>
						perform({ que: "vida", jugador: player, delta: -Math.abs(n) }),
					)
				}
			>
				<Icon icon="game-icons:flame" />
				{t("Damage…")}
			</ContextMenuItem>
			<ContextMenuItem
				onSelect={() =>
					askNumber(t("Lifegain"), 1, (n) =>
						perform({ que: "vida", jugador: player, delta: Math.abs(n) }),
					)
				}
			>
				<Icon icon="game-icons:hearts" />
				{t("Gain life…")}
			</ContextMenuItem>
			{children}
			<ContextMenuSeparator />
			<ContextMenuItem onSelect={() => perform({ que: "veneno", jugador: player, delta: 1 })}>
				<Icon icon="game-icons:poison-bottle" />
				{t("One more poison")}
			</ContextMenuItem>
			<ContextMenuItem
				disabled={poison === 0}
				onSelect={() => perform({ que: "veneno", jugador: player, delta: -1 })}
			>
				<Icon icon="game-icons:poison-bottle" />
				{t("One less poison")}
			</ContextMenuItem>
		</>
	);
}
