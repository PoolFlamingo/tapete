import type { ReactNode } from "react";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { ResolveMode } from "@/bindings/ResolveMode";
import { ContextualContent } from "@/components/contextual-content";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import {
	ContextMenu,
	ContextMenuItem,
	ContextMenuSeparator,
	ContextMenuShortcut,
	ContextMenuSub,
	ContextMenuSubContent,
	ContextMenuSubTrigger,
	ContextMenuTrigger,
} from "@/components/ui/context-menu";
import { useNet } from "@/stores/net-store";
import { useTable } from "@/stores/table-store";
import {
	actionTargets,
	destination,
	moveCards,
	perform,
	positions,
	sharedDestination,
} from "../actions";
import { COLORS, KEYWORDS } from "../colors";
import { counterName, withTemporary } from "../counters";
import * as op from "../operations";
import { othersBattlefield } from "../privacy";
import { askNumber, useScreen } from "../screen";
import { prettyKey, shortcutKeyFor } from "../shortcuts";
import { CardMenuNotes } from "../table-notes";

function ShortcutHint({ nombre: name }: { nombre: string }) {
	const keyName = shortcutKeyFor("carta", name);
	return keyName ? <ContextMenuShortcut>{keyName}</ContextMenuShortcut> : null;
}

/**
 * **A card's right-click menu** (`capturas/pablo/12–13`). It changes by zone:
 * battlefield, hand, stack, command, graveyard and exile. It acts on the
 * selection if the card is in it.
 */
export function CardMenu({ c, children }: { c: CardView; children: ReactNode }) {
	const { t } = useLang();
	const zone = c.zona.tipo === "de" ? c.zona.zona : c.zona.zona;
	const open = (isOpen: boolean) => {
		if (!isOpen) return;
		const m = useTable.getState();
		if (!m.seleccion.includes(c.id)) m.seleccionar([c.id]);
	};
	const viewOnly = useNet((s) => s.papel === "espectador");
	// On someone else's (protected) battlefield you only look or take control.
	const isOthers = useTable((s) => othersBattlefield(s, c));
	const me = useTable((s) => s.yo);
	if (viewOnly) return <>{children}</>;
	return (
		<ContextMenu onOpenChange={open}>
			<ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
			<ContextualContent className="w-64 text-xs">
				<ContextMenuItem onSelect={() => op.inspect(c.id)} disabled={!c.origen}>
					<Icon icon="lucide:eye" />
					{t("Inspect")}
					<ShortcutHint nombre="Inspect" />
				</ContextMenuItem>
				<ContextMenuSeparator />
				{isOthers && <ControlSubmenu c={c} />}
				{zone === "campo" && !isOthers && <BattlefieldItems c={c} />}
				{/* A card from someone else's hand (because they showed it to you or you looked) is not
					    played or shown for them: it is only read or moved (a chosen discard, Duress). */}
				{zone === "mano" && c.dueno === me && <HandCardItems c={c} />}
				{zone === "pila" && <StackCardItems c={c} />}
				{zone === "mando" && <CommandZoneItems c={c} />}
				{(zone === "cementerio" || zone === "exilio" || zone === "banquillo") && (
					<OtherZoneItems c={c} />
				)}
				{zone === "campo" && (
					<>
						<ContextMenuSeparator />
						<CardMenuNotes carta={c.id} />
					</>
				)}
				{!isOthers && (
					<>
						<ContextMenuSeparator />
						<MoveToSubmenu c={c} />
					</>
				)}
			</ContextualContent>
		</ContextMenu>
	);
}

function BattlefieldItems({ c }: { c: CardView }) {
	const { t } = useLang();
	const several = useTable((s) => s.seleccion.length > 1 && s.seleccion.includes(c.id));
	const faces = c.origen?.caras.length ?? 1;
	return (
		<>
			<ContextMenuItem onSelect={() => op.tap(c.id)}>
				<Icon icon="lucide:rotate-cw" />
				{c.girada ? t("Untap") : t("Tap")}
				<ShortcutHint nombre="Tap / untap" />
			</ContextMenuItem>
			<ContextMenuItem onSelect={() => op.turnFaceDown(c.id)}>
				{c.bocaAbajo ? <Icon icon="lucide:eye" /> : <Icon icon="lucide:eye-off" />}
				{c.bocaAbajo ? t("Face up") : t("Face down")}
				<ShortcutHint nombre="Face down" />
			</ContextMenuItem>
			{faces > 1 && (
				<ContextMenuItem onSelect={() => op.transform(c.id)}>
					<Icon icon="lucide:flip-horizontal-2" />
					{t("Transform")}
					<ShortcutHint nombre="Transform" />
				</ContextMenuItem>
			)}
			<ControlSubmenu c={c} />
			{c.bocaAbajo && c.controlador === useTable.getState().yo && <ShowSubmenu c={c} />}
			<CountersSubmenu c={c} />
			<ContextMenuItem onSelect={() => useScreen.getState().abrir({ tipo: "pt", carta: c.id })}>
				<Icon icon="game-icons:crossed-swords" />
				{t("Power and toughness…")}
				<ShortcutHint nombre="Power and toughness" />
			</ContextMenuItem>
			<ContextMenuItem
				onSelect={() => useScreen.getState().abrir({ tipo: "etiqueta", carta: c.id })}
			>
				<Icon icon="lucide:tag" />
				{t("Label…")}
			</ContextMenuItem>
			<ContextMenuSeparator />
			{c.adjuntaA !== null ? (
				<ContextMenuItem onSelect={() => op.detach(c.id)}>
					<Icon icon="lucide:link-2-off" />
					{t("Unattach")}
				</ContextMenuItem>
			) : (
				<ContextMenuItem onSelect={() => op.startAttaching(c.id)}>
					<Icon icon="lucide:paperclip" />
					{t("Attach to…")}
					<ShortcutHint nombre="Attach to…" />
				</ContextMenuItem>
			)}
			{several ? (
				<MultiArrowSubmenu c={c} />
			) : (
				<ContextMenuItem onSelect={() => op.arrow(c.id, "ataque")}>
					<Icon icon="game-icons:on-target" />
					{t("Attack / target")}
					<ShortcutHint nombre="Attack / target" />
				</ContextMenuItem>
			)}
			<ContextMenuItem onSelect={() => op.abilityOnStack(c.id)}>
				<Icon icon="lucide:sparkles" />
				{t("Put ability on the stack…")}
			</ContextMenuItem>
			<ContextMenuItem onSelect={() => op.phaseOut(c.id)}>
				<Icon icon="game-icons:ghost" />
				{c.faseFuera ? t("Phase in") : t("Phase out")}
			</ContextMenuItem>
			<ContextMenuItem onSelect={() => op.doesNotUntap(c.id)}>
				<Icon icon="lucide:ban" />
				{c.noEndereza ? t("Untaps normally") : t("Doesn't untap")}
			</ContextMenuItem>
			<ContextMenuItem onSelect={() => op.copyToken(c.id)}>
				<Icon icon="lucide:copy" />
				{t("Create a token copy")}
			</ContextMenuItem>
			<HighlightSubmenu c={c} />
			{(c.cantidad > 1 || several) && <PileSubmenu c={c} varias={several} />}
		</>
	);
}

/**
 * "Attack / target" with several chosen: only the clicked card or all together
 * against the same target (an arrow from each).
 */
function MultiArrowSubmenu({ c }: { c: CardView }) {
	const { t } = useLang();
	return (
		<ContextMenuSub>
			<ContextMenuSubTrigger>
				<Icon icon="game-icons:on-target" />
				{t("Attack / target")}
			</ContextMenuSubTrigger>
			<ContextMenuSubContent className="w-56 text-xs">
				<ContextMenuItem onSelect={() => op.arrow(c.id, "ataque")}>
					<Icon icon="game-icons:on-target" />
					{t("Only this one")}
					<ShortcutHint nombre="Attack / target" />
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.arrow(c.id, "ataque", true)}>
					<Icon icon="game-icons:crossed-swords" />
					{t("Together (all selected)")}
				</ContextMenuItem>
			</ContextMenuSubContent>
		</ContextMenuSub>
	);
}

/**
 * Giving control of something of mine to another player (donate) or taking that
 * of what another controls (steal, forever or until end of turn). What the card
 * carries goes with it: counters, equipment, auras and stacks.
 */
function ControlSubmenu({ c }: { c: CardView }) {
	const { t } = useLang();
	const me = useTable((s) => s.yo);
	const players = useTable((s) => s.jugadores);
	if (me === null) return null;
	if (c.controlador !== me) {
		return (
			<>
				<ContextMenuItem onSelect={() => op.takeControl(actionTargets(c.id))}>
					<Icon icon="lucide:arrow-left-right" />
					{t("Take control")}
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.takeControl(actionTargets(c.id), true)}>
					<Icon icon="lucide:clock" />
					{t("Take control until end of turn")}
				</ContextMenuItem>
			</>
		);
	}
	const others = Object.values(players).filter((j) => j.id !== me && j.eliminado === null);
	return (
		<ContextMenuSub>
			<ContextMenuSubTrigger disabled={others.length === 0}>
				<Icon icon="lucide:gift" />
				{t("Give control to…")}
			</ContextMenuSubTrigger>
			<ContextMenuSubContent className="text-xs">
				{others.map((j) => (
					<ContextMenuItem key={j.id} onSelect={() => op.giveControl(actionTargets(c.id), j.id)}>
						<span className="size-2.5 rounded-full" style={{ background: j.color }} />
						{j.nombre}
					</ContextMenuItem>
				))}
			</ContextMenuSubContent>
		</ContextMenuSub>
	);
}

function CountersSubmenu({ c }: { c: CardView }) {
	const { t } = useLang();
	return (
		<ContextMenuSub>
			<ContextMenuSubTrigger>
				<Icon icon="lucide:hash" />
				{t("Counters")}
			</ContextMenuSubTrigger>
			<ContextMenuSubContent className="w-56 text-xs">
				<ContextMenuItem onSelect={() => op.plusOne(c.id, 1)}>
					<Icon icon="lucide:plus" />
					{t("Add +1/+1")}
					<ShortcutHint nombre="Add +1/+1" />
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.plusOne(c.id, -1)}>
					<Icon icon="lucide:minus" />
					{t("Remove +1/+1")}
					<ShortcutHint nombre="Remove +1/+1" />
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() =>
						useScreen.getState().abrir({ tipo: "contador", cartas: actionTargets(c.id) })
					}
				>
					<Icon icon="lucide:hash" />
					{t("Add counter…")}
					<ShortcutHint nombre="Add counter" />
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() =>
						useScreen
							.getState()
							.abrir({ tipo: "contador", cartas: actionTargets(c.id), temporal: true })
					}
				>
					<Icon icon="lucide:clock" />
					{t("Add temporary counter…")}
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() => useScreen.getState().abrir({ tipo: "editarContadores", carta: c.id })}
					disabled={Object.keys(c.contadores).length + c.palabrasClave.length === 0}
				>
					<Icon icon="lucide:pencil" />
					{t("Edit counters…")}
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() => perform({ que: "multiplicarContadores", carta: c.id, por: 2 })}
					disabled={Object.keys(c.contadores).length === 0}
				>
					<Icon icon="lucide:layers" />
					{t("Double the counters")}
				</ContextMenuItem>
				<ContextMenuSub>
					<ContextMenuSubTrigger>{t("Keyword counters")}</ContextMenuSubTrigger>
					<ContextMenuSubContent className="max-h-80 overflow-y-auto text-xs">
						{KEYWORDS.map((p) => (
							<ContextMenuItem
								key={p.tipo}
								onSelect={() =>
									perform({
										que: "contadorClave",
										cartas: actionTargets(c.id),
										palabra: p.tipo,
										si: !c.palabrasClave.includes(p.tipo),
									})
								}
							>
								{c.palabrasClave.includes(p.tipo) ? "✓ " : ""}
								{t(p.nombre)}
							</ContextMenuItem>
						))}
						<ContextMenuSeparator />
						<ContextMenuSub>
							<ContextMenuSubTrigger>
								<Icon icon="lucide:clock" />
								{t("Until end of turn")}
							</ContextMenuSubTrigger>
							<ContextMenuSubContent className="max-h-80 overflow-y-auto text-xs">
								{KEYWORDS.map((p) => {
									const temporary = withTemporary(p.tipo, true);
									return (
										<ContextMenuItem
											key={temporary}
											onSelect={() =>
												perform({
													que: "contadorClave",
													cartas: actionTargets(c.id),
													palabra: temporary,
													si: !c.palabrasClave.includes(temporary),
												})
											}
										>
											{c.palabrasClave.includes(temporary) ? "✓ " : ""}
											{t(p.nombre)}
										</ContextMenuItem>
									);
								})}
							</ContextMenuSubContent>
						</ContextMenuSub>
					</ContextMenuSubContent>
				</ContextMenuSub>
				{Object.keys(c.contadores).length > 0 && (
					<>
						<ContextMenuSeparator />
						{Object.keys(c.contadores).map((kind) => (
							<ContextMenuItem
								key={kind}
								onSelect={() =>
									perform({ que: "fijarContador", carta: c.id, tipo: kind, valor: 0 })
								}
							>
								<Icon icon="lucide:trash-2" />
								{t("Remove {tipo} counters", { tipo: counterName(kind, t) })}
							</ContextMenuItem>
						))}
					</>
				)}
			</ContextMenuSubContent>
		</ContextMenuSub>
	);
}

function HighlightSubmenu({ c }: { c: CardView }) {
	const { t } = useLang();
	return (
		<ContextMenuSub>
			<ContextMenuSubTrigger>
				<Icon icon="lucide:highlighter" />
				{t("Highlight")}
				<ContextMenuShortcut>{prettyKey("p")}</ContextMenuShortcut>
			</ContextMenuSubTrigger>
			<ContextMenuSubContent className="text-xs">
				<div className="grid grid-cols-8 gap-1 p-1.5">
					{COLORS.map((color, i) => (
						<button
							key={color}
							type="button"
							aria-label={color}
							onClick={() => void op.highlight(c.id, i)}
							className="size-5 rounded-full ring-1 ring-white/20"
							style={{ background: color }}
						/>
					))}
				</div>
				<ContextMenuItem onSelect={() => op.highlight(c.id, null)} disabled={c.resaltada === null}>
					<Icon icon="lucide:trash-2" />
					{t("Remove highlight")}
				</ContextMenuItem>
			</ContextMenuSubContent>
		</ContextMenuSub>
	);
}

function PileSubmenu({ c, varias: several }: { c: CardView; varias: boolean }) {
	const { t } = useLang();
	return (
		<ContextMenuSub>
			<ContextMenuSubTrigger>
				<Icon icon="lucide:square-stack" />
				{t("Pile")}
			</ContextMenuSubTrigger>
			<ContextMenuSubContent className="w-52 text-xs">
				{several && (
					<ContextMenuItem onSelect={() => op.pileUp(c.id)}>
						<Icon icon="lucide:square-stack" />
						{t("Pile up the selected cards")}
					</ContextMenuItem>
				)}
				{c.cantidad > 1 && (
					<>
						<ContextMenuItem onSelect={() => op.takeFromPile(c.id)}>
							<Icon icon="lucide:move-right" />
							{t("Take one")}
							<ShortcutHint nombre="Take one from the pile" />
						</ContextMenuItem>
						<ContextMenuItem
							onSelect={() => askNumber(t("Take how many"), 1, (n) => op.takeFromPile(c.id, n))}
						>
							<Icon icon="lucide:move-right" />
							{t("Take several…")}
						</ContextMenuItem>
						<ContextMenuItem
							onSelect={() =>
								askNumber(t("Add how many (negative: remove)"), 1, (n) =>
									perform({ que: "cambiarMonton", monton: c.id, delta: n }),
								)
							}
						>
							<Icon icon="lucide:plus" />
							{t("Add or remove tokens…")}
						</ContextMenuItem>
						<ContextMenuItem onSelect={() => perform({ que: "separar", monton: c.id })}>
							<Icon icon="lucide:layers" />
							{t("Split")}
						</ContextMenuItem>
					</>
				)}
			</ContextMenuSubContent>
		</ContextMenuSub>
	);
}

/**
 * Showing a card only you see (from hand or face down on the battlefield) to
 * everyone —also to spectators— or to one player, and covering it again.
 */
function ShowSubmenu({ c }: { c: CardView }) {
	const { t } = useLang();
	const me = useTable((s) => s.yo);
	// The selector returns the store's object (stable); the filter goes outside: a new
	// array on each read would trigger "Maximum update depth exceeded".
	const players = useTable((s) => s.jugadores);
	if (me === null) return null;
	const others = Object.values(players).filter((j) => j.id !== me);
	return (
		<ContextMenuSub>
			<ContextMenuSubTrigger>
				<Icon icon="lucide:eye" />
				{t("Show…")}
				<ShortcutHint nombre="Show to everyone / stop showing" />
			</ContextMenuSubTrigger>
			<ContextMenuSubContent className="text-xs">
				<ContextMenuItem onSelect={() => op.show(c.id)}>{t("To everyone")}</ContextMenuItem>
				{others.map((j) => (
					<ContextMenuItem key={j.id} onSelect={() => op.show(c.id, j.id)}>
						<span className="size-2.5 rounded-full" style={{ background: j.color }} />
						{j.nombre}
					</ContextMenuItem>
				))}
				<ContextMenuSeparator />
				<ContextMenuItem onSelect={() => op.stopShowing(c.id)}>
					<Icon icon="lucide:eye-off" />
					{t("Stop showing")}
				</ContextMenuItem>
			</ContextMenuSubContent>
		</ContextMenuSub>
	);
}

function HandCardItems({ c }: { c: CardView }) {
	const { t } = useLang();
	return (
		<>
			<ShowSubmenu c={c} />
			<ContextMenuItem onSelect={() => op.putOnStack(c.id)}>
				<Icon icon="lucide:sparkles" />
				{t("Cast (to the stack)")}
			</ContextMenuItem>
			<ContextMenuItem onSelect={() => op.turnFaceDown(c.id)}>
				<Icon icon="lucide:eye-off" />
				{t("Play face down")}
				<ShortcutHint nombre="Face down" />
			</ContextMenuItem>
			<ContextMenuItem onSelect={() => op.abilityOnStack(c.id)}>
				<Icon icon="lucide:sparkles" />
				{t("Put ability on the stack…")}
			</ContextMenuItem>
		</>
	);
}

const RESOLVE_OPTIONS: { como: ResolveMode; nombre: string }[] = [
	{ como: "permanente", nombre: markForTranslation("To battlefield") },
	{ como: "hechizo", nombre: markForTranslation("To graveyard") },
	{ como: "mitadAventura", nombre: markForTranslation("To exile (adventure)") },
	{ como: "mitadOmen", nombre: markForTranslation("Shuffle it in (omen)") },
];

function StackCardItems({ c }: { c: CardView }) {
	const { t } = useLang();
	return (
		<>
			<ContextMenuItem onSelect={() => perform({ que: "resolver", carta: c.id, como: "auto" })}>
				<Icon icon="lucide:undo-2" />
				{t("Resolve")}
			</ContextMenuItem>
			{!c.habilidad && (
				<ContextMenuSub>
					<ContextMenuSubTrigger>{t("Resolve differently")}</ContextMenuSubTrigger>
					<ContextMenuSubContent className="text-xs">
						{RESOLVE_OPTIONS.map((r) => (
							<ContextMenuItem
								key={r.como}
								onSelect={() => perform({ que: "resolver", carta: c.id, como: r.como })}
							>
								{t(r.nombre)}
							</ContextMenuItem>
						))}
					</ContextMenuSubContent>
				</ContextMenuSub>
			)}
		</>
	);
}

function CommandZoneItems({ c }: { c: CardView }) {
	const { t } = useLang();
	const me = useTable((s) => s.yo ?? 0);
	const castCount = useTable((s) => s.jugadores[c.dueno]?.lanzamientos[c.id] ?? 0);
	const noCost = useTable((s) => s.jugadores[c.dueno]?.sinCosteExtra.includes(c.id) ?? false);
	const tax = noCost ? 0 : castCount * 2;
	return (
		<>
			<ContextMenuItem onSelect={() => moveCards([c.id], sharedDestination("pila"), "lanzar")}>
				<Icon icon="game-icons:crown" />
				{t("Cast (counts for tax)")}
			</ContextMenuItem>
			<ContextMenuItem
				onSelect={() => moveCards([c.id], destination("campo", positions.arriba, me), "poner")}
			>
				<Icon icon="game-icons:crown" />
				{t("Put it onto the battlefield (doesn't count)")}
			</ContextMenuItem>
			<ContextMenuSeparator />
			<div className="px-2 py-1 text-[11px] text-muted-foreground">
				{t("Times cast: {n} · tax {coste}", { n: castCount, coste: tax })}
			</div>
			<ContextMenuItem
				onSelect={() => perform({ que: "lanzamientos", comandante: c.id, delta: 1 })}
			>
				<Icon icon="lucide:plus" />
				{t("One more time")}
			</ContextMenuItem>
			<ContextMenuItem
				disabled={castCount === 0}
				onSelect={() => perform({ que: "lanzamientos", comandante: c.id, delta: -1 })}
			>
				<Icon icon="lucide:minus" />
				{t("One less time")}
			</ContextMenuItem>
			<ContextMenuItem
				onSelect={() => perform({ que: "sinCosteExtra", comandante: c.id, si: !noCost })}
			>
				{noCost ? "✓ " : ""}
				{t("No extra cost")}
			</ContextMenuItem>
		</>
	);
}

function OtherZoneItems({ c }: { c: CardView }) {
	const { t } = useLang();
	const zone = c.zona.tipo === "de" ? c.zona.zona : null;
	const player = c.zona.tipo === "de" ? c.zona.jugador : null;
	const name =
		zone === "cementerio"
			? t("Graveyard")
			: zone === "exilio"
				? t("Exile")
				: zone === "banquillo"
					? t("Sideboard")
					: "";
	return (
		<>
			<ContextMenuItem onSelect={() => op.putOnStack(c.id)}>
				<Icon icon="lucide:sparkles" />
				{t("Cast (to the stack)")}
			</ContextMenuItem>
			{zone !== null && player !== null && (
				<ContextMenuItem
					onSelect={() => useScreen.getState().abrir({ tipo: "zona", jugador: player, zona: zone })}
				>
					<Icon icon="lucide:grid-3x3" />
					{t("See all cards ({zona})", { zona: name })}
				</ContextMenuItem>
			)}
		</>
	);
}

/** "Move to…": all the zones, with Playgroup's keys. */
function MoveToSubmenu({ c }: { c: CardView }) {
	const { t } = useLang();
	const me = useTable((s) => s.yo ?? 0);
	const ids = () => actionTargets(c.id);
	const zone = c.zona.tipo === "de" ? c.zona.zona : null;
	return (
		<>
			{zone !== "mano" && (
				<ContextMenuItem onSelect={() => op.moveToZone(c.id, "mano")}>
					<Icon icon="lucide:hand" />
					{t("To hand")}
					<ShortcutHint nombre="To hand" />
				</ContextMenuItem>
			)}
			{zone !== "campo" && (
				<ContextMenuItem
					onSelect={() => moveCards(ids(), destination("campo", positions.arriba, me))}
				>
					<Icon icon="lucide:arrow-up-to-line" />
					{t("To battlefield")}
				</ContextMenuItem>
			)}
			{zone !== "cementerio" && (
				<ContextMenuItem onSelect={() => op.moveToZone(c.id, "cementerio")}>
					<Icon icon="game-icons:tombstone" />
					{t("To graveyard")}
					<ShortcutHint nombre="To graveyard" />
				</ContextMenuItem>
			)}
			{zone !== "exilio" && (
				<ContextMenuItem onSelect={() => op.moveToZone(c.id, "exilio")}>
					<Icon icon="lucide:trash-2" />
					{t("To exile")}
					<ShortcutHint nombre="To exile" />
				</ContextMenuItem>
			)}
			<ContextMenuSub>
				<ContextMenuSubTrigger>
					<Icon icon="lucide:move-right" />
					{t("Move to…")}
				</ContextMenuSubTrigger>
				<ContextMenuSubContent className="w-60 text-xs">
					<ContextMenuItem onSelect={() => op.exileFaceDown(c.id)}>
						<Icon icon="lucide:eye-off" />
						{t("To exile face down")}
						<ShortcutHint nombre="To exile face down" />
					</ContextMenuItem>
					<ContextMenuItem onSelect={() => op.moveToZone(c.id, "biblioteca", positions.arriba)}>
						<Icon icon="lucide:arrow-up-to-line" />
						{t("Top of library")}
					</ContextMenuItem>
					<ContextMenuItem onSelect={() => op.moveToZone(c.id, "biblioteca", positions.abajo)}>
						<Icon icon="lucide:arrow-down-to-line" />
						{t("Bottom of library")}
						<ShortcutHint nombre="Bottom of library" />
					</ContextMenuItem>
					<ContextMenuItem onSelect={() => op.moveToPosition(c.id)}>
						<Icon icon="lucide:hash" />
						{t("Into library at position…")}
					</ContextMenuItem>
					<ContextMenuItem onSelect={() => op.shuffleIn(c.id)}>
						<Icon icon="lucide:shuffle" />
						{t("Shuffle into library")}
						<ShortcutHint nombre="Shuffle into library" />
					</ContextMenuItem>
					<ContextMenuItem onSelect={() => op.moveToZone(c.id, "mando")}>
						<Icon icon="game-icons:crown" />
						{t("To command zone")}
					</ContextMenuItem>
					<ContextMenuItem onSelect={() => op.putOnStack(c.id)}>
						<Icon icon="lucide:link-2" />
						{t("To stack")}
					</ContextMenuItem>
				</ContextMenuSubContent>
			</ContextMenuSub>
		</>
	);
}

export type { CardId as IdCarta };
