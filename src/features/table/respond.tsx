import { useMemo } from "react";
import { useShallow } from "zustand/react/shallow";
import type { PlayerId } from "@/bindings/PlayerId";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	DropdownMenu,
	DropdownMenuContent,
	DropdownMenuItem,
	DropdownMenuLabel,
	DropdownMenuSeparator,
	DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { cn } from "@/lib/utils";
import { useNet } from "@/stores/net-store";
import { boardOf, useTable } from "@/stores/table-store";
import { whoResponds } from "./privacy";
import { respondAs, returnToTurn } from "./viewing";

const STYLE = "h-7 gap-1 px-2 text-xs text-white hover:bg-white/10 hover:text-white";

/**
 * **Responder fuera de tu turno** (una partida local de varios, en la barra):
 * con el turno de otro, «Responder» pasa a mirar como el que responde, con
 * su mano tapada hasta que la destape; mientras tanto, «Volver a …» devuelve
 * al jugador del turno. No cambia nada de la partida: es solo qué jugador
 * mira la pantalla (el motor ya deja hacer con lo propio cuando se quiera).
 */
export function RespondButton({
	compacto: compact = false,
	className,
}: {
	compacto?: boolean;
	/** En la barra del móvil, su tamaño (`BOTON_MOVIL`): el mínimo táctil la haría más alta. */
	className?: string;
}) {
	const { t } = useLang();
	// De pie, en el móvil, la frase entera no cabe en la barra: solo el icono, y su nombre al mantenerlo.
	const propsFor = (text: string) => (compact ? { "aria-label": text } : {});
	const text = (phrase: string) => (compact ? null : phrase);
	const online = useNet((s) => s.papel !== null);
	const seats = useTable(useShallow((s) => s.asientos));
	const general = useTable((s) => s.general);
	const players = useTable((s) => s.jugadores);
	const viewing = useTable(boardOf);
	const active = general?.turno.activo;
	const who = useMemo(
		() => whoResponds({ asientos: seats, general, jugadores: players }),
		[seats, general, players],
	);
	if (online || seats.length < 2 || general?.mulligan != null || active === undefined) {
		return null;
	}
	if (viewing !== active) {
		const others = who.filter((j) => j !== viewing);
		if (others.length === 0) {
			return (
				<WithTooltip content={t("Volver al jugador del turno (Mayús+R)")}>
					<Button
						size="sm"
						variant="secondary"
						className={cn("h-7 gap-1 px-2 text-xs", className)}
						onClick={() => void returnToTurn()}
						{...propsFor(t("Volver a {nombre}", { nombre: players[active]?.nombre ?? "" }))}
					>
						<Icon icon="lucide:corner-up-left" className="size-3.5" />
						{text(t("Volver a {nombre}", { nombre: players[active]?.nombre ?? "" }))}
					</Button>
				</WithTooltip>
			);
		}
		// Con más de un jugador que responde: volver al turno o saltar a otro.
		return (
			<DropdownMenu>
				<WithTooltip content={t("Cambiar de jugador que responde (Mayús+R)")}>
					<DropdownMenuTrigger asChild>
						<Button
							size="sm"
							variant="secondary"
							className={cn("h-7 gap-1 px-2 text-xs", className)}
							{...propsFor(
								t("Respondiendo como {nombre}", { nombre: players[viewing]?.nombre ?? "" }),
							)}
						>
							<Icon icon="lucide:reply" className="size-3.5" />
							{text(t("Respondiendo como {nombre}", { nombre: players[viewing]?.nombre ?? "" }))}
						</Button>
					</DropdownMenuTrigger>
				</WithTooltip>
				<DropdownMenuContent align="center" className="z-[9000] w-56">
					<DropdownMenuItem onSelect={() => void returnToTurn()}>
						<Icon icon="lucide:corner-up-left" className="size-3.5" />
						{t("Volver a {nombre}", { nombre: players[active]?.nombre ?? "" })}
					</DropdownMenuItem>
					<DropdownMenuSeparator />
					<DropdownMenuLabel>{t("Responder como…")}</DropdownMenuLabel>
					{others.map((j) => (
						<PlayerItem key={j} id={j} />
					))}
				</DropdownMenuContent>
			</DropdownMenu>
		);
	}
	if (who.length === 0) return null;
	const [first] = who;
	if (who.length === 1 && first !== undefined) {
		return (
			<WithTooltip content={t("Responder desde la mesa de otro jugador (Mayús+R)")}>
				<Button
					size="sm"
					variant="ghost"
					className={cn(STYLE, className)}
					onClick={() => void respondAs(first)}
					{...propsFor(t("Responder como {nombre}", { nombre: players[first]?.nombre ?? "" }))}
				>
					<Icon icon="lucide:reply" className="size-3.5" />
					{text(t("Responder como {nombre}", { nombre: players[first]?.nombre ?? "" }))}
				</Button>
			</WithTooltip>
		);
	}
	return (
		<DropdownMenu>
			<WithTooltip content={t("Responder desde la mesa de otro jugador (Mayús+R)")}>
				<DropdownMenuTrigger asChild>
					<Button
						size="sm"
						variant="ghost"
						className={cn(STYLE, className)}
						{...propsFor(t("Responder"))}
					>
						<Icon icon="lucide:reply" className="size-3.5" />
						{text(t("Responder"))}
					</Button>
				</DropdownMenuTrigger>
			</WithTooltip>
			<DropdownMenuContent align="center" className="z-[9000] w-56">
				<DropdownMenuLabel>{t("Responder como…")}</DropdownMenuLabel>
				{who.map((j) => (
					<PlayerItem key={j} id={j} />
				))}
			</DropdownMenuContent>
		</DropdownMenu>
	);
}

/** Una entrada del menú: responder como este jugador, con el punto de su color. */
function PlayerItem({ id }: { id: PlayerId }) {
	const name = useTable((s) => s.jugadores[id]?.nombre ?? "");
	const color = useTable((s) => s.jugadores[id]?.color);
	return (
		<DropdownMenuItem onSelect={() => void respondAs(id)}>
			<span className="size-2 shrink-0 rounded-full" style={{ background: color }} />
			{name}
		</DropdownMenuItem>
	);
}
