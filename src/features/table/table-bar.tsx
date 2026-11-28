import { useEffect, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { TapHelp } from "@/components/tap-help";
import { Button } from "@/components/ui/button";
import {
	DropdownMenu,
	DropdownMenuContent,
	DropdownMenuItem,
	DropdownMenuSeparator,
	DropdownMenuShortcut,
	DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { toggleFullscreen } from "@/lib/app-window";
import { useFormFactor } from "@/lib/form-factor";
import { useIsMobile } from "@/lib/platform";
import { cn } from "@/lib/utils";
import { useChat } from "@/stores/chat-store";
import { useNet } from "@/stores/net-store";
import { boardOf, useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { perform } from "./actions";
import { BoardLayoutSelector } from "./board-layout-selector";
import * as op from "./operations";
import { RespondButton } from "./respond";
import { useScreen } from "./screen";
import { SparringButton } from "./sparring/button";
import { useMobileTable } from "./table-format";
import { TurnChip } from "./turn";
import { useFollowSetting } from "./viewing";

/** Minutos y segundos desde `desde` (ms). */
export function stopwatch(start: number, now: number): string {
	const s = Math.max(0, Math.floor((now - start) / 1000));
	const m = Math.floor(s / 60);
	return `${m}:${String(s % 60).padStart(2, "0")}`;
}

function ControlButton({
	ayuda: help,
	onClick,
	children,
	activo: active,
	deshabilitado: isDisabled,
	insignia: badge,
	className,
}: {
	ayuda: string;
	onClick: () => void;
	children: React.ReactNode;
	activo?: boolean;
	deshabilitado?: boolean;
	/** Un número en una esquina (los mensajes sin leer). */
	insignia?: number;
	className?: string;
}) {
	return (
		<WithTooltip content={help}>
			<Button
				size="icon-sm"
				variant={active ? "secondary" : "ghost"}
				onClick={onClick}
				aria-label={help}
				disabled={isDisabled}
				// `relative`: la insignia de los no leídos va en su esquina, no en la de la barra.
				className={cn("relative text-white hover:bg-white/10 hover:text-white", className)}
			>
				{children}
				{badge ? (
					<span className="pointer-events-none absolute -top-1 -right-1 min-w-4 rounded-full bg-primary px-1 text-[10px] leading-4 text-primary-foreground tabular-nums">
						{badge}
					</span>
				) : null}
			</Button>
		</WithTooltip>
	);
}

/**
 * **La barra de la mesa** (`capturas/pablo/00.jpg`): turno y ronda con su
 * reloj, pausa, deshacer y rehacer, azar, fichas, registro, tapete, atajos,
 * el sparring (en solitario) y lo de la partida (reiniciar, terminar, editar
 * el deck, salir).
 */
export function TableBar(props: BarProps) {
	const mobile = useMobileTable();
	return mobile ? <MobileBar {...props} /> : <DesktopBar {...props} />;
}

type BarProps = {
	/** Para animar su entrada y salida al esconderla (`mesa-screen.tsx`). */
	className?: string;
	onSalir: () => void;
	onEditarDeck: () => void;
	onReiniciar: () => void;
};

function DesktopBar({
	className,
	onSalir: onLeave,
	onEditarDeck: onEditDeck,
	onReiniciar: onRestart,
}: BarProps) {
	const { t } = useLang();
	const turn = useTable((s) => s.general?.turno ?? null);
	const paused = useTable((s) => s.general?.pausada ?? false);
	const mulligan = useTable((s) => s.general?.mulligan != null);
	const commander = useTable((s) => s.formato === "commander");
	// El turno cuenta desde la hora del anfitrión: aquí se corrige con el
	// desfase que mide Rust (0 en solitario y en el propio anfitrión).
	const offset = useNet((s) => s.desfaseMs);
	const [now, setNow] = useState(Date.now() + offset);
	useEffect(() => {
		setNow(Date.now() + offset);
		if (paused) return;
		const i = window.setInterval(() => setNow(Date.now() + offset), 1000);
		return () => window.clearInterval(i);
	}, [paused, offset]);
	const open = useScreen((s) => s.abrir);
	const viewing = useTable(boardOf);
	const panel = useScreen((s) => s.panel);
	const setPanel = useScreen((s) => s.setPanel);
	const unread = useChat((s) => s.sinLeer);
	const noteCount = useTable((s) => s.general?.notas.length ?? 0);
	const dayNight = useTable((s) => s.general?.designaciones.diaNoche ?? null);
	const several = useTable((s) => s.asientos.length > 1);
	// En red: el sparring no va, reiniciar y terminar son del anfitrión, y
	// quien mira no toca nada de la partida.
	const netRole = useNet((s) => s.papel);
	const online = netRole !== null;
	const canManage = netRole === null || netRole === "anfitrion";
	const plays = netRole !== "espectador";
	const spectators = useNet(
		useShallow((s) => s.sala.filter((x) => x.rol === "espectador").map((x) => x.apodo)),
	);
	// En Android (también en una tableta) la app ya va siempre a pantalla completa.
	const onAndroid = useIsMobile();
	const [follow, setFollow] = useFollowSetting();

	return (
		<div
			className={cn(
				"absolute top-2 left-1/2 z-[7000] flex w-max max-w-[calc(100%-1rem)] -translate-x-1/2 flex-wrap items-center justify-center gap-1 rounded-xl border border-white/10 bg-black/60 px-2 py-1 text-white shadow-lg backdrop-blur-md",
				className,
			)}
			data-tutorial="mesa-barra"
		>
			{!plays && (
				<span className="flex items-center gap-1 rounded-md bg-primary/20 px-1.5 py-0.5 text-[11px] font-medium text-primary">
					<Icon icon="lucide:eye" className="size-3.5" />
					{t("Mirando")}
				</span>
			)}
			<TurnChip />
			<span className="px-1.5 text-xs font-medium whitespace-nowrap tabular-nums">
				{mulligan || !turn || turn.numero === 0
					? t("Mulligan")
					: t("Turno {n} · ronda {r}", { n: turn.numero, r: turn.ronda })}
			</span>
			{turn && turn.numero > 0 && (
				<span className="text-[11px] text-white/60 tabular-nums">
					{stopwatch(Number(turn.desdeMs), now)}
				</span>
			)}
			{dayNight && (
				<WithTooltip content={dayNight === "dia" ? t("Es de día") : t("Es de noche")}>
					<span
						className={cn(
							"flex items-center rounded-md px-1 py-0.5",
							dayNight === "dia" ? "text-amber-300" : "text-indigo-300",
						)}
					>
						<Icon
							icon={dayNight === "dia" ? "game-icons:sun" : "game-icons:moon"}
							className="size-4"
						/>
					</span>
				</WithTooltip>
			)}
			{plays && (
				<>
					<ControlButton
						ayuda={paused ? t("Seguir") : t("Pausar")}
						onClick={() => void perform({ que: "pausar", si: !paused })}
						activo={paused}
					>
						{paused ? (
							<Icon icon="lucide:play" className="size-4" />
						) : (
							<Icon icon="lucide:pause" className="size-4" />
						)}
					</ControlButton>
					<RespondButton />
					<span className="mx-0.5 h-5 w-px bg-white/15" />
					<ControlButton ayuda={t("Deshacer (Ctrl+Z)")} onClick={() => void op.undo()}>
						<Icon icon="lucide:undo-2" className="size-4" />
					</ControlButton>
					<ControlButton ayuda={t("Rehacer (Ctrl+Y)")} onClick={() => void op.redo()}>
						<Icon icon="lucide:redo-2" className="size-4" />
					</ControlButton>
					<span className="mx-0.5 h-5 w-px bg-white/15" />
					<ControlButton ayuda={t("Dados y monedas")} onClick={() => open({ tipo: "azar" })}>
						<Icon icon="game-icons:rolling-dices" className="size-4" />
					</ControlButton>
					{commander && (
						<ControlButton
							ayuda={t("Daño de comandante")}
							onClick={() => open({ tipo: "danoComandante" })}
						>
							<Icon icon="game-icons:crown" className="size-4" />
						</ControlButton>
					)}
					<ControlButton ayuda={t("Crear ficha")} onClick={() => open({ tipo: "fichas" })}>
						<Icon icon="lucide:square-stack" className="size-4" />
					</ControlButton>
				</>
			)}
			{spectators.length > 0 && (
				<TapHelp ayuda={t("Mirando: {nombres}", { nombres: spectators.join(", ") })}>
					<span
						className="flex items-center gap-1 px-1 text-[11px] text-white/70 tabular-nums"
						role="img"
						aria-label={t("Mirando: {nombres}", { nombres: spectators.join(", ") })}
					>
						<Icon icon="lucide:eye" className="size-3.5" />
						{spectators.length}
					</span>
				</TapHelp>
			)}
			<ControlButton
				ayuda={t("Cementerios y exilios")}
				onClick={() => open({ tipo: "zona", jugador: viewing, zona: "cementerio" })}
			>
				<Icon icon="game-icons:tombstone" className="size-4" />
			</ControlButton>
			<ControlButton
				ayuda={t("Registro de la partida")}
				activo={panel === "registro"}
				onClick={() => setPanel(panel === "registro" ? null : "registro")}
			>
				<Icon icon="lucide:history" className="size-4" />
			</ControlButton>
			<ControlButton
				ayuda={t("Notas")}
				activo={panel === "notas"}
				insignia={panel === "notas" ? 0 : noteCount}
				onClick={() => setPanel(panel === "notas" ? null : "notas")}
			>
				<Icon icon="lucide:sticky-note" className="size-4" />
			</ControlButton>
			{(online || several) && (
				<ControlButton
					ayuda={t("Chat")}
					activo={panel === "chat"}
					insignia={panel === "chat" ? 0 : unread}
					onClick={() => setPanel(panel === "chat" ? null : "chat")}
				>
					<Icon icon="lucide:message-square" className="size-4" />
				</ControlButton>
			)}
			{plays && (
				<ControlButton ayuda={t("Tapete")} onClick={() => open({ tipo: "tapete" })}>
					<Icon icon="lucide:image" className="size-4" />
				</ControlButton>
			)}
			<ControlButton ayuda={t("Ajustes de la mesa")} onClick={() => open({ tipo: "ajustes" })}>
				<Icon icon="lucide:settings-2" className="size-4" />
			</ControlButton>
			{/* Con el dedo no hay teclado: el botón de los atajos no se enseña. */}
			<ControlButton
				ayuda={t("Atajos de teclado (?)")}
				onClick={() => open({ tipo: "atajos" })}
				className="[[data-tactil]_&]:hidden"
			>
				<Icon icon="lucide:keyboard" className="size-4" />
			</ControlButton>
			{!onAndroid && (
				<ControlButton ayuda={t("Pantalla completa (F11)")} onClick={() => void toggleFullscreen()}>
					<Icon icon="lucide:expand" className="size-4" />
				</ControlButton>
			)}
			<BoardLayoutSelector className="text-white hover:bg-white/10 hover:text-white" />
			{several && (
				<ControlButton
					ayuda={t("Seguir al jugador del turno")}
					activo={follow}
					onClick={() => setFollow(!follow)}
				>
					<Icon icon="lucide:crosshair" className="size-4" />
				</ControlButton>
			)}
			{!online && <SparringButton />}
			<span className="mx-0.5 h-5 w-px bg-white/15" />
			{canManage && (
				<>
					<ControlButton ayuda={t("Reiniciar (misma lista, nueva partida)")} onClick={onRestart}>
						<Icon icon="lucide:rotate-ccw" className="size-4" />
					</ControlButton>
					<ControlButton
						ayuda={t("Terminar la partida")}
						onClick={() => open({ tipo: "terminar" })}
					>
						<Icon icon="game-icons:checkered-flag" className="size-4" />
					</ControlButton>
				</>
			)}
			{!online && (
				<ControlButton ayuda={t("Editar este deck")} onClick={onEditDeck}>
					<Icon icon="lucide:pencil" className="size-4" />
				</ControlButton>
			)}
			<ControlButton ayuda={t("Salir de la mesa")} onClick={onLeave}>
				<Icon icon="lucide:log-out" className="size-4" />
			</ControlButton>
			<ControlButton ayuda={t("Ocultar la barra")} onClick={() => hideBar(true)}>
				<Icon icon="lucide:chevron-up" className="size-4" />
			</ControlButton>
		</div>
	);
}

function hideBar(on: boolean) {
	useUi.getState().setMesa({ barraOculta: on });
}

/**
 * Con la barra escondida, una pestaña pequeña arriba en el centro la vuelve a
 * sacar (en el móvil, pegada a la izquierda como la barra de pie).
 */
export function BarTab({ className }: { className?: string }) {
	const { t } = useLang();
	const mobile = useMobileTable();
	const { horizontal } = useFormFactor();
	return (
		<WithTooltip content={t("Mostrar la barra")}>
			<button
				type="button"
				aria-label={t("Mostrar la barra")}
				onClick={() => hideBar(false)}
				data-tutorial="mesa-barra"
				className={cn(
					"absolute top-0 z-[7000] flex items-center justify-center rounded-b-lg border border-t-0 border-white/10 bg-black/60 text-white shadow-lg backdrop-blur-md hover:bg-black/80",
					mobile && !horizontal ? "left-1" : "left-1/2 -translate-x-1/2",
					mobile ? "h-6 w-11 !min-h-6 !min-w-11" : "h-4 w-10",
					className,
				)}
			>
				<Icon icon="lucide:chevron-down" className={mobile ? "size-4" : "size-3.5"} />
			</button>
		</WithTooltip>
	);
}

/**
 * Los botones de la barra del móvil: algo más pequeños que el mínimo táctil general
 * (2,5 rem, `index.css`), que con la barra de un teléfono de lado se comía el tablero.
 * Con `!` porque la regla de `index.css` pesa más que una clase.
 */
const MOBILE_BUTTON = "size-9 !min-h-9 !min-w-9";

/** Lo que enseña la barra del móvil: el turno y los botones de lo que más se usa; el resto, en «⋯». */
function MobileBar({
	className,
	onSalir: onLeave,
	onEditarDeck: onEditDeck,
	onReiniciar: onRestart,
}: BarProps) {
	const { t } = useLang();
	const turn = useTable((s) => s.general?.turno ?? null);
	const paused = useTable((s) => s.general?.pausada ?? false);
	const mulligan = useTable((s) => s.general?.mulligan != null);
	const commander = useTable((s) => s.formato === "commander");
	const offset = useNet((s) => s.desfaseMs);
	const [now, setNow] = useState(Date.now() + offset);
	useEffect(() => {
		setNow(Date.now() + offset);
		if (paused) return;
		const i = window.setInterval(() => setNow(Date.now() + offset), 1000);
		return () => window.clearInterval(i);
	}, [paused, offset]);
	const open = useScreen((s) => s.abrir);
	const viewing = useTable(boardOf);
	const panel = useScreen((s) => s.panel);
	const setPanel = useScreen((s) => s.setPanel);
	const unread = useChat((s) => s.sinLeer);
	const noteCount = useTable((s) => s.general?.notas.length ?? 0);
	const several = useTable((s) => s.asientos.length > 1);
	const dayNight = useTable((s) => s.general?.designaciones.diaNoche ?? null);
	const netRole = useNet((s) => s.papel);
	const online = netRole !== null;
	const canManage = netRole === null || netRole === "anfitrion";
	const plays = netRole !== "espectador";
	const spectators = useNet(
		useShallow((s) => s.sala.filter((x) => x.rol === "espectador").map((x) => x.apodo)),
	);
	const onAndroid = useIsMobile();
	// De pie (~390 dp de ancho) la barra va en una sola fila pegada a la izquierda, hasta
	// «Pasar turno»: la mano, la vida, el registro y el chat pasan al menú «⋯».
	const { horizontal } = useFormFactor();
	return (
		<div
			// Compacta: en un teléfono de lado (~390 dp de alto) lo importante es el tablero. Los
			// botones bajan a ~37 px (`BOTON_MOVIL`) y deja sitio a los lados para la barra de
			// jugadores y «Pasar turno».
			className={cn(
				"absolute top-1 z-[7000] flex items-center gap-0 rounded-xl border border-white/10 bg-black/60 px-0.5 text-white shadow-lg backdrop-blur-md",
				horizontal
					? "left-1/2 w-max max-w-[calc(100%-7rem)] -translate-x-1/2 flex-wrap justify-center"
					: "left-1 max-w-[calc(100%-3.5rem)] flex-nowrap",
				className,
			)}
			data-tutorial="mesa-barra"
		>
			<ControlButton className={MOBILE_BUTTON} ayuda={t("Salir de la mesa")} onClick={onLeave}>
				<Icon icon="lucide:log-out" className="size-[1.125rem]" />
			</ControlButton>
			{/* En dos líneas: de quién es el turno no cabe al lado del número sin quitarle sitio a los botones. */}
			<span className="flex min-w-16 flex-col justify-center gap-px px-1.5 leading-tight">
				<TurnChip compacto />
				<span
					className={cn(
						"min-w-0 truncate whitespace-nowrap tabular-nums",
						several ? "text-[10px] text-white/70" : "text-xs font-medium",
					)}
				>
					{mulligan || !turn || turn.numero === 0
						? t("Mulligan")
						: t("Turno {n} · ronda {r}", { n: turn.numero, r: turn.ronda })}
					{turn && turn.numero > 0 && (
						<span className={cn("ml-1.5", several ? "text-[10px]" : "text-[11px] text-white/60")}>
							{stopwatch(Number(turn.desdeMs), now)}
						</span>
					)}
				</span>
			</span>
			{dayNight && (
				<span
					className={cn("px-1", dayNight === "dia" ? "text-amber-300" : "text-indigo-300")}
					role="img"
					aria-label={dayNight === "dia" ? t("Es de día") : t("Es de noche")}
				>
					<Icon
						icon={dayNight === "dia" ? "game-icons:sun" : "game-icons:moon"}
						className="size-4"
					/>
				</span>
			)}
			{spectators.length > 0 && (
				<TapHelp ayuda={t("Mirando: {nombres}", { nombres: spectators.join(", ") })}>
					<span
						className="flex items-center gap-1 px-1 text-[11px] text-white/70 tabular-nums"
						role="img"
						aria-label={t("Mirando: {nombres}", { nombres: spectators.join(", ") })}
					>
						<Icon icon="lucide:eye" className="size-3.5" />
						{spectators.length}
					</span>
				</TapHelp>
			)}
			{plays && (
				<>
					<ControlButton
						className={MOBILE_BUTTON}
						ayuda={t("Deshacer")}
						onClick={() => void op.undo()}
					>
						<Icon icon="lucide:undo-2" className="size-[1.125rem]" />
					</ControlButton>
					<ControlButton
						className={MOBILE_BUTTON}
						ayuda={t("Rehacer")}
						onClick={() => void op.redo()}
					>
						<Icon icon="lucide:redo-2" className="size-[1.125rem]" />
					</ControlButton>
					<RespondButton compacto={!horizontal} className="!min-h-9 !min-w-9" />
					{horizontal && (
						<ControlButton
							className={MOBILE_BUTTON}
							ayuda={t("Mano")}
							onClick={() => useScreen.getState().setCapa("mano")}
						>
							<Icon icon="lucide:hand" className="size-[1.125rem]" />
						</ControlButton>
					)}
				</>
			)}
			{horizontal && (
				<>
					<ControlButton
						className={MOBILE_BUTTON}
						ayuda={t("Vida")}
						onClick={() => useScreen.getState().setCapa("vida")}
					>
						<Icon icon="game-icons:hearts" className="size-[1.125rem]" />
					</ControlButton>
					<ControlButton
						className={MOBILE_BUTTON}
						ayuda={t("Registro de la partida")}
						onClick={() => setPanel(panel === "registro" ? null : "registro")}
					>
						<Icon icon="lucide:history" className="size-[1.125rem]" />
					</ControlButton>
				</>
			)}
			{horizontal && (online || several) && (
				<ControlButton
					className={MOBILE_BUTTON}
					ayuda={t("Chat")}
					insignia={panel === "chat" ? 0 : unread}
					onClick={() => setPanel(panel === "chat" ? null : "chat")}
				>
					<Icon icon="lucide:message-square" className="size-[1.125rem]" />
				</ControlButton>
			)}
			{!online && <SparringButton compacto />}
			<DropdownMenu>
				<DropdownMenuTrigger asChild>
					<Button
						size="icon-sm"
						variant="ghost"
						aria-label={t("Más")}
						className={cn("text-white hover:bg-white/10 hover:text-white", MOBILE_BUTTON)}
					>
						<Icon icon="lucide:ellipsis" className="size-[1.125rem]" />
					</Button>
				</DropdownMenuTrigger>
				<DropdownMenuContent align="end" className="z-[9000] w-64 text-xs">
					{/* De pie no caben en la barra: van aquí. */}
					{!horizontal && (
						<>
							{plays && (
								<DropdownMenuItem onSelect={() => useScreen.getState().setCapa("mano")}>
									<Icon icon="lucide:hand" />
									{t("Mano")}
								</DropdownMenuItem>
							)}
							<DropdownMenuItem onSelect={() => useScreen.getState().setCapa("vida")}>
								<Icon icon="game-icons:hearts" />
								{t("Vida")}
							</DropdownMenuItem>
							<DropdownMenuItem onSelect={() => setPanel("registro")}>
								<Icon icon="lucide:history" />
								{t("Registro de la partida")}
							</DropdownMenuItem>
							{(online || several) && (
								<DropdownMenuItem onSelect={() => setPanel("chat")}>
									<Icon icon="lucide:message-square" />
									{t("Chat")}
									{unread > 0 && <span className="ml-auto tabular-nums">{unread}</span>}
								</DropdownMenuItem>
							)}
							<DropdownMenuSeparator />
						</>
					)}
					{plays && (
						<>
							<DropdownMenuItem onSelect={() => void perform({ que: "pausar", si: !paused })}>
								<Icon icon={paused ? "lucide:play" : "lucide:pause"} />
								{paused ? t("Seguir") : t("Pausar")}
							</DropdownMenuItem>
							<DropdownMenuItem onSelect={() => open({ tipo: "azar" })}>
								<Icon icon="game-icons:rolling-dices" />
								{t("Dados y monedas")}
							</DropdownMenuItem>
							{commander && (
								<DropdownMenuItem onSelect={() => open({ tipo: "danoComandante" })}>
									<Icon icon="game-icons:crown" />
									{t("Daño de comandante")}
								</DropdownMenuItem>
							)}
							<DropdownMenuItem onSelect={() => open({ tipo: "fichas" })}>
								<Icon icon="lucide:square-stack" />
								{t("Crear ficha")}
							</DropdownMenuItem>
						</>
					)}
					<DropdownMenuItem
						onSelect={() => open({ tipo: "zona", jugador: viewing, zona: "cementerio" })}
					>
						<Icon icon="game-icons:tombstone" />
						{t("Cementerios y exilios")}
					</DropdownMenuItem>
					<DropdownMenuItem onSelect={() => setPanel("notas")}>
						<Icon icon="lucide:sticky-note" />
						{t("Notas")}
						{noteCount > 0 && <span className="ml-auto tabular-nums">{noteCount}</span>}
					</DropdownMenuItem>
					{plays && (
						<DropdownMenuItem onSelect={() => open({ tipo: "tapete" })}>
							<Icon icon="lucide:image" />
							{t("Tapete")}
						</DropdownMenuItem>
					)}
					<DropdownMenuItem onSelect={() => open({ tipo: "ajustes" })}>
						<Icon icon="lucide:settings-2" />
						{t("Ajustes de la mesa")}
					</DropdownMenuItem>
					{!onAndroid && (
						<DropdownMenuItem onSelect={() => void toggleFullscreen()}>
							<Icon icon="lucide:expand" />
							{t("Pantalla completa")}
							<DropdownMenuShortcut>F11</DropdownMenuShortcut>
						</DropdownMenuItem>
					)}
					<DropdownMenuItem onSelect={() => hideBar(true)}>
						<Icon icon="lucide:chevron-up" />
						{t("Ocultar la barra")}
					</DropdownMenuItem>
					<DropdownMenuSeparator />
					{canManage && (
						<>
							<DropdownMenuItem onSelect={onRestart}>
								<Icon icon="lucide:rotate-ccw" />
								{t("Reiniciar (misma lista, nueva partida)")}
							</DropdownMenuItem>
							<DropdownMenuItem onSelect={() => open({ tipo: "terminar" })}>
								<Icon icon="game-icons:checkered-flag" />
								{t("Terminar la partida")}
							</DropdownMenuItem>
						</>
					)}
					{!online && (
						<DropdownMenuItem onSelect={onEditDeck}>
							<Icon icon="lucide:pencil" />
							{t("Editar este deck")}
						</DropdownMenuItem>
					)}
				</DropdownMenuContent>
			</DropdownMenu>
		</div>
	);
}
