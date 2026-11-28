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
				<Row etiqueta={t("Partidas")}>
					<SelectField<string>
						valor={String(settings.alMejorDe)}
						onChange={(v) => onChange({ alMejorDe: Number(v) as BestOf })}
						opciones={[
							{ valor: "1", etiqueta: t("Una sola") },
							{ valor: "3", etiqueta: t("Al mejor de 3") },
							{ valor: "5", etiqueta: t("Al mejor de 5") },
						]}
					/>
				</Row>
			)}
			<Row etiqueta={t("Equipos")}>
				<SelectField<LocalTeamMode>
					ancho="w-56"
					valor={settings.modo}
					onChange={(mode) => onChange({ modo: mode })}
					opciones={[
						{ valor: "ninguno", etiqueta: t("Sin equipos") },
						{ valor: "equipos", etiqueta: t("Por equipos") },
						{ valor: "dosCabezas", etiqueta: t("Dos Cabezas") },
						{ valor: "archienemigo", etiqueta: t("Un archienemigo contra todos") },
					]}
				/>
			</Row>
			{settings.modo === "archienemigo" && (
				<Row etiqueta={t("Archienemigo")}>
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
						etiqueta={t("Fuego amigo")}
						ayuda={t("Los efectos «a todos los oponentes» también alcanzan a tus compañeros.")}
						valor={settings.fuegoAmigo}
						onChange={(friendlyFire) => onChange({ fuegoAmigo: friendlyFire })}
					/>
					<SwitchRow
						etiqueta={t("Vida compartida")}
						ayuda={t("Cada equipo tiene una sola vida, la de todos sus jugadores.")}
						valor={settings.vidaCompartida}
						onChange={(sharedLife) => onChange({ vidaCompartida: sharedLife })}
					/>
				</>
			)}
			{settings.modo !== "ninguno" && (
				<SwitchRow
					etiqueta={t("Los compañeros ven su mano")}
					ayuda={t(
						"Quienes van en un mismo equipo ven la mano del otro sin pedirla. Los demás solo ven sus reversos.",
					)}
					valor={settings.manoDelCompanero}
					onChange={(teammateHand) => onChange({ manoDelCompanero: teammateHand })}
				/>
			)}
			<SwitchRow
				etiqueta={t("Planechase")}
				ayuda={t(
					"Un mazo común con los planos de los decks, el plano activo en la mesa y el dado planar.",
				)}
				valor={settings.planechase}
				onChange={(planechase) => onChange({ planechase })}
			/>
			{settings.modo === "archienemigo" && (
				<p className="text-xs text-muted-foreground">
					{t(
						"El archienemigo empieza con 40 vidas y pone en marcha los planes de su deck; los demás van juntos contra él.",
					)}
				</p>
			)}
			{settings.modo === "dosCabezas" && (
				<p className="text-xs text-muted-foreground">
					{t("Los equipos son las parejas por orden: 1 y 2, 3 y 4…")}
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
		<Row etiqueta={t("Empieza")}>
			<SelectField<string>
				valor={settings.primero === null ? "azar" : String(settings.primero)}
				onChange={(v) => onChange({ primero: v === "azar" ? null : Number(v) })}
				opciones={[
					{ valor: "azar", etiqueta: t("Al azar") },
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
				? t("Dos Cabezas necesita 4 jugadores o más, en número par.")
				: t("Hace falta un equipo con al menos dos jugadores.")}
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
				ariaLabel={t("Equipo")}
				opciones={[
					{ valor: "-", etiqueta: t("Sin equipo") },
					...TEAM_COLORS.slice(0, MAX_TEAMS).map((_, e) => ({
						valor: String(e),
						etiqueta: t("Equipo {n}", { n: e + 1 }),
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
						aria-label={t("Subir")}
						disabled={!onMove.subir}
						onClick={() => onMove.subir?.()}
					>
						<Icon icon="lucide:chevron-up" className="size-4" />
					</Button>
					<Button
						size="icon-sm"
						variant="ghost"
						aria-label={t("Bajar")}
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
