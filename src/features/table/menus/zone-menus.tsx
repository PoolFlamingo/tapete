import type { ReactNode } from "react";
import type { PlayerId } from "@/bindings/PlayerId";
import type { Zone } from "@/bindings/Zone";
import { ContextualContent } from "@/components/contextual-content";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import {
	ContextMenu,
	ContextMenuItem,
	ContextMenuLabel,
	ContextMenuSeparator,
	ContextMenuShortcut,
	ContextMenuSub,
	ContextMenuSubContent,
	ContextMenuSubTrigger,
	ContextMenuTrigger,
} from "@/components/ui/context-menu";
import { useNet } from "@/stores/net-store";
import { useTable } from "@/stores/table-store";
import { perform } from "../actions";
import { COLORS } from "../colors";
import { revealedTopCard } from "../library-top";
import * as op from "../operations";
import { askNumber, useScreen } from "../screen";
import { shortcutKeyFor } from "../shortcuts";

function ShortcutHint({
	contexto: context,
	nombre: name,
}: {
	contexto: "biblioteca" | "mesa";
	nombre: string;
}) {
	const keyName = shortcutKeyFor(context, name);
	return keyName ? <ContextMenuShortcut>{keyName}</ContextMenuShortcut> : null;
}

/** El menú de la biblioteca (`capturas/pablo/10–11`, `14`). */
export function LibraryMenu({
	jugador: player,
	children,
}: {
	jugador: PlayerId;
	children: ReactNode;
}) {
	const { t } = useLang();
	const me = useTable((s) => s.yo ?? 0);
	const name = useTable((s) => s.jugadores[player]?.nombre ?? "");
	const revealed = useTable((s) => s.jugadores[player]?.deArribaRevelada ?? false);
	// La de arriba está boca arriba por una revelación (no por jugar así): se puede desrevelar.
	const isTopSeen = useTable((s) => revealedTopCard(s, player)?.revelada ?? false);
	// En la biblioteca de otro, lo que se hace es por él (o lo mira quien juega).
	const isOthers = player !== me;
	const viewOnly = useNet((s) => s.papel === "espectador");
	if (viewOnly) return <>{children}</>;
	return (
		<ContextMenu>
			<ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
			<ContextualContent className="w-64 text-xs">
				{isOthers && (
					<ContextMenuLabel className="text-xs">
						{t("Biblioteca de {quien}", { quien: name })}
					</ContextMenuLabel>
				)}
				<ContextMenuItem onSelect={() => op.drawCards(1, player)}>
					<Icon icon="lucide:hand" />
					{t("Robar")}
					<ShortcutHint contexto="biblioteca" nombre="Robar" />
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() => askNumber(t("Robar cuántas"), 2, (n) => op.drawCards(n, player))}
				>
					<Icon icon="lucide:hand" />
					{t("Robar varias…")}
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() => askNumber(t("Moler cuántas"), 1, (n) => op.mill(n, player))}
				>
					<Icon icon="game-icons:tombstone" />
					{t("Moler…")}
					<ShortcutHint contexto="biblioteca" nombre="Moler" />
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.performFor(player, { que: "manifestar", n: 1 })}>
					<Icon icon="lucide:eye-off" />
					{t("Manifestar")}
				</ContextMenuItem>
				<ContextMenuSub>
					<ContextMenuSubTrigger>
						<Icon icon="lucide:trash-2" />
						{t("Exiliar la de arriba")}
					</ContextMenuSubTrigger>
					<ContextMenuSubContent className="text-xs">
						<ContextMenuItem onSelect={() => op.exileFromTop("normal", 1, player)}>
							{t("Boca arriba")}
							<ShortcutHint contexto="biblioteca" nombre="Exiliar la de arriba" />
						</ContextMenuItem>
						<ContextMenuItem onSelect={() => op.exileFromTop("bocaAbajo", 1, player)}>
							{t("Boca abajo (la puedes mirar)")}
							<ShortcutHint contexto="biblioteca" nombre="Exiliar la de arriba boca abajo" />
						</ContextMenuItem>
						<ContextMenuItem onSelect={() => op.exileFromTop("oculta", 1, player)}>
							{t("Oculta (nadie la ve)")}
						</ContextMenuItem>
						<ContextMenuItem
							onSelect={() =>
								askNumber(t("Exiliar cuántas"), 2, (n) => op.exileFromTop("normal", n, player))
							}
						>
							{t("Varias boca arriba…")}
						</ContextMenuItem>
					</ContextMenuSubContent>
				</ContextMenuSub>
				<ContextMenuSeparator />
				<ContextMenuItem onSelect={() => op.look("mirar", "arriba", player)}>
					<Icon icon="lucide:eye" />
					{t("Mirar las de arriba…")}
					<ShortcutHint contexto="biblioteca" nombre="Mirar la de arriba" />
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.look("mirar", "abajo", player)}>
					<Icon icon="lucide:arrow-down-to-line" />
					{t("Mirar las de abajo…")}
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.look("escrutar", "arriba", player)}>
					<Icon icon="lucide:eye" />
					{t("Escrutar…")}
					<ShortcutHint contexto="biblioteca" nombre="Escrutar" />
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.look("vigilar", "arriba", player)}>
					<Icon icon="lucide:eye" />
					{t("Vigilar…")}
					<ShortcutHint contexto="biblioteca" nombre="Vigilar" />
				</ContextMenuItem>
				{/* Revelar y lanzar es de quien lanza: siempre sobre la biblioteca propia. */}
				{!isOthers && (
					<>
						<ContextMenuItem
							onSelect={() => useScreen.getState().abrir({ tipo: "revelar", preset: "cascada" })}
						>
							<Icon icon="lucide:sparkles" />
							{t("Cascada, varias veces…")}
						</ContextMenuItem>
						<ContextMenuItem onSelect={() => useScreen.getState().abrir({ tipo: "revelar" })}>
							<Icon icon="lucide:sparkles" />
							{t("Revelar y lanzar… (cascada, descubrir)")}
						</ContextMenuItem>
					</>
				)}
				<ContextMenuSeparator />
				<ContextMenuItem onSelect={() => op.search("todo", player)}>
					<Icon icon="lucide:search" />
					{t("Buscar una carta")}
					<ShortcutHint contexto="biblioteca" nombre="Buscar una carta" />
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.search("tierra", player)}>
					<Icon icon="lucide:trees" />
					{t("Buscar una tierra")}
					<ShortcutHint contexto="biblioteca" nombre="Buscar una tierra" />
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.performFor(player, { que: "revelarArriba", n: 1 })}>
					<Icon icon="lucide:eye" />
					{t("Revelar la de arriba")}
				</ContextMenuItem>
				{/* Solo su dueño deja de revelarla: lo que otro enseña no se lo tapa nadie. */}
				{isTopSeen && !isOthers && (
					<ContextMenuItem onSelect={() => op.performFor(player, { que: "ocultarArriba", n: 1 })}>
						<Icon icon="lucide:eye-off" />
						{t("Dejar de revelar la de arriba")}
					</ContextMenuItem>
				)}
				{/* En la de otro, ponerlo sí (Lantern of Insight); quitarlo es de su dueño. */}
				{(!isOthers || !revealed) && (
					<ContextMenuItem
						onSelect={() => op.performFor(player, { que: "deArribaRevelada", si: !revealed })}
					>
						{revealed ? <Icon icon="lucide:eye-off" /> : <Icon icon="lucide:eye" />}
						{revealed
							? t("Dejar de jugar con la de arriba revelada")
							: t("Jugar con la de arriba revelada")}
					</ContextMenuItem>
				)}
				<ContextMenuSeparator />
				<ContextMenuItem onSelect={() => op.shuffle(player)}>
					<Icon icon="lucide:shuffle" />
					{t("Barajar")}
					<ShortcutHint contexto="biblioteca" nombre="Barajar" />
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.performFor(player, { que: "rueda", robar: null })}>
					<Icon icon="lucide:refresh-cw" />
					{t("Rueda (la mano al fondo, barajar y robar las mismas)")}
				</ContextMenuItem>
			</ContextualContent>
		</ContextMenu>
	);
}

/** El menú de cementerio, exilio, mando o banquillo: verlo y lo de todas a la vez. */
export function ZoneMenu({
	zona: zone,
	jugador: player,
	children,
}: {
	zona: Zone;
	jugador: PlayerId;
	children: ReactNode;
}) {
	const { t } = useLang();
	const show = () => useScreen.getState().abrir({ tipo: "zona", jugador: player, zona: zone });
	const bulk = zone === "cementerio" || zone === "exilio";
	const viewOnly = useNet((s) => s.papel === "espectador");
	if (viewOnly) return <>{children}</>;
	return (
		<ContextMenu>
			<ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
			<ContextualContent className="w-64 text-xs">
				<ContextMenuItem onSelect={show}>
					<Icon icon="lucide:grid-3x3" />
					{t("Ver")}
				</ContextMenuItem>
				{bulk && (
					<>
						<ContextMenuSub>
							<ContextMenuSubTrigger>
								<Icon icon="game-icons:rolling-dices" />
								{t("Una al azar…")}
							</ContextMenuSubTrigger>
							<ContextMenuSubContent className="text-xs">
								{(
									[
										["mano", markForTranslation("A la mano")],
										["campo", markForTranslation("Al campo")],
										["exilio", markForTranslation("Al exilio")],
									] as [Zone, string][]
								)
									.filter(([a]) => a !== zone)
									.map(([a, name]) => (
										<ContextMenuItem
											key={a}
											onSelect={() =>
												op.performFor(player, {
													que: "alAzarDe",
													zona: zone,
													a,
													filtro: {
														noTierra: false,
														supertipo: null,
														tipo: null,
														cmc: null,
														colores: [],
														nombre: null,
													},
												})
											}
										>
											{t(name)}
										</ContextMenuItem>
									))}
							</ContextMenuSubContent>
						</ContextMenuSub>
						<ContextMenuItem
							onSelect={() => op.performFor(player, { que: "barajarTodoDentro", zona: zone })}
						>
							<Icon icon="lucide:shuffle" />
							{t("Barajar todas en la biblioteca")}
						</ContextMenuItem>
						<ContextMenuItem
							onSelect={() => op.performFor(player, { que: "todoAlFondoAlAzar", zona: zone })}
						>
							<Icon icon="lucide:arrow-down-to-line" />
							{t("Todas al fondo, en orden al azar")}
						</ContextMenuItem>
						{zone !== "exilio" && (
							<ContextMenuItem
								onSelect={() => op.performFor(player, { que: "exiliarTodo", zona: zone })}
							>
								<Icon icon="lucide:trash-2" />
								{t("Exiliarlas todas")}
							</ContextMenuItem>
						)}
					</>
				)}
			</ContextualContent>
		</ContextMenu>
	);
}

/** El menú del campo vacío (`capturas/pablo/18`). */
export function BattlefieldMenu({
	jugador: player,
	children,
	posicion: position,
}: {
	/** De quién es el campo (el que se mira). */
	jugador: PlayerId;
	children: ReactNode;
	/** Dónde se abrió el menú, en posición del motor (para la bolita). */
	posicion: () => { x: number; y: number };
}) {
	const { t } = useLang();
	const viewOnly = useNet((s) => s.papel === "espectador");
	// El campo protegido de otro (en red): ni enderezarlo ni ordenarlo (el motor lo rechaza).
	const closed = useTable(
		(s) =>
			s.opciones?.campoAjenoProtegido === true && s.yo !== player && !s.opciones.todosTocanTodo,
	);
	if (viewOnly) return <>{children}</>;
	return (
		<ContextMenu>
			<ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
			<ContextualContent className="w-60 text-xs">
				{!closed && (
					<ContextMenuItem onSelect={() => op.untapAll(player)}>
						<Icon icon="lucide:rotate-ccw" />
						{t("Enderezar todo")}
						<ShortcutHint contexto="mesa" nombre="Enderezar todo" />
					</ContextMenuItem>
				)}
				<ContextMenuItem
					onSelect={() => {
						const m = useTable.getState();
						m.seleccionar(m.zonas[`${player}:campo`]?.cartas ?? []);
					}}
				>
					<Icon icon="lucide:mouse-pointer-click" />
					{t("Elegir todo")}
					<ShortcutHint contexto="mesa" nombre="Elegir todo el campo" />
				</ContextMenuItem>
				{!closed && (
					<ContextMenuItem onSelect={() => op.performFor(player, { que: "organizar" })}>
						<Icon icon="lucide:layout-grid" />
						{t("Organizar el campo")}
					</ContextMenuItem>
				)}
				<ContextMenuItem
					onSelect={() => useScreen.getState().abrir({ tipo: "fichas", para: player })}
				>
					<Icon icon="lucide:square-stack" />
					{t("Crear ficha…")}
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() =>
						useScreen.getState().abrir({ tipo: "zona", jugador: player, zona: "cementerio" })
					}
				>
					<Icon icon="game-icons:tombstone" />
					{t("Cementerios y exilios")}
				</ContextMenuItem>
				{useTable.getState().yo !== null && (
					<ContextMenuItem onSelect={() => useScreen.getState().abrir({ tipo: "flechas" })}>
						<Icon icon="game-icons:on-target" />
						{t("Mis flechas…")}
					</ContextMenuItem>
				)}
				<ContextMenuItem onSelect={() => perform({ que: "quitarFlechas", de: null })}>
					<Icon icon="lucide:unlink" />
					{t("Quitar mis flechas")}
				</ContextMenuItem>
				{useTable.getState().yo !== null && (
					<ContextMenuItem
						onSelect={() => useScreen.getState().abrir({ tipo: "nota", carta: null })}
					>
						<Icon icon="lucide:sticky-note" />
						{t("Añadir nota…")}
					</ContextMenuItem>
				)}
				<ContextMenuSub>
					<ContextMenuSubTrigger>{t("Poner una bolita aquí")}</ContextMenuSubTrigger>
					<ContextMenuSubContent className="text-xs">
						<div className="grid grid-cols-8 gap-1 p-1.5">
							{COLORS.map((color, i) => (
								<button
									key={color}
									type="button"
									aria-label={color}
									onClick={() =>
										void perform({
											que: "ponerBolita",
											campoDe: player,
											pos: position(),
											color: i,
											tamano: "M",
										})
									}
									className="size-5 rounded-full ring-1 ring-white/20"
									style={{ background: color }}
								/>
							))}
						</div>
					</ContextMenuSubContent>
				</ContextMenuSub>
			</ContextualContent>
		</ContextMenu>
	);
}

/**
 * **El menú de la mano de otro jugador**: mirarla (Peek, Thoughtseize: sus
 * cartas se ven boca arriba en su sitio y, como se ven, se pueden mover, p. ej.
 * al cementerio), hacer que descarte al azar o entera, que la enseñe a todos
 * (Telepathy) o que robe. Queda todo en el registro.
 */
export function OtherHandMenu({
	jugador: player,
	children,
}: {
	jugador: PlayerId;
	children: ReactNode;
}) {
	const { t } = useLang();
	const name = useTable((s) => s.jugadores[player]?.nombre ?? "");
	const looking = useTable((s) => (s.zonas[`${player}:mano`]?.visibles.length ?? 0) > 0);
	const revealed = useTable((s) => s.jugadores[player]?.manoRevelada ?? false);
	const viewOnly = useNet((s) => s.papel === "espectador");
	if (viewOnly) return <>{children}</>;
	return (
		<ContextMenu>
			<ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
			<ContextualContent className="w-64 text-xs">
				<ContextMenuLabel className="text-xs">
					{t("Mano de {quien}", { quien: name })}
				</ContextMenuLabel>
				<ContextMenuItem onSelect={() => op.lookAtHand(player, !looking)}>
					{looking ? <Icon icon="lucide:eye-off" /> : <Icon icon="lucide:eye" />}
					{looking ? t("Dejar de mirar su mano") : t("Mirar su mano")}
				</ContextMenuItem>
				{/* Que la enseñe, sí (Telepathy); dejar de enseñarla es suyo (el motor lo rechaza). */}
				{!revealed && (
					<ContextMenuItem onSelect={() => op.performFor(player, { que: "revelarMano", si: true })}>
						<Icon icon="lucide:eye" />
						{t("Que enseñe su mano a todos")}
					</ContextMenuItem>
				)}
				<ContextMenuSeparator />
				<ContextMenuItem
					onSelect={() =>
						askNumber(t("Descartar cuántas al azar"), 1, (n) =>
							op.performFor(player, { que: "descartar", modo: { tipo: "alAzar", valor: n } }),
						)
					}
				>
					<Icon icon="game-icons:rolling-dices" />
					{t("Que descarte al azar…")}
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() => op.performFor(player, { que: "descartar", modo: { tipo: "todas" } })}
				>
					<Icon icon="lucide:trash-2" />
					{t("Que descarte toda la mano")}
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() => askNumber(t("Robar cuántas"), 1, (n) => op.drawCards(n, player))}
				>
					<Icon icon="lucide:hand" />
					{t("Que robe…")}
				</ContextMenuItem>
			</ContextualContent>
		</ContextMenu>
	);
}
