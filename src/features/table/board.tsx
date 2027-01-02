import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { PlayerId } from "@/bindings/PlayerId";
import type { Playmat as SavedPlaymat } from "@/bindings/Playmat";
import type { Pos } from "@/bindings/Pos";
import type { Zone } from "@/bindings/Zone";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { useFormFactor } from "@/lib/form-factor";
import { artUrl, tableUrl } from "@/lib/image-url";
import { call } from "@/lib/ipc";
import { createDetector, PRESS_MS, PRESS_TOLERANCE } from "@/lib/long-press";
import { cn } from "@/lib/utils";
import { DROP_MS, dropStillHolds, type Origin, originOf, useLive } from "@/stores/live-store";
import { useNet } from "@/stores/net-store";
import { boardOf, cardsIn, countIn, NONE, useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { destination, moveCards, perform, place, positions, sharedZone, zoneOf } from "./actions";
import { Arrows } from "./arrows";
import {
	type BoardLayout,
	cardToPx,
	fan,
	layoutBoard,
	posToPx,
	pxToPos,
	type Rect,
	type ScreenZone,
} from "./board-layout";
import { CardImage, GenericCardBack, visibleFace } from "./card-image";
import { useCardPlane } from "./card-plane";
import { COLORS } from "./colors";
import { Departures } from "./departures";
import { CARD_EDGE, GLINT_STYLE, handVars, LIFTED_STYLE, PRESETS_3D, useLift } from "./depth";
import { dropDestination, exceedsThreshold } from "./drag";
import { hasHover, useEnlarge } from "./enlarge";
import { GRAIN, hasCloth, matBackground, validMat } from "./factory-mats";
import { battlefieldSpots, cardItHangsFrom, followers, withOthersCards } from "./field-spots";
import { markDragged } from "./flip";
import { useNoAnimations } from "./fps";
import {
	type BattlefieldView,
	clampView,
	createDoubleTap,
	FULL_VIEW,
	isFullView,
	type ScreenPoint,
	transformBetween,
	twoFingerView,
	withView,
} from "./gestures";
import { GhostLifePanel } from "./ghost-life";
import { withGhostSide } from "./ghosts/band";
import { GhostSideLayer, useGhostsOnBoard } from "./ghosts/ghost-side";
import { FIRST_GHOST_SEAT } from "./ghosts/logic";
import { dropInHand, slotAt, sortHand, useHandOrder } from "./hand-order";
import { HandSortMenu } from "./hand-sort-menu";
import { useLibraryEffects } from "./library-effects";
import { revealedTopCard } from "./library-top";
import * as vivo from "./live/emit";
import { LiveGhosts } from "./live/ghosts";
import { BattlefieldMenu, LibraryMenu, OtherHandMenu, ZoneMenu } from "./menus/zone-menus";
import * as op from "./operations";
import { isPaused } from "./pause-logic";
import { withTheirPile } from "./piles";
import { PlaymatPicture, PlaymatVeil } from "./playmat-layers";
import { WHOLE } from "./playmat-look";
import { handHiddenByTurn, othersBattlefield, shownToEveryone } from "./privacy";
import { useScreen } from "./screen";
import { keyOf, shortcutFor } from "./shortcuts";
import { cardImageWidth, HAND_3D, type PressHandler, TableCardView } from "./table-card";
import { useMobileTable } from "./table-format";
import { LooseNotes } from "./table-notes";
import {
	attackGhost,
	attackGhostAt,
	attackPlayer,
	attackTargetAt,
	blockTargetAt,
	blockWith,
	chooseCard,
	ghostDefending,
} from "./targeting";
import { actingSeat } from "./turn-control-logic";
import { ZONE_ICONS, ZONE_NAME_MIN_WIDTH, ZONE_SLOT } from "./zone-icons";

/** How long a card is held with the mouse to open its menu (if enabled), in ms. */
const LONG_CLICK_MS = 500;
/** The zones that open with a double click (or double tap). */
const OPENABLE_ZONES: Zone[] = ["graveyard", "exile", "command"];
/** No known cards in a hidden zone (a stable reference for the store). */
const NO_VISIBLE: [number, CardId][] = [];

/**
 * **The player's board** (`capturas/pablo/00.jpg`): the playmat in the
 * background, the free battlefield, the hand in a fan below and the zones on
 * the right. It also handles dragging (its own pointer events: the table is
 * free positioning with animation between zones, not sorted lists), the
 * selection box and the keyboard shortcuts.
 *
 * **With a finger** (mobile plan, M3.9): one gesture per element. On a card,
 * moving more than 8 px drags it, holding it still for 500 ms opens its menu,
 * a tap reads it enlarged and two taps are the double click. On an empty spot of
 * the battlefield, one finger draws the box. Two fingers move the battlefield
 * and zoom it (`gestures.ts`): while moving only the battlefield layer is
 * transformed and on release everything is repositioned with the new zoom.
 */
export function Board({ deckId }: { deckId: string | null }) {
	const { t } = useLang();
	const stage = useRef<HTMLDivElement>(null);
	const [size, setSize] = useState({ w: 0, h: 0 });
	const me = useTable(boardOf);
	const sizePercent = useUi((s) => s.table.cardSize);
	const playmat = useTable((s) => s.players[me]?.playmat ?? null);
	const mode = useScreen((s) => s.mode);
	const { touch: isTouch, horizontal } = useFormFactor();
	const mobile = useMobileTable();
	const barHidden = useUi((s) => s.table.barHidden);
	const ghosts = useGhostsOnBoard();
	const seatBar = useScreen((s) => (mobile ? s.seatBarWidth : 0));
	const [selectionBox, setSelectionBox] = useState<Rect | null>(null);
	// The battlefield's zoom and pan (only with two fingers), and whether a gesture is in progress.
	const [view, setView] = useState<BattlefieldView>(FULL_VIEW);
	const [liveGesture, setLiveGesture] = useState(false);
	const battlefieldLayer = useRef<HTMLDivElement>(null);
	// The fingers touching now (by pointer id) and what cancels a single-finger gesture.
	const fingers = useRef(new Map<number, ScreenPoint>());
	const cancelGesture = useRef<(() => void) | null>(null);
	const doubleTap = useRef(createDoubleTap());

	// Measured before the first paint: without it, the first frame lays out the cards
	// on a 0×0 board and they all slide in from the corner.
	useLayoutEffect(() => {
		const el = stage.current;
		if (!el) return;
		const r = el.getBoundingClientRect();
		setSize({ w: r.width, h: r.height });
		let still = 0;
		const ro = new ResizeObserver(([e]) => {
			const p = useScreen.getState();
			if (!p.resizing) p.setResizing(true);
			window.clearTimeout(still);
			still = window.setTimeout(() => useScreen.getState().setResizing(false), 200);
			setSize({ w: e.contentRect.width, h: e.contentRect.height });
		});
		ro.observe(el);
		return () => {
			ro.disconnect();
			window.clearTimeout(still);
		};
	}, []);

	const base = useMemo(
		() =>
			withGhostSide(layoutBoard(size.w, size.h, sizePercent, mobile, seatBar), ghosts, {
				mobile,
				horizontal,
				// Under the table bar, or the tab that brings it back.
				top: barHidden ? 18 : mobile ? 48 : isTouch ? 70 : 52,
			}),
		[size.w, size.h, sizePercent, mobile, seatBar, ghosts, horizontal, barHidden, isTouch],
	);
	const side = base.ghosts?.rect;
	const ghostSideEnd = mobile && horizontal && side ? side.x + side.w : 0;
	useEffect(() => {
		useScreen.getState().setGhostSideEnd(ghostSideEnd);
		return () => useScreen.getState().setGhostSideEnd(0);
	}, [ghostSideEnd]);
	const handHeight = base.hand.h;
	const fieldHeight = base.battlefield.h;
	useEffect(
		() => useScreen.getState().setBoardRoom(handHeight, fieldHeight),
		[handHeight, fieldHeight],
	);
	// What to tap goes in the ghosts' life line, which leaves the names of their cards in sight; with
	// a finger its buttons are taller than that line, and it goes under their side.
	const hintTop = !side || ghostSideEnd > 0 ? 56 : isTouch ? side.y + side.h + 8 : side.y;
	// With zoom, `battlefield` is the enlarged battlefield and `visible` what is seen (`gestures.ts`).
	const layout = useMemo(() => withView(base, view), [base, view]);
	const layoutRef = useRef(layout);
	layoutRef.current = layout;
	const baseRef = useRef(base);
	baseRef.current = base;
	const viewRef = useRef(view);
	viewRef.current = view;

	// Another board, another battlefield: show all of it again. And if its size changes, leave no gaps.
	useEffect(() => setView(FULL_VIEW), [me]);
	useEffect(() => {
		setView((v) => (isFullView(v) ? v : clampView(v, base.battlefield.w, base.battlefield.h)));
	}, [base.battlefield.w, base.battlefield.h]);
	// The new view is already painted: remove the gesture's temporary transform.
	useLayoutEffect(() => {
		if (battlefieldLayer.current) battlefieldLayer.current.style.transform = "";
	}, [view]);

	/** The pointer's point relative to the board. */
	const point = useCallback((e: { clientX: number; clientY: number }) => {
		const r = stage.current?.getBoundingClientRect();
		return { x: e.clientX - (r?.left ?? 0), y: e.clientY - (r?.top ?? 0) };
	}, []);

	// ── Two fingers: move and zoom the battlefield ──
	useEffect(() => {
		const el = stage.current;
		if (!el) return;
		let gesture: {
			view: BattlefieldView;
			ids: [number, number];
			a: ScreenPoint;
			b: ScreenPoint;
			next: BattlefieldView;
		} | null = null;
		const onDown = (e: PointerEvent) => {
			if (e.pointerType !== "touch") return;
			const r = el.getBoundingClientRect();
			fingers.current.set(e.pointerId, { x: e.clientX - r.left, y: e.clientY - r.top });
			if (fingers.current.size !== 2 || gesture) return;
			// The second finger cancels whatever the first was doing on a card or the battlefield.
			cancelGesture.current?.();
			const [[ia, a], [ib, b]] = [...fingers.current];
			if (ia === undefined || ib === undefined || !a || !b) return;
			gesture = { view: viewRef.current, ids: [ia, ib], a, b, next: viewRef.current };
			setLiveGesture(true);
		};
		const onMove = (e: PointerEvent) => {
			if (!fingers.current.has(e.pointerId)) return;
			const r = el.getBoundingClientRect();
			fingers.current.set(e.pointerId, { x: e.clientX - r.left, y: e.clientY - r.top });
			if (!gesture) return;
			const a = fingers.current.get(gesture.ids[0]);
			const b = fingers.current.get(gesture.ids[1]);
			if (!a || !b) return;
			const c = baseRef.current.battlefield;
			// Relative to the battlefield's corner, which the seat bar moves away from the board's.
			const inside = (p: ScreenPoint) => ({ x: p.x - c.x, y: p.y - c.y });
			gesture.next = twoFingerView(
				{ view: gesture.view, a: inside(gesture.a), b: inside(gesture.b) },
				{ a: inside(a), b: inside(b) },
				c.w,
				c.h,
			);
			if (battlefieldLayer.current) {
				battlefieldLayer.current.style.transformOrigin = `${c.x}px ${c.y}px`;
				battlefieldLayer.current.style.transform = transformBetween(gesture.view, gesture.next);
			}
		};
		const onRelease = (e: PointerEvent) => {
			if (!fingers.current.delete(e.pointerId)) return;
			if (!gesture?.ids.includes(e.pointerId)) return;
			const next = gesture.next;
			gesture = null;
			// The cards are repositioned to their new place at once, without sliding.
			const p = useScreen.getState();
			p.setResizing(true);
			window.setTimeout(() => useScreen.getState().setResizing(false), 200);
			setView(next);
			setLiveGesture(false);
		};
		el.addEventListener("pointerdown", onDown, true);
		window.addEventListener("pointermove", onMove);
		window.addEventListener("pointerup", onRelease);
		window.addEventListener("pointercancel", onRelease);
		return () => {
			el.removeEventListener("pointerdown", onDown, true);
			window.removeEventListener("pointermove", onMove);
			window.removeEventListener("pointerup", onRelease);
			window.removeEventListener("pointercancel", onRelease);
		};
	}, []);

	const onDoubleClick = useCallback((c: CardView) => {
		if (othersBattlefield(useTable.getState(), c)) return;
		if (c.zone.type === "owned" && c.zone.zone === "battlefield") void op.tap(c.id);
		else if (c.zone.type === "owned" && c.zone.zone === "hand") {
			void moveCards([c.id], destination("battlefield", positions.top, c.owner));
		} else if (c.zone.type === "owned" && OPENABLE_ZONES.includes(c.zone.zone)) {
			// With a finger there is no double click on the zone: two taps on its top card open it.
			useScreen.getState().open({ kind: "zone", player: c.zone.player, zone: c.zone.zone });
		}
	}, []);

	// ── Pressing and dragging a card ──
	const onPress: PressHandler = useCallback(
		(e, c) => {
			if (e.button !== 0) return;
			e.stopPropagation();
			// With two fingers no card is touched: it is moving the battlefield.
			if (e.pointerType === "touch" && fingers.current.size > 1) return;
			const m = useTable.getState();
			// Alt + click: a ping ring on the card, on every screen (over the network).
			if (e.altKey) {
				vivo.sendPing(c.id, null);
				return;
			}
			// Choosing a target (attach, arrow).
			if (chooseCard(c, t)) return;
			if (e.ctrlKey || e.metaKey || e.shiftKey) {
				m.toggle(c.id);
				return;
			}
			// The pressed one goes first: it is the one the pointer carries.
			const ids = m.selection.includes(c.id)
				? [c.id, ...m.selection.filter((x) => x !== c.id)]
				: [c.id];
			if (!m.selection.includes(c.id)) m.select([c.id]);
			// A ghost's creature is on its own side: it is carried like a card from another zone.
			const onBattlefield =
				c.zone.type === "owned" &&
				c.zone.zone === "battlefield" &&
				c.zone.player < FIRST_GHOST_SEAT;
			const p0 = point(e);
			const kind = e.pointerType;
			// The pen has "hover" and native double click (`table-card.tsx`): it behaves like the mouse.
			const byTouch = !hasHover(kind);
			let started = false;
			// What is attached to what is being carried (equipment, auras, stacks) goes with it.
			let together: CardId[] = [];
			const element = e.currentTarget;
			const openMenu = (x: number, y: number) =>
				element.dispatchEvent(
					new MouseEvent("contextmenu", {
						bubbles: true,
						cancelable: true,
						clientX: x,
						clientY: y,
					}),
				);
			// With a finger: still for 500 ms (without moving more than 8 px) opens the menu.
			let isLongPress = false;
			let last = p0;
			const detector = byTouch
				? createDetector(
						(x, y) => {
							if (started) return;
							isLongPress = true;
							openMenu(x, y);
						},
						PRESS_MS,
						PRESS_TOLERANCE,
					)
				: null;
			detector?.start(e.clientX, e.clientY);
			// With the mouse, holding (Settings > Table) opens the card's menu.
			let holdTimer: number | undefined;
			if (!byTouch && useUi.getState().table.holdToOpenMenu) {
				const { clientX, clientY } = e;
				holdTimer = window.setTimeout(() => {
					window.removeEventListener("pointermove", handlePointerMove);
					window.removeEventListener("pointerup", handlePointerUp);
					// Releasing the button does not choose the option that ends up under the menu.
					const swallow = (ev: Event) => {
						ev.stopPropagation();
						ev.preventDefault();
					};
					window.addEventListener("pointerup", swallow, { capture: true, once: true });
					window.addEventListener("click", swallow, { capture: true, once: true });
					openMenu(clientX, clientY);
				}, LONG_CLICK_MS);
			}
			const finish = () => {
				detector?.cancel();
				window.clearTimeout(holdTimer);
				window.removeEventListener("pointermove", handlePointerMove);
				window.removeEventListener("pointerup", handlePointerUp);
				window.removeEventListener("pointercancel", cancel);
				cancelGesture.current = null;
			};
			// A second finger, or the system taking over the gesture: everything is left as it was.
			const cancel = () => {
				finish();
				if (!started) return;
				useScreen.getState().setDragging(null);
				vivo.cursor(
					boardOf(useTable.getState()),
					pxToPos(layoutRef.current.battlefield, last.x, last.y),
					true,
				);
			};
			cancelGesture.current = cancel;
			// Paused by someone while I was carrying it: it goes back to its place.
			const cancelPaused = () => {
				if (started) cancel();
			};
			const handlePointerMove = (ev: PointerEvent) => {
				detector?.move(ev.clientX, ev.clientY);
				if (useNet.getState().role === "spectator") return; // is not dragged
				if (othersBattlefield(useTable.getState(), c)) return; // nor what I do not control
				if (isPaused(useTable.getState().general)) return cancelPaused(); // nor anything, paused
				const p = point(ev);
				last = p;
				if (!started && !exceedsThreshold(p.x - p0.x, p.y - p0.y, kind)) return;
				if (!started && onBattlefield) {
					const table = useTable.getState();
					const battlefieldCards = cardsIn(table, zoneOf(boardOf(table), "battlefield"));
					const all = withOthersCards(battlefieldCards, table.cards);
					together = followers(ids, battlefieldSpots(all, table.cards, layoutRef.current).children);
				}
				started = true;
				detector?.cancel();
				window.clearTimeout(holdTimer);
				// Over the network, the others see the card move (20 per second).
				vivo.sendDrag(
					boardOf(useTable.getState()),
					ids,
					pxToPos(layoutRef.current.battlefield, p.x, p.y),
				);
				useScreen.getState().setDragging({
					ids,
					from: onBattlefield
						? "battlefield"
						: c.zone.type === "owned" && c.zone.zone === "hand"
							? "hand"
							: "zone",
					x: p.x,
					y: p.y,
					x0: p0.x,
					y0: p0.y,
					others: together,
				});
			};
			const handlePointerUp = (ev: PointerEvent) => {
				if (started && isPaused(useTable.getState().general)) return cancel();
				finish();
				const wasCarrying = useScreen.getState().dragging;
				useScreen.getState().setDragging(null);
				if (!started) {
					// A tap (not a long press, which already opened the menu): reads it enlarged
					// and, two in a row, is the double click.
					if (byTouch && !isLongPress) {
						useTable.getState().setOver(c.id);
						if (doubleTap.current.toque(c.id, performance.now(), ev.clientX, ev.clientY)) {
							onDoubleClick(c);
						}
					}
					return;
				}
				// The card is no longer shown in flight; the cursor remains.
				const f = point(ev);
				vivo.cursor(
					boardOf(useTable.getState()),
					pxToPos(layoutRef.current.battlefield, f.x, f.y),
					true,
				);
				// Where they were, so as not to paint them there while the move arrives nor animate
				// them again from there: the card moves and ends up where it should.
				const before = useTable.getState().cards;
				const origins: Record<number, Origin> = {};
				for (const id of ids) {
					const card = before[id];
					if (card) origins[id] = originOf(card);
				}
				// Dropped on another player (their miniature, life or seat): the attack, in one gesture.
				// The cards stay where they were.
				const attacked = attackTargetAt(ev.clientX, ev.clientY);
				if (attacked !== null && attackPlayer([...ids, ...together], attacked, t)) return;
				const ghost = attackGhostAt(ev.clientX, ev.clientY);
				if (ghost && attackGhost([...ids, ...together], ghost.other)) return;
				// Dropped on an attacker's row of the combat panel: they block it.
				const blocked = blockTargetAt(ev.clientX, ev.clientY);
				if (blocked !== null && blockWith([...ids, ...together], blocked)) return;
				const destination = drop(ids, f, p0, onBattlefield, layoutRef.current, ev.shiftKey);
				if (destination) {
					markDragged([...ids, ...together]);
					useLive.getState().drop(origins, performance.now());
					// It stays painted where it was dropped until it reaches its place: it neither
					// disappears for a moment nor appears in the previous one.
					if (wasCarrying) {
						useScreen.getState().setDragging({
							...wasCarrying,
							x: f.x,
							y: f.y,
							dropped: true,
							toBattlefield: destination.toBattlefield,
						});
					}
				}
			};
			window.addEventListener("pointermove", handlePointerMove);
			window.addEventListener("pointerup", handlePointerUp);
			window.addEventListener("pointercancel", cancel);
		},
		[point, t, onDoubleClick],
	);

	// ── Selection box on the empty battlefield ──
	const onBattlefieldPress = (e: React.PointerEvent) => {
		if (e.button !== 0) return;
		if (e.pointerType === "touch" && fingers.current.size > 1) return;
		const { mode } = useScreen.getState();
		if (mode) {
			// Missing a card does not lose the ones already chosen: there is «Cancel».
			if (mode.kind !== "pick" || mode.picked.length === 0) useScreen.getState().setMode(null);
			return;
		}
		const p0 = point(e);
		const isAdditive = e.ctrlKey || e.metaKey || e.shiftKey;
		if (!isAdditive) useTable.getState().select([]);
		const handlePointerMove = (ev: PointerEvent) => {
			const p = point(ev);
			setSelectionBox({
				x: Math.min(p0.x, p.x),
				y: Math.min(p0.y, p.y),
				w: Math.abs(p.x - p0.x),
				h: Math.abs(p.y - p0.y),
			});
		};
		const finish = () => {
			window.removeEventListener("pointermove", handlePointerMove);
			window.removeEventListener("pointerup", handlePointerUp);
			window.removeEventListener("pointercancel", cancel);
			cancelGesture.current = null;
			setSelectionBox(null);
		};
		// A second finger (it is moving the battlefield) or the system taking over the gesture.
		const cancel = () => finish();
		cancelGesture.current = cancel;
		const handlePointerUp = (ev: PointerEvent) => {
			finish();
			const p = point(ev);
			const r = {
				x: Math.min(p0.x, p.x),
				y: Math.min(p0.y, p.y),
				w: Math.abs(p.x - p0.x),
				h: Math.abs(p.y - p0.y),
			};
			if (r.w < 4 && r.h < 4) return;
			const m = useTable.getState();
			const inner = cardsIn(m, zoneOf(me, "battlefield")).filter((id) => {
				const pos = m.cards[id]?.pos;
				if (!pos) return false;
				const c = cardToPx(layoutRef.current.battlefield, layoutRef.current.card.w, pos);
				return c.x >= r.x && c.x <= r.x + r.w && c.y >= r.y && c.y <= r.y + r.h;
			});
			m.select(isAdditive ? [...new Set([...m.selection, ...inner])] : inner);
		};
		window.addEventListener("pointermove", handlePointerMove);
		window.addEventListener("pointerup", handlePointerUp);
		window.addEventListener("pointercancel", cancel);
	};

	// ── The cursor, so the others see it (over the network) ──
	useEffect(() => {
		const el = stage.current;
		if (!el) return;
		const onMove = (e: PointerEvent) => {
			if (useScreen.getState().dragging) return;
			const r = el.getBoundingClientRect();
			const battlefield = layoutRef.current.battlefield;
			vivo.cursor(
				boardOf(useTable.getState()),
				pxToPos(battlefield, e.clientX - r.left, e.clientY - r.top),
			);
		};
		el.addEventListener("pointermove", onMove);
		return () => el.removeEventListener("pointermove", onMove);
	}, []);

	// ── Keyboard shortcuts ──
	useEffect(() => {
		const handleKey = (e: KeyboardEvent) => {
			const el = e.target as HTMLElement | null;
			if (el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.isContentEditable)) {
				return;
			}
			if (e.altKey) return; // Alt+digit are the quick messages (`chat.tsx`)
			if (useNet.getState().role === "spectator") return; // whoever is watching does not play
			if (useScreen.getState().dialog || document.querySelector('[role="dialog"]')) return;
			if (document.querySelector('[role="menu"]')) return;
			// Esc, besides clearing the selection, shows the whole battlefield again.
			if (e.key === "Escape") setView(FULL_VIEW);
			const m = useTable.getState();
			const card = m.over ?? (m.selection.length > 0 ? (m.selection[0] ?? null) : null);
			// On someone else's protected battlefield, no shortcut: the engine would reject it without
			// it being visible why (with the mouse, its menu only lets you look or take control).
			const viewCard = card === null ? undefined : m.cards[card];
			if (viewCard && othersBattlefield(m, viewCard)) return;
			const overLibrary = useScreen.getState().zoneOver === "library";
			const f = shortcutFor(keyOf(e), overLibrary ? null : card, overLibrary);
			if (f) {
				e.preventDefault();
				f();
			}
		};
		window.addEventListener("keydown", handleKey);
		return () => window.removeEventListener("keydown", handleKey);
	}, []);

	const menuPos = useRef({ x: 5000, y: 5000 });
	const visible = layout.visible ?? layout.battlefield;
	// With zoom (or while moving it) the cards are clipped to the battlefield area.
	const clip = liveGesture || !isFullView(view);
	const clipId = clip ? polygonOf(visible) : undefined;

	return (
		<div
			ref={stage}
			className="relative size-full touch-none overflow-hidden select-none"
			data-tutorial="table-board"
		>
			{/* Until its size is known, there is nothing to place (nor to slide from 0×0). */}
			{size.w > 0 && size.h > 0 && (
				<>
					<PlaymatLayer playmat={playmat} deckId={deckId} />
					<BattlefieldMenu player={me} position={() => menuPos.current}>
						<div
							className="absolute"
							style={{
								left: visible.x,
								top: visible.y,
								width: visible.w,
								height: visible.h,
							}}
							onPointerDown={onBattlefieldPress}
							// touch: holding it opens the menu (the system sends the same event).
							onContextMenu={(e) => {
								const p = point(e);
								menuPos.current = pxToPos(layout.battlefield, p.x, p.y);
							}}
							data-tutorial="table-battlefield"
						/>
					</BattlefieldMenu>
					<Clipped crop={clipId} z={5000}>
						<Markers battlefield={layout.battlefield} />
					</Clipped>
					{/* The battlefield cards, in a sizeless layer that is clipped (with zoom) and
						    transformed (while moving with two fingers). Without zoom it does nothing. */}
					<div
						className="absolute top-0 left-0 z-[1] size-0"
						style={clipId ? { clipPath: clipId } : undefined}
					>
						<div ref={battlefieldLayer} className="absolute top-0 left-0 size-0 origin-top-left">
							<BattlefieldLayer disp={layout} onPress={onPress} onDoubleClick={onDoubleClick} />
						</div>
					</div>
					<StackLayer disp={base} onPress={onPress} />
					{!liveGesture && (
						<Clipped crop={clipId} z={6000}>
							<Arrows disp={layout} />
						</Clipped>
					)}
					<HandLayer disp={layout} onPress={onPress} onDoubleClick={onDoubleClick} />
					<Zones disp={layout} onPress={onPress} />
					{base.ghosts ? (
						<GhostSideLayer side={base.ghosts} onPress={onPress} onDoubleClick={onDoubleClick} />
					) : (
						<GhostLifePanel />
					)}
					<LooseNotes />
					<Clipped crop={clipId} z={8500}>
						<LiveGhosts disp={layout} />
					</Clipped>
					<Departures board={stage} />
					<DraggedCards disp={layout} />
					{!isFullView(view) && !liveGesture && (
						<button
							type="button"
							aria-label={t("See the whole battlefield")}
							onPointerDown={(e) => e.stopPropagation()}
							onClick={() => setView(FULL_VIEW)}
							className="absolute z-[6700] flex size-11 items-center justify-center rounded-full border border-white/20 bg-black/70 text-white shadow-lg"
							style={{ left: visible.x + visible.w / 2 - 22, top: visible.y + visible.h - 52 }}
						>
							<Icon icon="lucide:minimize-2" className="size-5" />
						</button>
					)}
					{selectionBox && (
						<div
							className="pointer-events-none absolute border border-primary bg-primary/15"
							style={{
								left: selectionBox.x,
								top: selectionBox.y,
								width: selectionBox.w,
								height: selectionBox.h,
							}}
						/>
					)}
					{mode?.kind === "block" && (
						<div
							style={{ top: hintTop }}
							className="absolute left-1/2 z-[7100] flex w-max max-w-[calc(100%-1rem)] -translate-x-1/2 items-center gap-2 rounded-full bg-primary py-1 pr-1 pl-3 text-xs text-primary-foreground shadow"
						>
							{t(
								ghostDefending(useTable.getState(), mode.attacker) === null
									? "Tap your creatures that block {name}"
									: "Tap the ghost's creatures that block {name}",
								{ name: useTable.getState().cards[mode.attacker]?.origin?.name ?? "?" },
							)}
							<Button
								size="xs"
								variant="secondary"
								onClick={() => useScreen.getState().setMode(null)}
							>
								{t("Done")}
							</Button>
						</div>
					)}
					{mode?.kind === "pick" && (
						<div
							style={{ top: hintTop }}
							className="absolute left-1/2 z-[7100] flex w-max max-w-[calc(100%-1rem)] -translate-x-1/2 items-center gap-2 rounded-full bg-primary py-1 pr-1 pl-3 text-xs text-primary-foreground shadow"
						>
							<span className="min-w-0">{mode.text}</span>
							{!mode.one && (
								<Button
									size="xs"
									variant="secondary"
									disabled={mode.picked.length === 0}
									onClick={() => {
										useScreen.getState().setMode(null);
										mode.run(mode.picked);
									}}
								>
									{t("Done")}
									{mode.picked.length > 0 && ` (${mode.picked.length})`}
								</Button>
							)}
							<Button size="xs" variant="ghost" onClick={() => useScreen.getState().setMode(null)}>
								{t("Cancel")}
							</Button>
						</div>
					)}
					{mode && mode.kind !== "block" && mode.kind !== "pick" && (
						<div
							style={{ top: hintTop }}
							className="pointer-events-none absolute left-1/2 -translate-x-1/2 rounded-full bg-primary px-3 py-1 text-xs text-primary-foreground shadow"
						>
							{mode.kind === "arrow" && mode.arrow === "block"
								? t("Choose the attacker to block: on its board or in the combat panel")
								: mode.kind === "attach"
									? isTouch
										? t("Choose the card to attach to (tap an empty spot to cancel)")
										: t("Choose the card to attach to (Esc to cancel)")
									: mode.kind === "note"
										? isTouch
											? t(
													"Choose the battlefield card to pin the note to (tap an empty spot to cancel)",
												)
											: t("Choose the battlefield card to pin the note to (Esc to cancel)")
										: isTouch
											? t("Choose the target card or player (tap an empty spot to cancel)")
											: t("Choose the target card or player (Esc to cancel)")}
						</div>
					)}
				</>
			)}
		</div>
	);
}

/**
 * A card of one's own hand dropped on the hand itself: the hand goes to «as I
 * drag them» with that card where it fell, among the centres of the other cards
 * in the fan as it is seen.
 */
function reorderHand(ids: CardId[], player: PlayerId, x: number, layout: BoardLayout) {
	const m = useTable.getState();
	const ui = useUi.getState();
	const hand = useHandOrder.getState();
	const shown = sortHand(
		cardsIn(m, zoneOf(player, "hand")),
		m.cards,
		ui.table.handSort,
		hand.hands[player],
	);
	// The centres of the fan as it is seen (the carried cards still count), without theirs.
	const centres = fan(layout.hand, shown.length, layout.smallCard)
		.map((c) => c.x)
		.filter((_, i) => !ids.includes(shown[i] ?? -1));
	hand.setHand(player, dropInHand(shown, ids, slotAt(centres, x)));
	if (ui.table.handSort !== "manual") ui.setTableSettings({ handSort: "manual" });
}

/** What happens when the dragged items are dropped. */
function drop(
	ids: CardId[],
	p: { x: number; y: number },
	p0: { x: number; y: number },
	fromBattlefield: boolean,
	layout: BoardLayout,
	toBottom: boolean,
): { toBattlefield: boolean } | null {
	const d = dropDestination(layout, p.x, p.y, toBottom);
	if (!d) return null;
	// A land dropped on the command zone goes back to where it was (no land goes there).
	if (d.zone.type === "owned" && d.zone.zone === "command" && !ids.every(op.fitsInCommand))
		return null;
	const m = useTable.getState();
	const me = boardOf(m);
	const toBattlefield = d.zone.type === "owned" && d.zone.zone === "battlefield";
	if (
		d.zone.type === "owned" &&
		d.zone.zone === "battlefield" &&
		d.position.type === "onBattlefield"
	) {
		if (fromBattlefield) {
			// Each one to its place, keeping the distances, in a single event:
			// they arrive together and an "undo" returns them together.
			const dx = p.x - p0.x;
			const dy = p.y - p0.y;
			const cards: [CardId, Pos][] = [];
			for (const id of ids) {
				const pos = m.cards[id]?.pos;
				if (!pos) continue;
				const c = cardToPx(layout.battlefield, layout.card.w, pos);
				cards.push([id, pxToPos(layout.battlefield, c.x + dx, c.y + dy)]);
			}
			if (cards.length === 1 && cards[0])
				void moveCards(
					[cards[0][0]],
					destination("battlefield", positions.battlefield(cards[0][1]), me),
				);
			else if (cards.length > 1) void place(cards, me);
			return { toBattlefield: toBattlefield };
		}
		void moveCards(ids, { ...d, player: me });
		return { toBattlefield: toBattlefield };
	}
	// To the hand from the hand: it does not move in the engine (the order of the hand is
	// screen-only, `hand-order.ts`): there it is placed where it was dropped.
	const start = m.cards[ids[0] ?? -1]?.zone;
	if (
		d.zone.type === "owned" &&
		start?.type === "owned" &&
		start.zone === d.zone.zone &&
		d.zone.zone !== "library"
	) {
		if (start.zone === "hand") reorderHand(ids, start.player, p.x, layout);
		return null;
	}
	void moveCards(withTheirPile(m, ids), d);
	return { toBattlefield: toBattlefield };
}

/**
 * The background playmat. Mine is read from the settings (the deck's or the
 * general one), with its veil and blur, and is reread when changed mid-game;
 * if there is none, the one from the view (prepared at the start).
 */
/** The saved playmat of each deck, read once per app session. */
const LOADED_PLAYMATS: Record<string, SavedPlaymat | null> = {};
/** The playmats already painted once: on return, without a fade. */
const PAINTED_PLAYMATS = new Set<string>();

function PlaymatLayer({
	playmat,
	deckId,
}: {
	playmat: import("@/bindings/ImageRef").ImageRef | null;
	deckId: string | null;
}) {
	const version = useScreen((s) => s.playmatChanged);
	// The last thing read for each deck: when switching boards, the new deck's one
	// shows right away (or, if never read, none) instead of leaving the previous
	// deck's one for an instant until its own arrives. It comes from what has already
	// been read in this session (`LOADED_PLAYMATS`): remounting the board does not
	// make it flicker.
	const [loadedMats, setLoadedMatsState] = useState<Record<string, SavedPlaymat | null>>(() => ({
		...LOADED_PLAYMATS,
	}));
	const setLoadedMats = (
		f: (l: Record<string, SavedPlaymat | null>) => Record<string, SavedPlaymat | null>,
	) =>
		setLoadedMatsState((l) => {
			const n = f(l);
			Object.assign(LOADED_PLAYMATS, n);
			return n;
		});
	// The one already painted: the current one comes in on top with a fade, without a gap.
	const [loaded, setLoaded] = useState<string | null>(null);
	useEffect(() => {
		if (!deckId) return;
		let alive = true;
		void (async () => {
			let t: SavedPlaymat | null = null;
			try {
				t =
					(await call("table_playmat_get", { deck: deckId })) ??
					(await call("table_playmat_get", { deck: null }));
			} catch {
				t = null;
			}
			if (alive) setLoadedMats((l) => (l[deckId] === t ? l : { ...l, [deckId]: t }));
		})();
		return () => {
			alive = false;
		};
	}, [deckId, version]);
	// Without a deck (another player's board) my settings are not read: the playmat
	// the game prepared for them applies.
	const unread = deckId !== null && !(deckId in loadedMats);
	const own = deckId ? (loadedMats[deckId] ?? null) : null;
	const url = unread
		? null
		: own
			? artUrl(own.blob, 2000)
			: playmat
				? tableUrl(playmat, 1920)
				: null;
	// Without a playmat of one's own, the factory cloth chosen in the playmat dialog (screen only).
	const mat = useUi((s) => validMat(s.table.factoryMat));
	// Performance mode (`PERFORMANCE_MODE`): the cloth without its grain.
	const grain = useUi((s) => !(s.table.reduceMotion && !s.table.shadows));
	const cloth = url === null && hasCloth(mat);
	const veil = own ? own.veil / 100 : cloth ? 0.08 : 0.35;
	return (
		<div
			className={cn(
				"pointer-events-none absolute inset-0 overflow-hidden",
				!cloth && "bg-gradient-to-b from-background to-muted/40",
			)}
			style={cloth ? matBackground(mat) : undefined}
		>
			{cloth && grain && (
				<div
					className="absolute inset-0 opacity-[0.1] mix-blend-overlay"
					style={{ backgroundImage: GRAIN }}
				/>
			)}
			{url && (
				<PlaymatPicture
					src={url}
					blur={own?.blur ?? 0}
					blurRadius={own?.blurRadius ?? WHOLE}
					onLoad={() => {
						PAINTED_PLAYMATS.add(url);
						setLoaded(url);
					}}
					className={cn(
						"transition-opacity duration-300",
						loaded === url || PAINTED_PLAYMATS.has(url) ? "opacity-100" : "opacity-0",
					)}
				/>
			)}
			<PlaymatVeil opacity={veil} radius={own?.veilRadius ?? WHOLE} />
		</div>
	);
}

/** The cards of my battlefield, with their attachments peeking out and the stacks together. */
function BattlefieldLayer({
	disp: layout,
	onPress,
	onDoubleClick,
}: {
	disp: BoardLayout;
	onPress: PressHandler;
	onDoubleClick: (c: CardView) => void;
}) {
	const me = useTable(boardOf);
	const ids = useTable((s) => cardsIn(s, zoneOf(me, "battlefield")));
	const cards = useTable((s) => s.cards);
	const { w, h } = layout.card;
	// The attached and stacked ones, next to their card (also those hanging from it
	// from someone else's battlefield).
	const all = withOthersCards(ids, cards);
	const { placed: spots } = battlefieldSpots(all, cards, layout);
	return (
		<>
			{all.map((id) => {
				const p = spots.get(id);
				if (!p) return null;
				return (
					<TableCardView
						key={id}
						id={id}
						x={p.x}
						y={p.y}
						w={w}
						h={h}
						z={p.z}
						onPress={onPress}
						onDoubleClick={onDoubleClick}
					/>
				);
			})}
		</>
	);
}

/** The stack, on the left: the top one, first in the list. */
function StackLayer({ disp: layout, onPress }: { disp: BoardLayout; onPress: PressHandler }) {
	const { t } = useLang();
	const mobile = useMobileTable();
	const ids = useTable((s) => cardsIn(s, sharedZone("stack")));
	if (ids.length === 0) return null;
	const { w, h } = layout.smallCard;
	const top = [...ids].reverse();
	return (
		<div
			className={cn(
				"absolute top-14 left-2 rounded-lg border border-white/10 bg-black/50 p-2 backdrop-blur-sm",
				// On mobile, to the right of the player bar.
				mobile && "left-[7.5rem]",
			)}
			style={{
				width: w + 16,
				height: Math.min(layout.battlefield.h - 70, 24 + top.length * (h * 0.45) + h * 0.55),
			}}
			data-tutorial="table-stack"
		>
			<div className="mb-1 text-[10px] font-semibold tracking-wider text-white/80 uppercase">
				{t("Stack")}
			</div>
			{top.map((id, i) => (
				<TableCardView
					key={id}
					id={id}
					x={8 + w / 2}
					y={24 + h / 2 + i * h * 0.45}
					w={w}
					h={h}
					z={100 - i}
					onPress={onPress}
					insignias={false}
				/>
			))}
		</div>
	);
}

/** The hand in a fan. */
function HandLayer({
	disp: layout,
	onPress,
	onDoubleClick,
}: {
	disp: BoardLayout;
	onPress: PressHandler;
	onDoubleClick: (c: CardView) => void;
}) {
	const { t } = useLang();
	const me = useTable(boardOf);
	const all = useTable((s) => cardsIn(s, zoneOf(me, "hand")));
	// In a local game, the hand of whoever does not have the turn is not shown.
	const online = useNet((s) => s.role !== null);
	const shown = useScreen((s) => s.shownHand);
	const isPrivate = useTable((s) => handHiddenByTurn(s, me, online, shown));
	const name = useTable((s) => s.players[me]?.name ?? "");
	// Someone else's hand (not if I control their turn: then I play it).
	const isOthers = useTable((s) => s.me !== null && actingSeat(s) !== me);
	const viewOnly = useNet((s) => s.role === "spectator");
	// One's own hand, in the order chosen on screen (`hand-order.ts`); someone else's, as it is.
	const sort = useUi((s) => s.table.handSort);
	const manual = useHandOrder((s) => s.hands[me]);
	const ordered = useTable(
		useShallow((s) => (isOthers || viewOnly ? all : sortHand(all, s.cards, sort, manual))),
	);
	const ids = isPrivate ? NONE : ordered;
	// Of the covered one, what has been shown to everyone stays in sight, before the curtain.
	const shownIds = useTable(useShallow((s) => (isPrivate ? shownToEveryone(all, s.cards) : NONE)));
	// Someone else's hand (over the network): only how many, face down.
	const hiddenCount = useTable((s) =>
		s.zones[`${me}:hand`]?.cards == null ? countIn(s, zoneOf(me, "hand")) : 0,
	);
	const totalHidden = hiddenCount + (isPrivate ? all.length : 0);
	const cardBack = useTable((s) => s.players[me]?.back ?? null);
	// From someone else's hand, the ones I know (looked at, shown) go face up in their place.
	const visibleItems = useTable((s) => s.zones[`${me}:hand`]?.visible ?? NO_VISIBLE);
	const knownCards = new Map<number, CardId>(
		isPrivate ? shownIds.map((id, i) => [i, id]) : hiddenCount > 0 ? visibleItems : [],
	);
	const { w, h } = layout.smallCard;
	const n = ids.length + totalHidden;
	const pos = fan(layout.hand, n, { w, h });
	// The curtain covers from the first card that is not shown.
	const firstCovered = shownIds.length > 0 ? pos[shownIds.length] : undefined;
	const curtainX = firstCovered ? Math.max(layout.hand.x, firstCovered.x - w / 2) : layout.hand.x;
	// Its text, clear of the last shown card, which overlaps it.
	const curtainPad = Math.max(0, (pos[shownIds.length - 1]?.x ?? 0) + w / 2 - curtainX);
	// The 3D effect: the hand, leaning back a little, with thickness and its shadow on the playmat.
	const depth = useUi((s) => s.table.effect3d);
	const preset3d = useUi((s) => PRESETS_3D[s.table.intensity3d] ?? PRESETS_3D.medium);
	return (
		<>
			<div
				className="pointer-events-none absolute text-center text-[11px] text-white/80"
				style={{ left: layout.hand.x, width: layout.hand.w, top: layout.hand.y - 14 }}
				data-tutorial="table-hand"
				data-zone-slot={`${me}:hand`}
			>
				{n === 1 ? t("One card in hand") : t("{n} cards in hand", { n })}
			</div>
			{!isOthers && !viewOnly && !isPrivate && ids.length > 1 && (
				<HandSortMenu
					style={{
						left: layout.hand.x + layout.hand.w - 26,
						top: layout.hand.y - 22,
						zIndex: 5001,
					}}
				/>
			)}
			{isPrivate && shownIds.length < all.length && (
				// The curtain: whoever responds outside their turn uncovers their hand.
				<button
					type="button"
					className="absolute flex items-center justify-center gap-1.5 rounded-md border border-dashed border-white/40 bg-black/55 text-xs font-medium text-white backdrop-blur-sm hover:bg-black/70"
					style={{
						left: curtainX,
						top: layout.hand.y,
						width: layout.hand.x + layout.hand.w - curtainX,
						height: layout.hand.h,
						paddingLeft: curtainPad,
						zIndex: 5000,
					}}
					onClick={() => useScreen.getState().showHand(me)}
				>
					<Icon icon="lucide:eye" className="size-4" />
					{t("{name}'s hand: click to see it", { name: name })}
				</button>
			)}
			{isOthers && (
				<OtherHandMenu player={me}>
					<div
						className="absolute"
						style={{
							left: layout.hand.x,
							top: layout.hand.y,
							width: layout.hand.w,
							height: layout.hand.h,
						}}
					/>
				</OtherHandMenu>
			)}
			{[...knownCards].map(([i, id]) => {
				const p = pos[i];
				if (!p) return null;
				return (
					<TableCardView
						key={id}
						id={id}
						x={p.x}
						y={p.y}
						w={w}
						h={h}
						rotation={p.rotation}
						// Shown to everyone in a covered hand: above the curtain.
						z={(isPrivate ? 5001 : 1000) + i}
						onPress={onPress}
						onDoubleClick={onDoubleClick}
						insignias={false}
						lift
						depth={depth}
					/>
				);
			})}
			{Array.from({ length: totalHidden }, (_, i) => {
				const p = pos[i];
				if (!p || knownCards.has(i)) return null;
				return (
					<div
						key={i}
						className="pointer-events-none absolute"
						style={{
							left: p.x - w / 2,
							top: p.y - h / 2,
							width: w,
							height: h,
							transform: `rotate(${p.rotation}deg)`,
							zIndex: 1000 + i,
							...(depth ? handVars(preset3d) : null),
						}}
					>
						<div className={cn("size-full rounded-card", depth && HAND_3D)}>
							{cardBack ? <CardImage image={cardBack} width={244} /> : <GenericCardBack />}
						</div>
					</div>
				);
			})}
			{ids.map((id, j) => {
				const i = totalHidden + j;
				const p = pos[i];
				if (!p) return null;
				return (
					<TableCardView
						key={id}
						id={id}
						x={p.x}
						y={p.y}
						w={w}
						h={h}
						rotation={p.rotation}
						z={1000 + i}
						onPress={onPress}
						onDoubleClick={onDoubleClick}
						insignias={false}
						lift
						depth={depth}
					/>
				);
			})}
		</>
	);
}

/** Library, graveyard, exile and command. */
function Zones({ disp: layout, onPress }: { disp: BoardLayout; onPress: PressHandler }) {
	const { t } = useLang();
	const me = useTable(boardOf);
	const library = useTable((s) => s.zones[`${me}:library`]);
	const cardBack = useTable((s) => s.players[me]?.back ?? null);
	// The top one is painted face up if the game is played that way or if it has just
	// been revealed; looking at it (scry, look) does not turn it face up on the table.
	const topCard = useTable((s) => revealedTopCard(s, me));
	const libraryTopId = topCard?.id ?? null;
	// Revealed to everyone (not because of playing that way): its owner can stop revealing
	// it with the button (the engine does not let others cover it). With a finger there is no
	// button: on such a small card it would cover the magnifier; it stays in the library
	// menu (long press).
	const mine = useTable((s) => s.me === me);
	const { touch: isTouch } = useFormFactor();
	const isTopRevealed = (topCard?.revealed ?? false) && mine && !isTouch;
	const z = layout.zones;
	// Reading the revealed top card enlarged: with the mouse, on hover; with a finger, a tap
	// on its magnifier button (tapping the library draws).
	const enlargeTop = useEnlarge(libraryTopId, false);
	useLibraryEffects(me);
	// Each zone is told apart by its icon and its number; the name only goes next to them if
	// it fits (a wide zone). Before, the text was cut with an ellipsis and, in a 2×2 table or on
	// the phone, the labels of neighboring zones ended up overlapping.
	const zone = (
		r: Rect,
		key: ScreenZone,
		name: string,
		child: React.ReactNode,
		n: number,
		onView?: () => void,
	) => {
		const withName = r.w >= ZONE_NAME_MIN_WIDTH;
		const label = (
			<>
				<Icon icon={ZONE_ICONS[key]} className="size-3 shrink-0" />
				{withName ? <span className="min-w-0 truncate">{name}</span> : null}
				{n > 0 ? <span className="shrink-0 tabular-nums">{withName ? `· ${n}` : n}</span> : null}
				{withName ? null : <span className="sr-only">{name}</span>}
			</>
		);
		const labelClass = "flex h-4 max-w-full min-w-0 items-center gap-1 text-[10px] text-white/80";
		return (
			<div
				className="absolute flex flex-col items-center"
				style={{ left: r.x, top: r.y - 16, width: r.w, height: r.h + 16 }}
			>
				{onView && isTouch ? (
					// With a finger there is no double click: tapping the zone icon opens it (with the
					// mouse, as always, the double click on the zone). Holding it shows the name.
					<button
						type="button"
						aria-label={n > 0 ? `${name}: ${n}` : name}
						onClick={onView}
						className={cn(
							labelClass,
							"relative before:absolute before:-inset-x-1 before:-inset-y-3 before:content-['']",
						)}
					>
						{label}
					</button>
				) : (
					<WithTooltip content={name}>
						<span className={labelClass}>{label}</span>
					</WithTooltip>
				)}
				<div
					className={ZONE_SLOT}
					data-library={key === "library" ? me : undefined}
					data-zone-slot={`${me}:${key}`}
				>
					{n === 0 && (
						// Empty: the zone's icon, embossed and faint, like a mark printed on the cloth.
						<Icon
							icon={ZONE_ICONS[key]}
							className="pointer-events-none absolute inset-0 m-auto size-1/3 max-h-8 max-w-8 text-white/15"
						/>
					)}
					{child}
				</div>
			</div>
		);
	};
	return (
		<>
			<LibraryMenu player={me}>
				<div
					// touch: the zone under the mouse is only for the keyboard shortcuts; the revealed
					// top card is read with the magnifier below.
					onPointerEnter={(e) => {
						useScreen.getState().setZoneOver("library");
						// The revealed one is read enlarged, like any card on the table.
						enlargeTop?.onPointerEnter(e);
					}}
					// touch: ditto.
					onPointerLeave={(e) => {
						useScreen.getState().setZoneOver(null);
						enlargeTop?.onPointerLeave(e);
					}}
					// Clicking your own draws; someone else's does nothing by accident (it goes through the menu).
					onClick={() => me === useTable.getState().me && void op.drawCards()}
					className="cursor-pointer"
					data-tutorial="table-library"
				>
					{zone(
						z.library,
						"library",
						t("Library"),
						(library?.count ?? 0) > 0 &&
							(libraryTopId !== null ? (
								<>
									<LooseCard id={libraryTopId} />
									<button
										type="button"
										aria-label={t("Read the top card large")}
										onPointerDown={(e) => e.stopPropagation()}
										onClick={(e) => {
											e.stopPropagation();
											useTable.getState().setOver(libraryTopId);
										}}
										data-enlargeable=""
										className="absolute top-1 left-1 hidden size-6 items-center justify-center rounded-full bg-black/75 text-white ring-1 ring-white/40 before:absolute before:-inset-2 before:content-[''] [[data-touch]_&]:flex"
									>
										<Icon icon="lucide:zoom-in" className="size-3.5" />
									</button>
									{isTopRevealed && (
										<WithTooltip content={t("Stop revealing the top card")}>
											<button
												type="button"
												aria-label={t("Stop revealing the top card")}
												onPointerDown={(e) => e.stopPropagation()}
												onClick={(e) => {
													e.stopPropagation();
													void op.performFor(me, { type: "hideTop", n: 1 });
												}}
												className="absolute top-1 right-1 flex size-6 items-center justify-center rounded-full bg-black/75 text-white ring-1 ring-white/40 hover:bg-primary"
											>
												<Icon icon="lucide:eye-off" className="size-3.5" />
											</button>
										</WithTooltip>
									)}
								</>
							) : cardBack ? (
								<CardImage image={cardBack} width={244} />
							) : (
								<GenericCardBack />
							)),
						library?.count ?? 0,
					)}
				</div>
			</LibraryMenu>
			<ZoneTop
				disp={layout}
				zone="graveyard"
				name={t("Graveyard")}
				r={z.graveyard}
				onPress={onPress}
				makeZone={zone}
			/>
			<ZoneTop
				disp={layout}
				zone="exile"
				name={t("Exile")}
				r={z.exile}
				onPress={onPress}
				makeZone={zone}
			/>
			<ZoneTop
				disp={layout}
				zone="command"
				name={t("Command zone")}
				r={z.command}
				onPress={onPress}
				makeZone={zone}
			/>
		</>
	);
}

/** A card simply painted (the revealed top card of the library). */
function LooseCard({ id }: { id: CardId }) {
	const c = useTable((s) => s.cards[id]);
	const { plane, over } = useCardPlane(id, 244);
	if (!c) return null;
	return (
		<div ref={plane} className="relative size-full">
			<CardImage image={visibleFace(c)} width={244} name={c.origin?.name} />
			{over}
		</div>
	);
}

/** Graveyard, exile and command: the top one, which can be dragged. */
function ZoneTop({
	zone,
	name,
	r,
	onPress,
	makeZone: renderZone,
}: {
	disp: BoardLayout;
	zone: "graveyard" | "exile" | "command";
	name: string;
	r: Rect;
	onPress: PressHandler;
	makeZone: (
		r: Rect,
		key: ScreenZone,
		name: string,
		child: React.ReactNode,
		n: number,
		onView?: () => void,
	) => React.ReactNode;
}) {
	const me = useTable(boardOf);
	const v = useTable((s) => s.zones[`${me}:${zone}`]);
	const ids = v?.cards ?? [];
	const top = ids[ids.length - 1];
	const show = () => useScreen.getState().open({ kind: "zone", player: me, zone: zone });
	return (
		<ZoneMenu zone={zone} player={me}>
			<div onDoubleClick={show} data-tutorial={`table-${zone}`}>
				{/* With a finger there is no double click: tapping the zone icon opens it. */}
				{renderZone(
					r,
					zone,
					name,
					top !== undefined && (
						<TableCardView
							id={top}
							x={r.w / 2}
							y={r.h / 2}
							w={r.w}
							h={r.h}
							z={1}
							onPress={onPress}
							insignias={false}
						/>
					),
					v?.count ?? 0,
					show,
				)}
			</div>
		</ZoneMenu>
	);
}

/** The colored markers on the battlefield. */
/** The `clip-path` that lets only `r` show. */
function polygonOf(r: Rect): string {
	return `polygon(${r.x}px ${r.y}px, ${r.x + r.w}px ${r.y}px, ${r.x + r.w}px ${r.y + r.h}px, ${r.x}px ${r.y + r.h}px)`;
}

/**
 * What is painted over the battlefield (markers, arrows, ghosts) clipped, with
 * zoom, to the visible battlefield, like the cards: this way it does not end up
 * over the hand or the zones (nor catch their taps; `clip-path` also clips where
 * it can be touched). Without zoom it wraps nothing: everything stays as usual.
 */
function Clipped({
	crop: clipId,
	z,
	children,
}: {
	crop: string | undefined;
	z: number;
	children: React.ReactNode;
}) {
	if (!clipId) return <>{children}</>;
	return (
		<div className="pointer-events-none absolute inset-0" style={{ clipPath: clipId, zIndex: z }}>
			{children}
		</div>
	);
}

/** The double tap of the markers (with a finger a reliable `dblclick` does not arrive). */
const markerDoubleTap = createDoubleTap();

function Markers({ battlefield }: { battlefield: Rect }) {
	const me = useTable(boardOf);
	const { t } = useLang();
	const markers = useTable((s) => s.general?.markers ?? NONE);
	const side = { S: 12, M: 18, L: 26 };
	return (
		<>
			{markers
				.filter((b) => b.battlefieldOf === me)
				.map((b) => {
					const p = posToPx(battlefield, b.pos);
					const d = side[b.size];
					return (
						<button
							key={b.id}
							type="button"
							aria-label={t("Remove the marker (double tap)")}
							onDoubleClick={() => void perform({ type: "removeMarker", id: b.id })}
							onPointerUp={(e) => {
								if (hasHover(e.pointerType)) return;
								if (markerDoubleTap.toque(b.id, e.timeStamp, e.clientX, e.clientY)) {
									void perform({ type: "removeMarker", id: b.id });
								}
							}}
							// With zoom they go in a clipped layer that does not catch taps (`Clipped`).
							className="pointer-events-auto absolute rounded-full shadow ring-2 ring-white/60"
							style={{
								left: p.x - d / 2,
								top: p.y - d / 2,
								width: d,
								height: d,
								background: COLORS[b.color] ?? "#fff",
								zIndex: 5000,
							}}
						/>
					);
				})}
		</>
	);
}

/**
 * What is dragged, following the pointer (without waiting for Rust). On release
 * it stays where it was dropped until the card reaches its place (`soltado`):
 * this way it neither disappears for a moment nor shows in the previous one.
 */
function DraggedCards({ disp: layout }: { disp: BoardLayout }) {
	const a = useScreen((s) => s.dragging);
	const cards = useTable((s) => s.cards);
	const me = useTable(boardOf);
	const battlefieldCards = useTable((s) => cardsIn(s, zoneOf(me, "battlefield")));
	const quality = useUi((s) => s.table.quality);
	// The 3D effect: what is carried lifts off the playmat and tilts slightly with the movement (`depth.ts`).
	const effect3d = useUi((s) => s.table.effect3d);
	const reduceMotion = useNoAnimations();
	const in3d = effect3d && !reduceMotion;
	const preset3d = useUi((s) => PRESETS_3D[s.table.intensity3d] ?? PRESETS_3D.medium);
	const layer = useRef<HTMLDivElement>(null);
	useLift(layer, a?.x ?? 0, a?.y ?? 0, a !== null && !a.dropped, in3d && a !== null, preset3d);
	// Already dropped, once they have all arrived it is removed in the same frame in
	// which the real ones (and their attachments) take their place; if the move does
	// not arrive, after a while.
	useLayoutEffect(() => {
		if (!a?.dropped) return;
		const arrived = a.ids.every((id) => {
			const c = cards[id];
			const s = useLive.getState().dropped[id];
			return !c || !s || !dropStillHolds(s, c);
		});
		if (arrived) {
			useScreen.getState().setDragging(null);
			return;
		}
		const t = window.setTimeout(() => useScreen.getState().setDragging(null), DROP_MS);
		return () => window.clearTimeout(t);
	}, [a, cards]);
	if (!a) return null;
	const dx = a.x - a.x0;
	const dy = a.y - a.y0;
	const { w, h } = a.from === "battlefield" || a.toBattlefield ? layout.card : layout.smallCard;
	const width = a.from === "battlefield" || a.toBattlefield ? cardImageWidth(w, quality) : 244;
	// What is attached to what is carried goes with it, behind, with its same battlefield geometry.
	const { placed: spots } = battlefieldSpots(
		a.others.length > 0 ? withOthersCards(battlefieldCards, cards) : [],
		cards,
		layout,
	);
	return (
		<div ref={layer} className="pointer-events-none absolute inset-0" style={{ zIndex: 9000 }}>
			{a.others.map((id) => {
				const c = cards[id];
				const p = spots.get(id);
				if (!c || !p) return null;
				// Its card dropped and already in place: the real ones take the place of these.
				if (a.dropped) {
					const parent = cardItHangsFrom(c, cards);
					const parentCard = parent === null ? undefined : cards[parent];
					const s = parent === null ? undefined : useLive.getState().dropped[parent];
					if (!parentCard || !s || !dropStillHolds(s, parentCard)) return null;
				}
				return (
					<div
						key={id}
						className={cn(
							"absolute top-0 left-0 will-change-transform",
							// With the 3D effect it is opaque: the shadow lifts it, not transparency.
							!a.dropped && !in3d && "opacity-90 shadow-2xl",
						)}
						style={{
							width: w,
							height: h,
							transform: `translate(${p.x + dx - w / 2}px, ${p.y + dy - h / 2}px) rotate(${c.tapped ? 90 : 0}deg)`,
						}}
					>
						<Lifted en3d={in3d}>
							<CardImage image={visibleFace(c)} width={cardImageWidth(w, quality)} card={c} />
						</Lifted>
					</div>
				);
			})}
			{a.ids.map((id, i) => {
				const c = cards[id];
				if (!c) return null;
				// Dropped and already in place: the real one takes this one's place, in the same frame.
				if (a.dropped) {
					const s = useLive.getState().dropped[id];
					if (!s || !dropStillHolds(s, c)) return null;
				}
				const center =
					a.from === "battlefield" && c.pos
						? cardToPx(layout.battlefield, layout.card.w, c.pos)
						: { x: a.x0 + i * 12, y: a.y0 + i * 6 };
				return (
					<div
						key={id}
						className={cn(
							"absolute top-0 left-0 will-change-transform",
							// With the 3D effect it is opaque: the shadow lifts it, not transparency.
							!a.dropped && !in3d && "opacity-90 shadow-2xl",
						)}
						style={{
							width: w,
							height: h,
							transform: `translate(${center.x + dx - w / 2}px, ${center.y + dy - h / 2}px) rotate(${c.tapped ? 90 : 0}deg)`,
						}}
					>
						<Lifted en3d={in3d}>
							<CardImage image={visibleFace(c)} width={width} card={c} />
						</Lifted>
					</div>
				);
			})}
		</div>
	);
}

/** With the 3D effect, the carried card with its slight tilt, its height, its shadow and its glint. */
function Lifted({ en3d: in3d, children }: { en3d: boolean; children: React.ReactNode }) {
	if (!in3d) return children;
	return (
		<div className={cn("relative size-full rounded-card", CARD_EDGE)} style={LIFTED_STYLE}>
			{children}
			<div className="pointer-events-none absolute inset-0 rounded-card" style={GLINT_STYLE} />
		</div>
	);
}
