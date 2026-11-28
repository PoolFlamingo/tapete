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

/** The library menu (`capturas/pablo/10–11`, `14`). */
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
	// The top card is face up because of a reveal (not because of playing that way): it can be unrevealed.
	const isTopSeen = useTable((s) => revealedTopCard(s, player)?.revelada ?? false);
	// In someone else's library, what is done is on their behalf (or the player looks at it).
	const isOthers = player !== me;
	const viewOnly = useNet((s) => s.papel === "espectador");
	if (viewOnly) return <>{children}</>;
	return (
		<ContextMenu>
			<ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
			<ContextualContent className="w-64 text-xs">
				{isOthers && (
					<ContextMenuLabel className="text-xs">
						{t("{quien}'s library", { quien: name })}
					</ContextMenuLabel>
				)}
				<ContextMenuItem onSelect={() => op.drawCards(1, player)}>
					<Icon icon="lucide:hand" />
					{t("Draw")}
					<ShortcutHint contexto="biblioteca" nombre="Draw" />
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() => askNumber(t("Draw how many"), 2, (n) => op.drawCards(n, player))}
				>
					<Icon icon="lucide:hand" />
					{t("Draw several…")}
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() => askNumber(t("Mill how many"), 1, (n) => op.mill(n, player))}
				>
					<Icon icon="game-icons:tombstone" />
					{t("Mill…")}
					<ShortcutHint contexto="biblioteca" nombre="Mill" />
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.performFor(player, { que: "manifestar", n: 1 })}>
					<Icon icon="lucide:eye-off" />
					{t("Manifest")}
				</ContextMenuItem>
				<ContextMenuSub>
					<ContextMenuSubTrigger>
						<Icon icon="lucide:trash-2" />
						{t("Exile the top card")}
					</ContextMenuSubTrigger>
					<ContextMenuSubContent className="text-xs">
						<ContextMenuItem onSelect={() => op.exileFromTop("normal", 1, player)}>
							{t("Face up")}
							<ShortcutHint contexto="biblioteca" nombre="Exile the top card" />
						</ContextMenuItem>
						<ContextMenuItem onSelect={() => op.exileFromTop("bocaAbajo", 1, player)}>
							{t("Face down (you can look at it)")}
							<ShortcutHint contexto="biblioteca" nombre="Exile the top card face down" />
						</ContextMenuItem>
						<ContextMenuItem onSelect={() => op.exileFromTop("oculta", 1, player)}>
							{t("Hidden (no one sees it)")}
						</ContextMenuItem>
						<ContextMenuItem
							onSelect={() =>
								askNumber(t("Exile how many"), 2, (n) => op.exileFromTop("normal", n, player))
							}
						>
							{t("Several face up…")}
						</ContextMenuItem>
					</ContextMenuSubContent>
				</ContextMenuSub>
				<ContextMenuSeparator />
				<ContextMenuItem onSelect={() => op.look("mirar", "arriba", player)}>
					<Icon icon="lucide:eye" />
					{t("Look at the top cards…")}
					<ShortcutHint contexto="biblioteca" nombre="Look at the top card" />
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.look("mirar", "abajo", player)}>
					<Icon icon="lucide:arrow-down-to-line" />
					{t("Look at the bottom cards…")}
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.look("escrutar", "arriba", player)}>
					<Icon icon="lucide:eye" />
					{t("Scry…")}
					<ShortcutHint contexto="biblioteca" nombre="Scry" />
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.look("vigilar", "arriba", player)}>
					<Icon icon="lucide:eye" />
					{t("Surveil…")}
					<ShortcutHint contexto="biblioteca" nombre="Surveil" />
				</ContextMenuItem>
				{/* Reveal and cast belongs to the caster: always on your own library. */}
				{!isOthers && (
					<>
						<ContextMenuItem
							onSelect={() => useScreen.getState().abrir({ tipo: "revelar", preset: "cascada" })}
						>
							<Icon icon="lucide:sparkles" />
							{t("Cascade, several times…")}
						</ContextMenuItem>
						<ContextMenuItem onSelect={() => useScreen.getState().abrir({ tipo: "revelar" })}>
							<Icon icon="lucide:sparkles" />
							{t("Reveal and cast… (Cascade, Discover)")}
						</ContextMenuItem>
					</>
				)}
				<ContextMenuSeparator />
				<ContextMenuItem onSelect={() => op.search("todo", player)}>
					<Icon icon="lucide:search" />
					{t("Search for a card")}
					<ShortcutHint contexto="biblioteca" nombre="Search for a card" />
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.search("tierra", player)}>
					<Icon icon="lucide:trees" />
					{t("Search for a land")}
					<ShortcutHint contexto="biblioteca" nombre="Search for a land" />
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.performFor(player, { que: "revelarArriba", n: 1 })}>
					<Icon icon="lucide:eye" />
					{t("Reveal the top card")}
				</ContextMenuItem>
				{/* Only its owner stops revealing it: nobody covers what someone else shows. */}
				{isTopSeen && !isOthers && (
					<ContextMenuItem onSelect={() => op.performFor(player, { que: "ocultarArriba", n: 1 })}>
						<Icon icon="lucide:eye-off" />
						{t("Stop revealing the top card")}
					</ContextMenuItem>
				)}
				{/* On someone else's, setting it yes (Lantern of Insight); removing it is up to its owner. */}
				{(!isOthers || !revealed) && (
					<ContextMenuItem
						onSelect={() => op.performFor(player, { que: "deArribaRevelada", si: !revealed })}
					>
						{revealed ? <Icon icon="lucide:eye-off" /> : <Icon icon="lucide:eye" />}
						{revealed
							? t("Stop playing with the top card revealed")
							: t("Play with the top card revealed")}
					</ContextMenuItem>
				)}
				<ContextMenuSeparator />
				<ContextMenuItem onSelect={() => op.shuffle(player)}>
					<Icon icon="lucide:shuffle" />
					{t("Shuffle")}
					<ShortcutHint contexto="biblioteca" nombre="Shuffle" />
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.performFor(player, { que: "rueda", robar: null })}>
					<Icon icon="lucide:refresh-cw" />
					{t("Wheel (hand to the bottom, shuffle and draw as many)")}
				</ContextMenuItem>
			</ContextualContent>
		</ContextMenu>
	);
}

/** The graveyard, exile, command or sideboard menu: view it and actions on all at once. */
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
					{t("Preview")}
				</ContextMenuItem>
				{bulk && (
					<>
						<ContextMenuSub>
							<ContextMenuSubTrigger>
								<Icon icon="game-icons:rolling-dices" />
								{t("One at random…")}
							</ContextMenuSubTrigger>
							<ContextMenuSubContent className="text-xs">
								{(
									[
										["mano", markForTranslation("To hand")],
										["campo", markForTranslation("To battlefield")],
										["exilio", markForTranslation("To exile")],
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
							{t("Shuffle all into library")}
						</ContextMenuItem>
						<ContextMenuItem
							onSelect={() => op.performFor(player, { que: "todoAlFondoAlAzar", zona: zone })}
						>
							<Icon icon="lucide:arrow-down-to-line" />
							{t("All to the bottom, in random order")}
						</ContextMenuItem>
						{zone !== "exilio" && (
							<ContextMenuItem
								onSelect={() => op.performFor(player, { que: "exiliarTodo", zona: zone })}
							>
								<Icon icon="lucide:trash-2" />
								{t("Exile them all")}
							</ContextMenuItem>
						)}
					</>
				)}
			</ContextualContent>
		</ContextMenu>
	);
}

/** The empty battlefield menu (`capturas/pablo/18`). */
export function BattlefieldMenu({
	jugador: player,
	children,
	posicion: position,
}: {
	/** Whose battlefield it is (the one being viewed). */
	jugador: PlayerId;
	children: ReactNode;
	/** Where the menu was opened, as an engine position (for the marker). */
	posicion: () => { x: number; y: number };
}) {
	const { t } = useLang();
	const viewOnly = useNet((s) => s.papel === "espectador");
	// Someone else's protected battlefield (over the network): neither untap nor arrange it (the engine rejects it).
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
						{t("Untap all")}
						<ShortcutHint contexto="mesa" nombre="Untap all" />
					</ContextMenuItem>
				)}
				<ContextMenuItem
					onSelect={() => {
						const m = useTable.getState();
						m.seleccionar(m.zonas[`${player}:campo`]?.cartas ?? []);
					}}
				>
					<Icon icon="lucide:mouse-pointer-click" />
					{t("Select all##everything")}
					<ShortcutHint contexto="mesa" nombre="Select the whole battlefield" />
				</ContextMenuItem>
				{!closed && (
					<ContextMenuItem onSelect={() => op.performFor(player, { que: "organizar" })}>
						<Icon icon="lucide:layout-grid" />
						{t("Arrange the battlefield")}
					</ContextMenuItem>
				)}
				<ContextMenuItem
					onSelect={() => useScreen.getState().abrir({ tipo: "fichas", para: player })}
				>
					<Icon icon="lucide:square-stack" />
					{t("Create token…")}
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() =>
						useScreen.getState().abrir({ tipo: "zona", jugador: player, zona: "cementerio" })
					}
				>
					<Icon icon="game-icons:tombstone" />
					{t("Graveyards and exile")}
				</ContextMenuItem>
				{useTable.getState().yo !== null && (
					<ContextMenuItem onSelect={() => useScreen.getState().abrir({ tipo: "flechas" })}>
						<Icon icon="game-icons:on-target" />
						{t("My arrows…")}
					</ContextMenuItem>
				)}
				<ContextMenuItem onSelect={() => perform({ que: "quitarFlechas", de: null })}>
					<Icon icon="lucide:unlink" />
					{t("Remove my arrows")}
				</ContextMenuItem>
				{useTable.getState().yo !== null && (
					<ContextMenuItem
						onSelect={() => useScreen.getState().abrir({ tipo: "nota", carta: null })}
					>
						<Icon icon="lucide:sticky-note" />
						{t("Add note…")}
					</ContextMenuItem>
				)}
				<ContextMenuSub>
					<ContextMenuSubTrigger>{t("Place a marker here")}</ContextMenuSubTrigger>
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
 * **The menu of another player's hand**: look at it (Peek, Thoughtseize: its
 * cards are seen face up in their place and, being seen, can be moved, e.g. to
 * the graveyard), make them discard at random or entirely, have them show it to
 * everyone (Telepathy) or draw. It all ends up in the log.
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
					{t("{quien}'s hand", { quien: name })}
				</ContextMenuLabel>
				<ContextMenuItem onSelect={() => op.lookAtHand(player, !looking)}>
					{looking ? <Icon icon="lucide:eye-off" /> : <Icon icon="lucide:eye" />}
					{looking ? t("Stop looking at their hand") : t("Look at their hand")}
				</ContextMenuItem>
				{/* Having them show it, yes (Telepathy); ceasing to show it is theirs (the engine rejects it). */}
				{!revealed && (
					<ContextMenuItem onSelect={() => op.performFor(player, { que: "revelarMano", si: true })}>
						<Icon icon="lucide:eye" />
						{t("Make them reveal their hand")}
					</ContextMenuItem>
				)}
				<ContextMenuSeparator />
				<ContextMenuItem
					onSelect={() =>
						askNumber(t("Discard how many at random"), 1, (n) =>
							op.performFor(player, { que: "descartar", modo: { tipo: "alAzar", valor: n } }),
						)
					}
				>
					<Icon icon="game-icons:rolling-dices" />
					{t("Make them discard at random…")}
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() => op.performFor(player, { que: "descartar", modo: { tipo: "todas" } })}
				>
					<Icon icon="lucide:trash-2" />
					{t("Make them discard their hand")}
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() => askNumber(t("Draw how many"), 1, (n) => op.drawCards(n, player))}
				>
					<Icon icon="lucide:hand" />
					{t("Make them draw…")}
				</ContextMenuItem>
			</ContextualContent>
		</ContextMenu>
	);
}
