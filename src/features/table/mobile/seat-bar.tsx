import { useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { ScrollArea } from "@/components/ui/scroll-area";
import { cn } from "@/lib/utils";
import { useNet } from "@/stores/net-store";
import { boardOf, NONE, useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { attackersOf } from "../arrow-logic";
import { useExitTransition } from "../exit-transition";
import { useScreen } from "../screen";
import { chooseGhost, choosePlayer } from "../targeting";
import { useFollowSetting, viewPlayer } from "../viewing";
import { ghostName, lifeOf } from "./life-logic";

/** La barra la recuerda plegada o abierta mientras dure la app (no el reinicio). */
let savedCollapsed = false;

/**
 * **La barra de asientos del móvil** (plan de la mesa, B5.10 e inventario §22):
 * el color y la vida de cada jugador (y del fantasma, en solitario); tocar uno
 * enseña su tablero. Se pliega a un solo botón. Con «Enfocar al jugador
 * activo», la mesa pasa sola a mirar al del turno en cada turno. Es solo de
 * pantalla: qué tablero se mira no cambia la partida.
 *
 * El móvil no tiene miniaturas: con una flecha en marcha, esta barra es donde se
 * elige al jugador objetivo. Tocar a uno lo marca y el ojo de al lado enseña su
 * tablero, para apuntar a una de sus cartas. Por eso se abre sola aunque esté
 * plegada. Adjuntar y atar una nota solo admiten cartas: tocar sigue cambiando
 * de tablero.
 */
export function SeatBar() {
	const { t } = useLang();
	const seats = useTable(useShallow((s) => s.asientos));
	const players = useTable((s) => s.jugadores);
	const viewing = useTable(boardOf);
	const me = useTable((s) => s.yo);
	const active = useTable((s) => s.general?.turno.activo ?? null);
	const first = useTable((s) => s.general?.turno.primero ?? null);
	const ghost = useTable((s) => s.general?.fantasma ?? null);
	const others = useTable((s) => s.general?.fantasmasExtra ?? NONE);
	const showGhost = useUi((s) => s.mesa.fantasma);
	const [follow, setFollow] = useFollowSetting();
	const teams = useTable((s) => s.general?.equipos);
	const online = useNet((s) => s.papel !== null);
	const arrows = useTable((s) => s.general?.flechas ?? NONE);
	const cards = useTable((s) => s.cartas);
	const isTargeting = useScreen((s) => s.modo?.tipo === "flecha");
	const [collapsed, setCollapsed] = useState(savedCollapsed);
	const isOpen = !collapsed || isTargeting;
	// Al plegarse, la barra encoge hacia su esquina y sale por la izquierda mientras
	// el botón crece en ese mismo sitio; al abrirse, al revés.
	const panel = useExitTransition(isOpen);
	const button = useExitTransition(!isOpen);
	const hasGhost = ghost?.visible === true && showGhost;
	if (seats.length < 2 && !hasGhost) return null;

	const collapse = (on: boolean) => {
		savedCollapsed = on;
		setCollapsed(on);
	};
	const colorOf = (id: number) => {
		const j = players[id];
		const e = j?.equipo != null ? teams?.find((x) => x.id === j.equipo) : undefined;
		return e?.color || j?.color || "transparent";
	};

	const activeColor = active === null ? "transparent" : colorOf(active);
	const collapsedButton = button.montado && (
		<button
			type="button"
			aria-label={t("Enseñar los jugadores")}
			onClick={() => collapse(false)}
			className={cn(
				"absolute top-12 left-1 z-[7000] flex size-10 origin-top-left items-center justify-center rounded-xl border border-white/10 bg-black/60 text-white shadow-lg backdrop-blur-md duration-200",
				button.animar && !button.saliendo && "animate-in fade-in zoom-in-50",
				button.saliendo &&
					"pointer-events-none animate-out fade-out zoom-out-50 fill-mode-forwards",
			)}
			data-tutorial={isOpen ? undefined : "mesa-asientos"}
		>
			<Icon icon="lucide:users" className="size-5" />
			<span
				className="absolute -top-1 -right-1 size-3 rounded-full ring-2 ring-black/60"
				style={{ background: activeColor }}
			/>
		</button>
	);
	if (!panel.montado) return collapsedButton;

	return (
		<>
			{collapsedButton}
			<div
				// Hasta la franja de la mano (la misma cuenta que `disponer`): no la tapa.
				style={{ bottom: "calc(min(220px, max(90px, 22%)) + 4px)" }}
				className={cn(
					"absolute top-12 left-1 z-[7000] flex origin-top-left flex-col gap-1 rounded-xl border border-white/10 bg-black/60 p-1 text-white shadow-lg backdrop-blur-md duration-200",
					isTargeting ? "w-[9.5rem]" : "w-[6.5rem]",
					panel.animar && !panel.saliendo && "animate-in fade-in zoom-in-50 slide-in-from-left-8",
					panel.saliendo &&
						"pointer-events-none animate-out fade-out zoom-out-50 slide-out-to-left-8 fill-mode-forwards",
				)}
				data-tutorial={isOpen ? "mesa-asientos" : undefined}
			>
				<ScrollArea className="min-h-0 flex-1" viewportClassName="h-full">
					<div className="flex flex-col gap-1 p-0.5">
						{seats.map((id) => {
							const j = players[id];
							if (!j) return null;
							const attackers = attackersOf(arrows, cards, id);
							return (
								<div key={id} className="flex items-stretch gap-1">
									<button
										type="button"
										onClick={() => {
											if (!choosePlayer(id, t)) void viewPlayer(id);
										}}
										aria-pressed={viewing === id}
										className={cn(
											"flex min-h-11 min-w-0 flex-1 items-center gap-1.5 rounded-lg px-1.5 py-1 text-left text-xs",
											viewing === id && "bg-white/20",
											j.eliminado && "opacity-50",
											active === id && "ring-2 ring-primary",
											isTargeting && "bg-primary/30",
										)}
									>
										<span
											className="size-3 shrink-0 rounded-full"
											style={{ background: j.color, boxShadow: `0 0 0 2px ${colorOf(id)}` }}
										/>
										<span className="flex min-w-0 flex-1 flex-col leading-tight">
											<span className="truncate font-medium">
												{id === me && online ? t("{nombre} (tú)", { nombre: j.nombre }) : j.nombre}
											</span>
											{/* Debajo del nombre, para no comerle sitio en esta barra tan estrecha. */}
											<span className="flex items-center gap-0.5 text-white/70 tabular-nums">
												{active === id && (
													<Icon
														icon="lucide:play"
														role="img"
														aria-label={t("Tiene el turno")}
														className="size-3 shrink-0 text-primary"
													/>
												)}
												{seats.length > 1 && first === id && (
													<Icon
														icon="lucide:flag"
														role="img"
														aria-label={t("Primer jugador")}
														className="mr-0.5 size-3 shrink-0"
													/>
												)}
												<Icon icon="game-icons:hearts" className="size-3" />
												{lifeOf(j, teams)}
												{attackers > 0 && (
													<span
														role="img"
														className="ml-auto flex items-center gap-0.5 rounded-sm bg-rose-600 px-1 font-semibold text-white"
														aria-label={t("Ataques contra {nombre}: {cuantos}", {
															nombre: j.nombre,
															cuantos: attackers,
														})}
													>
														<Icon icon="game-icons:crossed-swords" className="size-3" />
														{attackers}
													</span>
												)}
											</span>
										</span>
									</button>
									{isTargeting && viewing !== id && (
										<button
											type="button"
											aria-label={t("Ver el tablero de {nombre}", { nombre: j.nombre })}
											onClick={() => void viewPlayer(id)}
											className="flex w-9 shrink-0 items-center justify-center rounded-lg bg-white/10"
										>
											<Icon icon="lucide:eye" className="size-4" />
										</button>
									)}
								</div>
							);
						})}
						{hasGhost &&
							ghost &&
							[ghost, ...others].map((f, i) => {
								const other = i === 0 ? null : i - 1;
								return (
									<button
										key={other ?? "primero"}
										type="button"
										aria-label={ghostName(t, other, others.length)}
										onClick={() => {
											if (!chooseGhost(t, other)) useScreen.getState().setCapa("vida");
										}}
										className="flex min-h-11 items-center gap-1.5 rounded-lg px-1.5 py-1 text-left text-xs"
									>
										<Icon icon="game-icons:ghost" className="size-3.5 shrink-0 opacity-80" />
										<span className="flex min-w-0 flex-1 flex-col leading-tight">
											{/* Con varios, el número: «Fantasma 2» no cabe en esta barra y se cortaría. */}
											<span className="truncate font-medium">
												{others.length > 0 ? i + 1 : t("Fantasma")}
											</span>
											<span className="flex items-center gap-0.5 text-white/70 tabular-nums">
												<Icon icon="game-icons:hearts" className="size-3" />
												{f.vida}
											</span>
										</span>
									</button>
								);
							})}
					</div>
				</ScrollArea>
				<div className="flex shrink-0 items-center justify-between gap-1">
					{seats.length > 1 && (
						<button
							type="button"
							aria-label={t("Enfocar al jugador activo")}
							aria-pressed={follow}
							onClick={() => setFollow(!follow)}
							className={cn(
								"flex size-11 items-center justify-center rounded-lg",
								follow ? "bg-primary text-primary-foreground" : "bg-white/10",
							)}
						>
							<Icon icon="lucide:crosshair" className="size-5" />
						</button>
					)}
					<button
						type="button"
						aria-label={t("Plegar la barra de jugadores")}
						onClick={() => collapse(true)}
						className="flex size-11 items-center justify-center rounded-lg bg-white/10"
					>
						<Icon icon="lucide:chevron-left" className="size-5" />
					</button>
				</div>
			</div>
		</>
	);
}
