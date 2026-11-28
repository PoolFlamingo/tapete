import { useDraggable, useDroppable } from "@dnd-kit/core";
import type { Format } from "@/bindings/Format";
import { Row, SelectField, SwitchRow } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import { TEAM_COLORS } from "./colors";
import {
	archenemySeat,
	type BestOf,
	hasSideboard,
	type LocalSettings,
	type LocalTeamMode,
	MAX_TEAMS,
	teamsProblem,
} from "./local-config";

/**
 * **Los ajustes de una partida con varios jugadores** que comparten la
 * partida local y la sala de espera en red: cuántas partidas, cómo se juega
 * por equipos y quién empieza. Los asientos (con su nombre y su deck) los
 * pone cada diálogo, que no tienen lo mismo.
 */

/** Cómo se llama un asiento en las listas de elegir (nombre, o «Jugador n»). */
export type SeatNamer = (i: number) => string;

export function GameSettings({
	ajustes: settings,
	onChange,
	formato: format,
	asientos: seats,
	nombreDeAsiento: seatName,
}: {
	ajustes: LocalSettings;
	onChange: (c: Partial<LocalSettings>) => void;
	formato: Format;
	/** Cuántos asientos hay. */
	asientos: number;
	nombreDeAsiento: SeatNamer;
}) {
	const { t } = useLang();
	const byTeams = settings.modo === "equipos";
	return (
		<>
			{hasSideboard(format) && (
				<Row etiqueta={t("Games")}>
					<SelectField<string>
						valor={String(settings.alMejorDe)}
						onChange={(v) => onChange({ alMejorDe: Number(v) as BestOf })}
						opciones={[
							{ valor: "1", etiqueta: t("Single game") },
							{ valor: "3", etiqueta: t("Best of 3") },
							{ valor: "5", etiqueta: t("Best of 5") },
						]}
					/>
				</Row>
			)}
			<Row etiqueta={t("Teams")}>
				<SelectField<LocalTeamMode>
					ancho="w-56"
					valor={settings.modo}
					onChange={(mode) => onChange({ modo: mode })}
					opciones={[
						{ valor: "ninguno", etiqueta: t("No teams") },
						{ valor: "equipos", etiqueta: t("By teams") },
						{ valor: "dosCabezas", etiqueta: t("Two-Headed Giant") },
						{ valor: "archienemigo", etiqueta: t("An archenemy against everyone") },
					]}
				/>
			</Row>
			{settings.modo === "archienemigo" && (
				<Row etiqueta={t("Archenemy")}>
					<SelectField<string>
						valor={String(archenemySeat(settings, seats))}
						onChange={(v) => onChange({ archienemigo: Number(v) })}
						opciones={Array.from({ length: seats }, (_, i) => ({
							valor: String(i),
							etiqueta: seatName(i),
						}))}
					/>
				</Row>
			)}
			{byTeams && (
				<>
					<SwitchRow
						etiqueta={t("Friendly fire")}
						ayuda={t("“Each opponent” effects also hit your teammates.")}
						valor={settings.fuegoAmigo}
						onChange={(friendlyFire) => onChange({ fuegoAmigo: friendlyFire })}
					/>
					<SwitchRow
						etiqueta={t("Shared life")}
						ayuda={t("Each team has a single life total, shared by all its players.")}
						valor={settings.vidaCompartida}
						onChange={(sharedLife) => onChange({ vidaCompartida: sharedLife })}
					/>
				</>
			)}
			{settings.modo !== "ninguno" && (
				<SwitchRow
					etiqueta={t("Teammates see each other's hand")}
					ayuda={t(
						"Players on the same team see each other's hand without asking. Everyone else only sees the card backs.",
					)}
					valor={settings.manoDelCompanero}
					onChange={(teammateHand) => onChange({ manoDelCompanero: teammateHand })}
				/>
			)}
			<SwitchRow
				etiqueta={t("Planechase")}
				ayuda={t(
					"A shared deck with the planes of the decks, the active plane on the table and the planar die.",
				)}
				valor={settings.planechase}
				onChange={(planechase) => onChange({ planechase })}
			/>
			{settings.modo === "archienemigo" && (
				<p className="text-xs text-muted-foreground">
					{t(
						"The archenemy starts with 40 life and sets the schemes of their deck in motion; everyone else plays together against them.",
					)}
				</p>
			)}
			{settings.modo === "dosCabezas" && (
				<p className="text-xs text-muted-foreground">
					{t("Teams are the pairs in order: 1 and 2, 3 and 4…")}
				</p>
			)}
		</>
	);
}

/** «Empieza»: al azar o un asiento. */
export function StartingPlayerRow({
	ajustes: settings,
	onChange,
	asientos: seats,
	nombreDeAsiento: seatName,
}: {
	ajustes: LocalSettings;
	onChange: (c: Partial<LocalSettings>) => void;
	asientos: number;
	nombreDeAsiento: SeatNamer;
}) {
	const { t } = useLang();
	return (
		<Row etiqueta={t("Goes first")}>
			<SelectField<string>
				valor={settings.primero === null ? "azar" : String(settings.primero)}
				onChange={(v) => onChange({ primero: v === "azar" ? null : Number(v) })}
				opciones={[
					{ valor: "azar", etiqueta: t("At random") },
					...Array.from({ length: seats }, (_, i) => ({
						valor: String(i),
						etiqueta: seatName(i),
					})),
				]}
			/>
		</Row>
	);
}

/** Lo que impide empezar con estos equipos, dicho en una frase (o nada). */
export function TeamsWarning({
	asientos: seats,
	modo: mode,
}: {
	asientos: { equipo: number | null }[];
	modo: LocalTeamMode;
}) {
	const { t } = useLang();
	const problem = teamsProblem(seats, mode);
	if (!problem) return null;
	return (
		<p className="text-xs text-amber-500">
			{problem === "dosCabezasPares"
				? t("Two-Headed Giant needs 4 or more players, in an even number.")
				: t("At least one team needs two or more players.")}
		</p>
	);
}

/** El equipo de un asiento, con su color. */
export function TeamSelector({
	equipo: team,
	onChange,
}: {
	equipo: number | null;
	onChange: (e: number | null) => void;
}) {
	const { t } = useLang();
	return (
		<>
			<SelectField<string>
				valor={team === null ? "-" : String(team)}
				onChange={(v) => onChange(v === "-" ? null : Number(v))}
				ancho="w-32"
				ariaLabel={t("Team")}
				opciones={[
					{ valor: "-", etiqueta: t("No team") },
					...TEAM_COLORS.slice(0, MAX_TEAMS).map((_, e) => ({
						valor: String(e),
						etiqueta: t("Team {n}", { n: e + 1 }),
					})),
				]}
			/>
			{team !== null && (
				<span className="size-3 shrink-0 rounded-full" style={{ background: TEAM_COLORS[team] }} />
			)}
		</>
	);
}

/**
 * Una fila de asiento que se arrastra por su asa y acepta que otra caiga
 * encima: la que se suelta ocupa su sitio y las demás se corren. Con el dedo
 * lleva además los botones de subir y bajar (`alMover` dice si se puede; los
 * da `ordenTrasPasar`).
 */
export function SortableRow({
	i,
	etiqueta: label,
	children,
	alMover: onMove,
}: {
	i: number;
	etiqueta: string;
	children: React.ReactNode;
	alMover?: { subir: (() => void) | null; bajar: (() => void) | null };
}) {
	const { t } = useLang();
	const origin = useDraggable({ id: i });
	const destination = useDroppable({ id: i });
	const m = origin.transform;
	return (
		<div
			ref={destination.setNodeRef}
			className={cn(
				"flex items-center gap-1.5 rounded-lg",
				destination.isOver && "bg-primary/10",
				origin.isDragging && "relative z-10 bg-card shadow-lg",
			)}
			style={m ? { transform: `translate3d(${m.x}px, ${m.y}px, 0)` } : undefined}
		>
			<button
				type="button"
				ref={origin.setNodeRef}
				{...origin.listeners}
				{...origin.attributes}
				aria-label={label}
				className="flex size-6 shrink-0 cursor-grab touch-none items-center justify-center rounded text-muted-foreground hover:bg-accent active:cursor-grabbing [[data-tactil]_&]:size-11"
			>
				<Icon icon="lucide:grip-vertical" className="size-3.5" />
			</button>
			{/* Con muchas cosas en la fila (en un móvil), lo que no cabe pasa a la línea de abajo. */}
			<div className="flex min-w-0 flex-1 flex-wrap items-center gap-1.5">{children}</div>
			{onMove && (
				<span className="hidden shrink-0 [[data-tactil]_&]:flex">
					<Button
						size="icon-sm"
						variant="ghost"
						aria-label={t("Move up")}
						disabled={!onMove.subir}
						onClick={() => onMove.subir?.()}
					>
						<Icon icon="lucide:chevron-up" className="size-4" />
					</Button>
					<Button
						size="icon-sm"
						variant="ghost"
						aria-label={t("Move down")}
						disabled={!onMove.bajar}
						onClick={() => onMove.bajar?.()}
					>
						<Icon icon="lucide:chevron-down" className="size-4" />
					</Button>
				</span>
			)}
		</div>
	);
}
