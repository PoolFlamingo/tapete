import { createContext, type ReactNode, useContext, useRef, useState } from "react";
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
import { useFormFactor } from "@/lib/form-factor";
import { useLongPress } from "@/lib/long-press";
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
import { COMBAT_MARKS } from "../combat-names";
import { counterName, withTemporary } from "../counters";
import { DiveItem } from "../diving-ui";
import { fightingGhosts, seatName } from "../ghosts/logic";
import { EffectsOfItem, EffectsSubmenu, ExileUntilItem, SpellEffectItems } from "../linked/menu";
import { hasLoyalty } from "../loyalty/logic";
import { LoyaltyItems } from "../loyalty/menu";
import { changeLoyalty } from "../loyalty/operations";
import { ghostName } from "../mobile/life-logic";
import * as op from "../operations";
import { pileSize } from "../piles";
import { othersBattlefield } from "../privacy";
import { ptOf } from "../pt";
import { askNumber, useScreen } from "../screen";
import { prettyKey, shortcutKeyFor } from "../shortcuts";
import { CardMenuNotes } from "../table-notes";
import { actingSeat } from "../turn-control-logic";
import { RadialMenu, type RingAction } from "./radial-menu";
import { CardSelectItems } from "./select-menu";

function ShortcutHint({ name }: { name: string }) {
	const keyName = shortcutKeyFor("card", name);
	return keyName ? <ContextMenuShortcut>{keyName}</ContextMenuShortcut> : null;
}

type OpenMenu = (card: HTMLElement | null, x: number, y: number) => void;
const OpenMenuContext = createContext<OpenMenu>(() => {});

/**
 * Opens the whole menu of the card it is called from, for the buttons painted on it («⋯»). With a
 * finger, on my battlefield cards Radix is off (the long press is the ring's): a `contextmenu` sent
 * by hand would be ignored.
 */
export const useOpenCardMenu = () => useContext(OpenMenuContext);

/**
 * **A card's right-click menu** (`capturas/pablo/12–13`). It changes by zone:
 * battlefield, hand, stack, command, graveyard and exile. It acts on the
 * selection if the card is in it.
 */
export function CardMenu({ c, children }: { c: CardView; children: ReactNode }) {
	const { t } = useLang();
	const zone = c.zone.type === "owned" ? c.zone.zone : c.zone.zone;
	const { touch } = useFormFactor();
	const [ring, setRing] = useState<{ x: number; y: number } | null>(null);
	// Asking for the whole menu from the ring's "⋯": until it has opened, Radix's own long press
	// stays off, so that it does not open together with the ring.
	const [full, setFull] = useState(false);
	const pressed = useRef<{ el: HTMLElement; pointerId: number } | null>(null);
	const open = (isOpen: boolean) => {
		if (!isOpen) {
			setFull(false);
			return;
		}
		const m = useTable.getState();
		if (!m.selection.includes(c.id)) m.select([c.id]);
	};
	// The menu opens as a sheet (`index.css`): the long press Radix would do, done by hand once it
	// is listening again.
	const openFull: OpenMenu = (card, x, y) => {
		setFull(true);
		requestAnimationFrame(() =>
			card?.dispatchEvent(
				new MouseEvent("contextmenu", {
					bubbles: true,
					cancelable: true,
					clientX: x,
					clientY: y,
				}),
			),
		);
	};
	const viewOnly = useNet((s) => s.role === "spectator");
	// On someone else's (protected) battlefield you only look or take control.
	const isOthers = useTable((s) => othersBattlefield(s, c));
	// While I control someone's turn, on their board I play as them (their hand included).
	const me = useTable(actingSeat);
	// With a finger, a long press on my battlefield card opens the ring (the first level of the menu).
	const ringable = touch && zone === "battlefield" && !isOthers;
	const press = useLongPress((x, y) => {
		if (!ringable) return;
		const m = useTable.getState();
		if (!m.selection.includes(c.id)) m.select([c.id]);
		// The press is no longer a drag: whoever was following the finger lets go.
		const p = pressed.current;
		p?.el.dispatchEvent(
			new PointerEvent("pointercancel", {
				bubbles: true,
				pointerId: p.pointerId,
				pointerType: "touch",
			}),
		);
		setRing({ x, y });
	});
	if (viewOnly) return <>{children}</>;
	const ringActions: RingAction[] = [
		{
			id: "tap",
			icon: "lucide:rotate-cw",
			label: c.tapped ? t("Untap") : t("Tap"),
			run: () => op.tap(c.id),
		},
		// A planeswalker's are its loyalty.
		...(hasLoyalty(c)
			? [
					{
						id: "plus",
						icon: "ph:shield-plus",
						label: t("Raise loyalty"),
						run: () => void changeLoyalty(c.id, 1),
					},
					{
						id: "minus",
						icon: "lucide:shield-minus",
						label: t("Lower loyalty"),
						run: () => void changeLoyalty(c.id, -1),
					},
				]
			: [
					{
						id: "plus",
						icon: "lucide:plus",
						label: t("Add +1/+1"),
						run: () => op.plusOne(c.id, 1),
					},
					{
						id: "minus",
						icon: "lucide:minus",
						label: t("Remove +1/+1"),
						run: () => op.plusOne(c.id, -1),
					},
				]),
		{
			id: "graveyard",
			icon: "game-icons:tombstone",
			label: t("To graveyard"),
			run: () => op.moveToZone(c.id, "graveyard"),
		},
		{
			id: "more",
			icon: "lucide:ellipsis",
			label: t("More"),
			run: () => openFull(pressed.current?.el ?? null, ring?.x ?? 0, ring?.y ?? 0),
		},
	];
	const triggerProps = ringable
		? {
				...press,
				onPointerDown: (e: React.PointerEvent<HTMLElement>) => {
					pressed.current = { el: e.currentTarget, pointerId: e.pointerId };
					press.onPointerDown(e);
				},
			}
		: {};
	return (
		<OpenMenuContext.Provider value={openFull}>
			<ContextMenu onOpenChange={open}>
				<ContextMenuTrigger asChild disabled={ringable && !full} {...triggerProps}>
					{children}
				</ContextMenuTrigger>
				<ContextualContent className="w-64 text-xs">
					<ContextMenuItem onSelect={() => op.inspect(c.id)} disabled={!c.origin}>
						<Icon icon="lucide:eye" />
						{t("Inspect")}
						<ShortcutHint name="Inspect" />
					</ContextMenuItem>
					<ContextMenuSeparator />
					{isOthers && (
						<>
							<ControlSubmenu c={c} />
							<ExileUntilItem c={c} />
							{(c.linked?.length ?? 0) + (c.given?.length ?? 0) > 0 && <EffectsOfItem c={c} />}
						</>
					)}
					{(zone === "stack" || zone === "graveyard") && c.owner === me && (
						<SpellEffectItems c={c} />
					)}
					{zone === "battlefield" && !isOthers && <BattlefieldItems c={c} />}
					{/* A card from someone else's hand (because they showed it to you or you looked) is not
					    played or shown for them: it is only read or moved (a chosen discard, Duress). */}
					{zone === "hand" && c.owner === me && <HandCardItems c={c} />}
					{zone === "stack" && <StackCardItems c={c} />}
					{zone === "command" && <CommandZoneItems c={c} />}
					{(zone === "graveyard" || zone === "exile") && <OtherZoneItems c={c} />}
					{zone === "battlefield" && (
						<>
							<ContextMenuSeparator />
							<CardMenuNotes card={c.id} />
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
			{ring && <RadialMenu at={ring} actions={ringActions} onClose={() => setRing(null)} />}
		</OpenMenuContext.Provider>
	);
}

function BattlefieldItems({ c }: { c: CardView }) {
	const { t } = useLang();
	const several = useTable((s) => s.selection.length > 1 && s.selection.includes(c.id));
	const faces = c.origin?.faces.length ?? 1;
	const attackingPile = useTable((s) => pileSize(s, c) > 1) && ptOf(c) !== null;
	return (
		<>
			<LoyaltyItems c={c} />
			<ContextMenuItem onSelect={() => op.tap(c.id)}>
				<Icon icon="lucide:rotate-cw" />
				{c.tapped ? t("Untap") : t("Tap")}
				<ShortcutHint name="Tap / untap" />
			</ContextMenuItem>
			<ContextMenuItem onSelect={() => op.turnFaceDown(c.id)}>
				{c.faceDown ? <Icon icon="lucide:eye" /> : <Icon icon="lucide:eye-off" />}
				{c.faceDown ? t("Face up") : t("Face down")}
				<ShortcutHint name="Face down" />
			</ContextMenuItem>
			{faces > 1 && (
				<ContextMenuItem onSelect={() => op.transform(c.id)}>
					<Icon icon="lucide:flip-horizontal-2" />
					{t("Transform")}
					<ShortcutHint name="Transform" />
				</ContextMenuItem>
			)}
			<ControlSubmenu c={c} />
			{c.faceDown && c.controller === useTable.getState().me && <ShowSubmenu c={c} />}
			<CountersSubmenu c={c} />
			<EffectsSubmenu c={c} />
			<ContextMenuItem
				onSelect={() => useScreen.getState().open({ kind: "pt", cards: actionTargets(c.id) })}
			>
				<Icon icon="game-icons:crossed-swords" />
				{t("Power and toughness…")}
				<ShortcutHint name="Power and toughness" />
			</ContextMenuItem>
			<ContextMenuItem onSelect={() => useScreen.getState().open({ kind: "label", card: c.id })}>
				<Icon icon="lucide:tag" />
				{t("Label…")}
			</ContextMenuItem>
			<ContextMenuSeparator />
			{c.attachedTo !== null ? (
				<ContextMenuItem onSelect={() => op.detach(c.id)}>
					<Icon icon="lucide:link-2-off" />
					{t("Unattach")}
				</ContextMenuItem>
			) : (
				<ContextMenuItem onSelect={() => op.startAttaching(c.id)}>
					<Icon icon="lucide:paperclip" />
					{t("Attach to…")}
					<ShortcutHint name="Attach to…" />
				</ContextMenuItem>
			)}
			{several || attackingPile ? (
				<MultiArrowSubmenu c={c} several={several} pile={attackingPile} />
			) : (
				<ContextMenuItem onSelect={() => op.arrow(c.id, "attack")}>
					<Icon icon="game-icons:on-target" />
					{t("Attack / target")}
					<ShortcutHint name="Attack / target" />
				</ContextMenuItem>
			)}
			<BlockItem c={c} several={several} />
			<DiveItem c={c} />
			<ContextMenuItem onSelect={() => op.abilityOnStack(c.id)}>
				<Icon icon="lucide:sparkles" />
				{t("Put ability on the stack…")}
			</ContextMenuItem>
			<ContextMenuItem onSelect={() => op.phaseOut(c.id)}>
				<Icon icon="game-icons:ghost" />
				{c.phasedOut ? t("Phase in") : t("Phase out")}
			</ContextMenuItem>
			<ContextMenuItem onSelect={() => op.doesNotUntap(c.id)}>
				<Icon icon="lucide:ban" />
				{c.doesNotUntap ? t("Untaps normally") : t("Doesn't untap")}
			</ContextMenuItem>
			<ContextMenuItem onSelect={() => op.copyToken(c.id)}>
				<Icon icon="lucide:copy" />
				{t("Create a token copy")}
			</ContextMenuItem>
			<HighlightSubmenu c={c} />
			<CardSelectItems c={c} several={several} />
			<PileSubmenu c={c} several={several} />
		</>
	);
}

/**
 * The combat marks that are not keywords (`Can't block`, `Deals damage by toughness`…) and the
 * keywords with a number or a type (a small dialog), as keyword counters: only with the combat
 * assistance, which is what reads them.
 */
function CombatMarkItems({ c, temporary }: { c: CardView; temporary: boolean }) {
	const { t } = useLang();
	const combat = useTable((s) => s.variants?.combat === true);
	if (!combat) return null;
	return (
		<>
			<ContextMenuSeparator />
			{COMBAT_MARKS.map((p) => {
				const kind = withTemporary(p.kind, temporary);
				return (
					<ContextMenuItem
						key={kind}
						onSelect={() =>
							perform({
								type: "keywordCounter",
								cards: actionTargets(c.id),
								keyword: kind,
								value: !c.keywords.includes(kind),
							})
						}
					>
						{c.keywords.includes(kind) ? "✓ " : ""}
						{t(p.name)}
					</ContextMenuItem>
				);
			})}
			<ContextMenuItem
				onSelect={() =>
					useScreen.getState().open({ kind: "combatMark", cards: actionTargets(c.id), temporary })
				}
			>
				<Icon icon="lucide:plus" />
				{t("Toxic, protection, landwalk…")}
			</ContextMenuItem>
		</>
	);
}

/**
 * «Block…» (the combat assistance): with someone else's creatures attacking, my creature (or
 * all the chosen ones) blocks the attacker that gets clicked next, on its board, its
 * thumbnail or its row in the combat panel.
 */
function BlockItem({ c, several }: { c: CardView; several: boolean }) {
	const { t } = useLang();
	const attacked = useTable(
		(s) =>
			s.variants?.combat === true &&
			c.controller === s.me &&
			(s.general?.arrows ?? []).some(
				(f) =>
					f.kind === "attack" &&
					f.from.type === "card" &&
					s.cards[f.from.id]?.controller !== c.controller,
			),
	);
	if (!attacked) return null;
	return (
		<ContextMenuItem onSelect={() => op.arrow(c.id, "block", several)}>
			<Icon icon="game-icons:shield" />
			{several ? t("Block (all selected)…") : t("Block…")}
		</ContextMenuItem>
	);
}

/**
 * "Attack / target" with several chosen or on a pile: only the clicked card (or its whole pile) or
 * all together against the same target (an arrow from each), or the pile split between targets.
 */
function MultiArrowSubmenu({ c, several, pile }: { c: CardView; several: boolean; pile: boolean }) {
	const { t } = useLang();
	return (
		<ContextMenuSub>
			<ContextMenuSubTrigger>
				<Icon icon="game-icons:on-target" />
				{t("Attack / target")}
			</ContextMenuSubTrigger>
			<ContextMenuSubContent className="w-64 text-xs">
				<ContextMenuItem onSelect={() => op.arrow(c.id, "attack")}>
					<Icon icon="game-icons:on-target" />
					{pile ? t("The whole pile at one target") : t("Only this one")}
					<ShortcutHint name="Attack / target" />
				</ContextMenuItem>
				{several && (
					<ContextMenuItem onSelect={() => op.arrow(c.id, "attack", true)}>
						<Icon icon="game-icons:crossed-swords" />
						{t("Together (all selected)")}
					</ContextMenuItem>
				)}
				{pile && (
					<ContextMenuItem
						onSelect={() => useScreen.getState().open({ kind: "pileAttack", pile: c.id })}
					>
						<Icon icon="ph:arrows-split" />
						{t("Split between targets…")}
					</ContextMenuItem>
				)}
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
	const me = useTable(actingSeat);
	const players = useTable((s) => s.players);
	const general = useTable((s) => s.general);
	if (me === null) return null;
	if (c.controller !== me) {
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
				<ContextMenuItem
					onSelect={() => useScreen.getState().open({ kind: "tokens", to: c.controller })}
				>
					<Icon icon="lucide:square-stack" />
					<span className="min-w-0 truncate">
						{t("Create token for {who}…", { who: seatName({ players, general }, c.controller, t) })}
					</span>
				</ContextMenuItem>
			</>
		);
	}
	const others = Object.values(players).filter((j) => j.id !== me && j.eliminated === null);
	const targets = [
		...others.map((j) => ({ id: j.id, name: j.name, color: j.color })),
		...fightingGhosts(general).map((f) => ({
			id: f.board.seat,
			name: ghostName(t, f.other, general?.extraGhosts.length ?? 0),
			color: null,
		})),
	];
	return (
		<ContextMenuSub>
			<ContextMenuSubTrigger disabled={targets.length === 0}>
				<Icon icon="lucide:gift" />
				{t("Give control to…")}
			</ContextMenuSubTrigger>
			<ContextMenuSubContent className="text-xs">
				{targets.map((j) => (
					<ContextMenuItem key={j.id} onSelect={() => op.giveControl(actionTargets(c.id), j.id)}>
						{j.color === null ? (
							<Icon icon="game-icons:ghost" />
						) : (
							<span className="size-2.5 rounded-full" style={{ background: j.color }} />
						)}
						{j.name}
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
					<ShortcutHint name="Add +1/+1" />
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.plusOne(c.id, -1)}>
					<Icon icon="lucide:minus" />
					{t("Remove +1/+1")}
					<ShortcutHint name="Remove +1/+1" />
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() =>
						useScreen.getState().open({ kind: "counter", cards: actionTargets(c.id) })
					}
				>
					<Icon icon="lucide:hash" />
					{t("Add counter…")}
					<ShortcutHint name="Add counter" />
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() =>
						useScreen
							.getState()
							.open({ kind: "counter", cards: actionTargets(c.id), temporal: true })
					}
				>
					<Icon icon="lucide:clock" />
					{t("Add temporary counter…")}
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() => useScreen.getState().open({ kind: "editCounters", card: c.id })}
					disabled={Object.keys(c.counters).length + c.keywords.length === 0}
				>
					<Icon icon="lucide:pencil" />
					{t("Edit counters…")}
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() => perform({ type: "multiplyCounters", card: c.id, by: 2 })}
					disabled={Object.keys(c.counters).length === 0}
				>
					<Icon icon="lucide:layers" />
					{t("Double the counters")}
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() => op.proliferate(actionTargets(c.id), [])}
					disabled={Object.keys(c.counters).length === 0}
				>
					<Icon icon="lucide:circle-plus" />
					{t("Proliferate")}
				</ContextMenuItem>
				<DiveItem c={c} always />
				<ContextMenuSub>
					<ContextMenuSubTrigger>{t("Keyword counters")}</ContextMenuSubTrigger>
					<ContextMenuSubContent className="max-h-80 overflow-y-auto text-xs">
						{KEYWORDS.map((p) => (
							<ContextMenuItem
								key={p.kind}
								onSelect={() =>
									perform({
										type: "keywordCounter",
										cards: actionTargets(c.id),
										keyword: p.kind,
										value: !c.keywords.includes(p.kind),
									})
								}
							>
								{c.keywords.includes(p.kind) ? "✓ " : ""}
								{t(p.name)}
							</ContextMenuItem>
						))}
						<CombatMarkItems c={c} temporary={false} />
						<ContextMenuSeparator />
						<ContextMenuSub>
							<ContextMenuSubTrigger>
								<Icon icon="lucide:clock" />
								{t("Until end of turn")}
							</ContextMenuSubTrigger>
							<ContextMenuSubContent className="max-h-80 overflow-y-auto text-xs">
								{KEYWORDS.map((p) => {
									const temporary = withTemporary(p.kind, true);
									return (
										<ContextMenuItem
											key={temporary}
											onSelect={() =>
												perform({
													type: "keywordCounter",
													cards: actionTargets(c.id),
													keyword: temporary,
													value: !c.keywords.includes(temporary),
												})
											}
										>
											{c.keywords.includes(temporary) ? "✓ " : ""}
											{t(p.name)}
										</ContextMenuItem>
									);
								})}
								<CombatMarkItems c={c} temporary />
							</ContextMenuSubContent>
						</ContextMenuSub>
					</ContextMenuSubContent>
				</ContextMenuSub>
				{Object.keys(c.counters).length > 0 && (
					<>
						<ContextMenuSeparator />
						{Object.keys(c.counters).map((kind) => (
							<ContextMenuItem
								key={kind}
								onSelect={() => perform({ type: "setCounter", card: c.id, kind: kind, value: 0 })}
							>
								<Icon icon="lucide:trash-2" />
								{t("Remove {kind} counters", { kind: counterName(kind, t) })}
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
				<ContextMenuItem
					onSelect={() => op.highlight(c.id, null)}
					disabled={c.highlighted === null}
				>
					<Icon icon="lucide:trash-2" />
					{t("Remove highlight")}
				</ContextMenuItem>
			</ContextMenuSubContent>
		</ContextMenuSub>
	);
}

function PileSubmenu({ c, several }: { c: CardView; several: boolean }) {
	const { t } = useLang();
	// A pile of tokens (`amount`) or of real cards (those under it, even of different colours).
	const size = useTable((s) => pileSize(s, c));
	// Adding or removing by number is for tokens that are all alike: in a mixed pile it would not be
	// said which ones, so there they are taken out first.
	const tokens = c.amount > 1 && size === c.amount;
	// With only one pile chosen there is nothing else to pile up.
	const more = useTable(
		(s) => several && s.selection.some((id) => id !== c.id && s.cards[id]?.groupedUnder !== c.id),
	);
	if (size < 2 && !more) return null;
	return (
		<ContextMenuSub>
			<ContextMenuSubTrigger>
				<Icon icon="lucide:square-stack" />
				{t("Pile")}
			</ContextMenuSubTrigger>
			<ContextMenuSubContent className="w-52 text-xs">
				{more && (
					<ContextMenuItem onSelect={() => op.pileUp(c.id)}>
						<Icon icon="lucide:square-stack" />
						{t("Pile up the selected cards")}
					</ContextMenuItem>
				)}
				{size > 1 && (
					<>
						<ContextMenuItem onSelect={() => op.takeFromPile(c.id)}>
							<Icon icon="lucide:move-right" />
							{t("Take one")}
							<ShortcutHint name="Take one from the pile" />
						</ContextMenuItem>
						<ContextMenuItem
							onSelect={() => askNumber(t("Take how many"), 1, (n) => op.takeFromPile(c.id, n))}
						>
							<Icon icon="lucide:move-right" />
							{t("Take several…")}
						</ContextMenuItem>
						{tokens && (
							<ContextMenuItem
								onSelect={() =>
									askNumber(t("Add how many (negative: remove)"), 1, (n) =>
										perform({ type: "swapPile", pile: c.id, delta: n }),
									)
								}
							>
								<Icon icon="lucide:plus" />
								{t("Add or remove tokens…")}
							</ContextMenuItem>
						)}
						<ContextMenuItem onSelect={() => perform({ type: "detach", pile: c.id })}>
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
	const me = useTable((s) => s.me);
	// The selector returns the store's object (stable); the filter goes outside: a new
	// array on each read would trigger "Maximum update depth exceeded".
	const players = useTable((s) => s.players);
	if (me === null) return null;
	const others = Object.values(players).filter((j) => j.id !== me);
	return (
		<ContextMenuSub>
			<ContextMenuSubTrigger>
				<Icon icon="lucide:eye" />
				{t("Show…")}
				<ShortcutHint name="Show to everyone / stop showing" />
			</ContextMenuSubTrigger>
			<ContextMenuSubContent className="text-xs">
				<ContextMenuItem onSelect={() => op.show(c.id)}>{t("To everyone")}</ContextMenuItem>
				{others.map((j) => (
					<ContextMenuItem key={j.id} onSelect={() => op.show(c.id, j.id)}>
						<span className="size-2.5 rounded-full" style={{ background: j.color }} />
						{j.name}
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
				<ShortcutHint name="Face down" />
			</ContextMenuItem>
			<ContextMenuItem onSelect={() => op.abilityOnStack(c.id)}>
				<Icon icon="lucide:sparkles" />
				{t("Put ability on the stack…")}
			</ContextMenuItem>
		</>
	);
}

const RESOLVE_OPTIONS: { mode: ResolveMode; name: string }[] = [
	{ mode: "permanent", name: markForTranslation("To battlefield") },
	{ mode: "spell", name: markForTranslation("To graveyard") },
	{ mode: "adventureHalf", name: markForTranslation("To exile (adventure)") },
	{ mode: "omenHalf", name: markForTranslation("Shuffle it in (omen)") },
];

function StackCardItems({ c }: { c: CardView }) {
	const { t } = useLang();
	return (
		<>
			<ContextMenuItem onSelect={() => perform({ type: "resolve", card: c.id, how: "auto" })}>
				<Icon icon="lucide:undo-2" />
				{t("Resolve")}
			</ContextMenuItem>
			{!c.ability && (
				<ContextMenuSub>
					<ContextMenuSubTrigger>{t("Resolve differently")}</ContextMenuSubTrigger>
					<ContextMenuSubContent className="text-xs">
						{RESOLVE_OPTIONS.map((r) => (
							<ContextMenuItem
								key={r.mode}
								onSelect={() => perform({ type: "resolve", card: c.id, how: r.mode })}
							>
								{t(r.name)}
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
	// Whoever I play as: myself, or whoever's turn I control on their board.
	const me = useTable((s) => actingSeat(s) ?? 0);
	const castCount = useTable((s) => s.players[c.owner]?.castCount[c.id] ?? 0);
	const noCost = useTable((s) => s.players[c.owner]?.noExtraCost.includes(c.id) ?? false);
	const tax = noCost ? 0 : castCount * 2;
	// With the shared tax, losing any commander is what counts, not casting this one.
	const shared = useTable(
		(s) => s.players[c.owner]?.sharesTax === true && c.origin?.info.isCommander === true,
	);
	return (
		<>
			<ContextMenuItem onSelect={() => moveCards([c.id], sharedDestination("stack"), "cast")}>
				<Icon icon="game-icons:crown" />
				{shared ? t("Cast (to the stack)") : t("Cast (counts for tax)")}
			</ContextMenuItem>
			<ContextMenuItem
				onSelect={() => moveCards([c.id], destination("battlefield", positions.top, me), "put")}
			>
				<Icon icon="game-icons:crown" />
				{shared ? t("To battlefield") : t("Put it onto the battlefield (doesn't count)")}
			</ContextMenuItem>
			<ContextMenuSeparator />
			<div className="px-2 py-1 text-[11px] text-muted-foreground">
				{shared
					? t("Shared tax: {cost} · times lost: {n}", { n: castCount, cost: tax })
					: t("Times cast: {n} · tax {cost}", { n: castCount, cost: tax })}
			</div>
			<ContextMenuItem onSelect={() => perform({ type: "castCount", commander: c.id, delta: 1 })}>
				<Icon icon="lucide:plus" />
				{t("One more time")}
			</ContextMenuItem>
			<ContextMenuItem
				disabled={castCount === 0}
				onSelect={() => perform({ type: "castCount", commander: c.id, delta: -1 })}
			>
				<Icon icon="lucide:minus" />
				{t("One less time")}
			</ContextMenuItem>
			<ContextMenuItem
				onSelect={() => perform({ type: "noExtraCost", commander: c.id, value: !noCost })}
			>
				{noCost ? "✓ " : ""}
				{t("No extra cost")}
			</ContextMenuItem>
		</>
	);
}

function OtherZoneItems({ c }: { c: CardView }) {
	const { t } = useLang();
	const zone = c.zone.type === "owned" ? c.zone.zone : null;
	const player = c.zone.type === "owned" ? c.zone.player : null;
	const name = zone === "graveyard" ? t("Graveyard") : zone === "exile" ? t("Exile") : "";
	return (
		<>
			<ContextMenuItem onSelect={() => op.putOnStack(c.id)}>
				<Icon icon="lucide:sparkles" />
				{t("Cast (to the stack)")}
			</ContextMenuItem>
			{zone !== null && player !== null && (
				<ContextMenuItem
					onSelect={() => useScreen.getState().open({ kind: "zone", player: player, zone: zone })}
				>
					<Icon icon="lucide:grid-3x3" />
					{t("See all cards ({zone})", { zone: name })}
				</ContextMenuItem>
			)}
		</>
	);
}

/** "Move to…": all the zones, with Playgroup's keys. */
function MoveToSubmenu({ c }: { c: CardView }) {
	const { t } = useLang();
	// Whoever I play as: myself, or whoever's turn I control on their board.
	const me = useTable((s) => actingSeat(s) ?? 0);
	const ids = () => actionTargets(c.id);
	const zone = c.zone.type === "owned" ? c.zone.zone : null;
	return (
		<>
			{zone !== "hand" && (
				<ContextMenuItem onSelect={() => op.moveToZone(c.id, "hand")}>
					<Icon icon="lucide:hand" />
					{t("To hand")}
					<ShortcutHint name="To hand" />
				</ContextMenuItem>
			)}
			{zone !== "battlefield" && (
				<ContextMenuItem
					onSelect={() => moveCards(ids(), destination("battlefield", positions.top, me))}
				>
					<Icon icon="lucide:arrow-up-to-line" />
					{t("To battlefield")}
				</ContextMenuItem>
			)}
			{zone !== "graveyard" && (
				<ContextMenuItem onSelect={() => op.moveToZone(c.id, "graveyard")}>
					<Icon icon="game-icons:tombstone" />
					{t("To graveyard")}
					<ShortcutHint name="To graveyard" />
				</ContextMenuItem>
			)}
			{zone !== "exile" && (
				<ContextMenuItem onSelect={() => op.moveToZone(c.id, "exile")}>
					<Icon icon="lucide:trash-2" />
					{t("To exile")}
					<ShortcutHint name="To exile" />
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
						<ShortcutHint name="To exile face down" />
					</ContextMenuItem>
					<ContextMenuItem onSelect={() => op.moveToZone(c.id, "library", positions.top)}>
						<Icon icon="lucide:arrow-up-to-line" />
						{t("Top of library")}
					</ContextMenuItem>
					<ContextMenuItem onSelect={() => op.moveToZone(c.id, "library", positions.bottom)}>
						<Icon icon="lucide:arrow-down-to-line" />
						{t("Bottom of library")}
						<ShortcutHint name="Bottom of library" />
					</ContextMenuItem>
					<ContextMenuItem onSelect={() => op.moveToPosition(c.id)}>
						<Icon icon="lucide:hash" />
						{t("Into library at position…")}
					</ContextMenuItem>
					<ContextMenuItem onSelect={() => op.shuffleIn(c.id)}>
						<Icon icon="lucide:shuffle" />
						{t("Shuffle into library")}
						<ShortcutHint name="Shuffle into library" />
					</ContextMenuItem>
					{op.fitsInCommand(c.id) && (
						<ContextMenuItem onSelect={() => op.moveToZone(c.id, "command")}>
							<Icon icon="game-icons:crown" />
							{t("To command zone")}
						</ContextMenuItem>
					)}
					<ContextMenuItem onSelect={() => op.putOnStack(c.id)}>
						<Icon icon="lucide:link-2" />
						{t("To stack")}
					</ContextMenuItem>
				</ContextMenuSubContent>
			</ContextMenuSub>
		</>
	);
}
