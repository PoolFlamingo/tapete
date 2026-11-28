import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { Playmat as TapeteGuardado } from "@/bindings/Playmat";
import type { Pos } from "@/bindings/Pos";
import type { Zone } from "@/bindings/Zone";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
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
import { type BoardLayout, fan, layoutBoard, posToPx, pxToPos, type Rect } from "./board-layout";
import { CardImage, GenericCardBack, visibleFace } from "./card-image";
import { COLORS } from "./colors";
import { handVars, LIFTED_STYLE, PRESETS_3D, useTilt } from "./depth";
import { dropDestination, exceedsThreshold } from "./drag";
import { hasHover, useEnlarge } from "./enlarge";
import { battlefieldSpots, followers, withOthersCards } from "./field-spots";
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
import { revealedTopCard } from "./library-top";
import * as vivo from "./live/emit";
import { LiveGhosts } from "./live/ghosts";
import { BattlefieldMenu, LibraryMenu, OtherHandMenu, ZoneMenu } from "./menus/zone-menus";
import * as op from "./operations";
import { handHiddenByTurn, othersBattlefield } from "./privacy";
import { useScreen } from "./screen";
import { keyOf, shortcutFor } from "./shortcuts";
import { cardImageWidth, HAND_3D, type PressHandler, TableCardView } from "./table-card";
import { useMobileTable } from "./table-format";
import { LooseNotes } from "./table-notes";
import { chooseCard } from "./targeting";

/** How long a card is held with the mouse to open its menu (if enabled), in ms. */
const LONG_CLICK_MS = 500;
/** The zones that open with a double click (or double tap). */
const OPENABLE_ZONES: Zone[] = ["cementerio", "exilio", "mando", "banquillo"];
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
	const sizePercent = useUi((s) => s.mesa.tamanoCartas);
	const hasSideboard = useTable((s) => countIn(s, zoneOf(me, "banquillo")) > 0);
	const playmat = useTable((s) => s.jugadores[me]?.tapete ?? null);
	const mode = useScreen((s) => s.modo);
	const { tactil: isTouch } = useFormFactor();
	const mobile = useMobileTable();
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
			if (!p.redimensionando) p.setRedimensionando(true);
			window.clearTimeout(still);
			still = window.setTimeout(() => useScreen.getState().setRedimensionando(false), 200);
			setSize({ w: e.contentRect.width, h: e.contentRect.height });
		});
		ro.observe(el);
		return () => {
			ro.disconnect();
			window.clearTimeout(still);
		};
	}, []);

	const base = useMemo(
		() => layoutBoard(size.w, size.h, sizePercent, hasSideboard, mobile),
		[size.w, size.h, sizePercent, hasSideboard, mobile],
	);
	// With zoom, `campo` is the enlarged battlefield and `visible` what is seen (`gestures.ts`).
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
		setView((v) => (isFullView(v) ? v : clampView(v, base.campo.w, base.campo.h)));
	}, [base.campo.w, base.campo.h]);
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
			vista: BattlefieldView;
			ids: [number, number];
			a: ScreenPoint;
			b: ScreenPoint;
			nueva: BattlefieldView;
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
			gesture = { vista: viewRef.current, ids: [ia, ib], a, b, nueva: viewRef.current };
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
			const c = baseRef.current.campo;
			gesture.nueva = twoFingerView(
				{ vista: gesture.vista, a: gesture.a, b: gesture.b },
				{ a, b },
				c.w,
				c.h,
			);
			if (battlefieldLayer.current) {
				battlefieldLayer.current.style.transform = transformBetween(gesture.vista, gesture.nueva);
			}
		};
		const onRelease = (e: PointerEvent) => {
			if (!fingers.current.delete(e.pointerId)) return;
			if (!gesture?.ids.includes(e.pointerId)) return;
			const next = gesture.nueva;
			gesture = null;
			// The cards are repositioned to their new place at once, without sliding.
			const p = useScreen.getState();
			p.setRedimensionando(true);
			window.setTimeout(() => useScreen.getState().setRedimensionando(false), 200);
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
		if (c.zona.tipo === "de" && c.zona.zona === "campo") void op.tap(c.id);
		else if (c.zona.tipo === "de" && c.zona.zona === "mano") {
			void moveCards([c.id], destination("campo", positions.arriba, c.dueno));
		} else if (c.zona.tipo === "de" && OPENABLE_ZONES.includes(c.zona.zona)) {
			// With a finger there is no double click on the zone: two taps on its top card open it.
			useScreen.getState().abrir({ tipo: "zona", jugador: c.zona.jugador, zona: c.zona.zona });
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
				m.alternar(c.id);
				return;
			}
			// The pressed one goes first: it is the one the pointer carries.
			const ids = m.seleccion.includes(c.id)
				? [c.id, ...m.seleccion.filter((x) => x !== c.id)]
				: [c.id];
			if (!m.seleccion.includes(c.id)) m.seleccionar([c.id]);
			const onBattlefield = c.zona.tipo === "de" && c.zona.zona === "campo";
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
			detector?.empezar(e.clientX, e.clientY);
			// With the mouse, holding (Settings > Table) opens the card's menu.
			let holdTimer: number | undefined;
			if (!byTouch && useUi.getState().mesa.clicSostenido) {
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
				detector?.cancelar();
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
				useScreen.getState().setArrastre(null);
				vivo.cursor(
					boardOf(useTable.getState()),
					pxToPos(layoutRef.current.campo, last.x, last.y),
					true,
				);
			};
			cancelGesture.current = cancel;
			const handlePointerMove = (ev: PointerEvent) => {
				detector?.mover(ev.clientX, ev.clientY);
				if (useNet.getState().papel === "espectador") return; // is not dragged
				if (othersBattlefield(useTable.getState(), c)) return; // nor what I do not control
				const p = point(ev);
				last = p;
				if (!started && !exceedsThreshold(p.x - p0.x, p.y - p0.y, kind)) return;
				if (!started && onBattlefield) {
					const table = useTable.getState();
					const battlefieldCards = cardsIn(table, zoneOf(boardOf(table), "campo"));
					const all = withOthersCards(battlefieldCards, table.cartas);
					together = followers(ids, battlefieldSpots(all, table.cartas, layoutRef.current).hijas);
				}
				started = true;
				detector?.cancelar();
				window.clearTimeout(holdTimer);
				// Over the network, the others see the card move (20 per second).
				vivo.sendDrag(
					boardOf(useTable.getState()),
					ids,
					pxToPos(layoutRef.current.campo, p.x, p.y),
				);
				useScreen.getState().setArrastre({
					ids,
					desde: onBattlefield
						? "campo"
						: c.zona.tipo === "de" && c.zona.zona === "mano"
							? "mano"
							: "zona",
					x: p.x,
					y: p.y,
					x0: p0.x,
					y0: p0.y,
					con: together,
				});
			};
			const handlePointerUp = (ev: PointerEvent) => {
				finish();
				const wasCarrying = useScreen.getState().arrastre;
				useScreen.getState().setArrastre(null);
				if (!started) {
					// A tap (not a long press, which already opened the menu): reads it enlarged
					// and, two in a row, is the double click.
					if (byTouch && !isLongPress) {
						useTable.getState().setSobre(c.id);
						if (doubleTap.current.toque(c.id, performance.now(), ev.clientX, ev.clientY)) {
							onDoubleClick(c);
						}
					}
					return;
				}
				// The card is no longer shown in flight; the cursor remains.
				const f = point(ev);
				vivo.cursor(boardOf(useTable.getState()), pxToPos(layoutRef.current.campo, f.x, f.y), true);
				// Where they were, so as not to paint them there while the move arrives nor animate
				// them again from there: the card moves and ends up where it should.
				const before = useTable.getState().cartas;
				const origins: Record<number, Origin> = {};
				for (const id of ids) {
					const card = before[id];
					if (card) origins[id] = originOf(card);
				}
				const destination = drop(ids, f, p0, onBattlefield, layoutRef.current, ev.shiftKey);
				if (destination) {
					markDragged([...ids, ...together]);
					useLive.getState().soltar(origins, performance.now());
					// It stays painted where it was dropped until it reaches its place: it neither
					// disappears for a moment nor appears in the previous one.
					if (wasCarrying) {
						useScreen.getState().setArrastre({
							...wasCarrying,
							x: f.x,
							y: f.y,
							soltado: true,
							alCampo: destination.alCampo,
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
		if (useScreen.getState().modo) {
			useScreen.getState().setModo(null);
			return;
		}
		const p0 = point(e);
		const isAdditive = e.ctrlKey || e.metaKey || e.shiftKey;
		if (!isAdditive) useTable.getState().seleccionar([]);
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
			const inner = cardsIn(m, zoneOf(me, "campo")).filter((id) => {
				const pos = m.cartas[id]?.pos;
				if (!pos) return false;
				const c = posToPx(layoutRef.current.campo, pos);
				return c.x >= r.x && c.x <= r.x + r.w && c.y >= r.y && c.y <= r.y + r.h;
			});
			m.seleccionar(isAdditive ? [...new Set([...m.seleccion, ...inner])] : inner);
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
			if (useScreen.getState().arrastre) return;
			const r = el.getBoundingClientRect();
			const battlefield = layoutRef.current.campo;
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
			if (useNet.getState().papel === "espectador") return; // whoever is watching does not play
			if (useScreen.getState().dialogo || document.querySelector('[role="dialog"]')) return;
			if (document.querySelector('[role="menu"]')) return;
			// Esc, besides clearing the selection, shows the whole battlefield again.
			if (e.key === "Escape") setView(FULL_VIEW);
			const m = useTable.getState();
			const card = m.sobre ?? (m.seleccion.length > 0 ? (m.seleccion[0] ?? null) : null);
			// On someone else's protected battlefield, no shortcut: the engine would reject it without
			// it being visible why (with the mouse, its menu only lets you look or take control).
			const viewCard = card === null ? undefined : m.cartas[card];
			if (viewCard && othersBattlefield(m, viewCard)) return;
			const overLibrary = useScreen.getState().zonaSobre === "biblioteca";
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
	const visible = layout.visible ?? layout.campo;
	// With zoom (or while moving it) the cards are clipped to the battlefield area.
	const clip = liveGesture || !isFullView(view);
	const clipId = clip ? polygonOf(visible) : undefined;

	return (
		<div
			ref={stage}
			className="relative size-full touch-none overflow-hidden select-none"
			data-tutorial="mesa-tablero"
		>
			{/* Until its size is known, there is nothing to place (nor to slide from 0×0). */}
			{size.w > 0 && size.h > 0 && (
				<>
					<PlaymatLayer tapete={playmat} deckId={deckId} />
					<BattlefieldMenu jugador={me} posicion={() => menuPos.current}>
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
								menuPos.current = pxToPos(layout.campo, p.x, p.y);
							}}
							data-tutorial="mesa-campo"
						/>
					</BattlefieldMenu>
					<Clipped recorte={clipId} z={5000}>
						<Markers campo={layout.campo} />
					</Clipped>
					{/* The battlefield cards, in a sizeless layer that is clipped (with zoom) and
						    transformed (while moving with two fingers). Without zoom it does nothing. */}
					<div
						className="absolute top-0 left-0 z-[1] size-0"
						style={clipId ? { clipPath: clipId } : undefined}
					>
						<div ref={battlefieldLayer} className="absolute top-0 left-0 size-0 origin-top-left">
							<BattlefieldLayer disp={layout} alPulsar={onPress} alDobleClic={onDoubleClick} />
						</div>
					</div>
					<StackLayer disp={base} alPulsar={onPress} />
					{!liveGesture && (
						<Clipped recorte={clipId} z={6000}>
							<Arrows disp={layout} />
						</Clipped>
					)}
					<HandLayer disp={layout} alPulsar={onPress} alDobleClic={onDoubleClick} />
					<Zones disp={layout} alPulsar={onPress} />
					<GhostLifePanel />
					<LooseNotes />
					<Clipped recorte={clipId} z={8500}>
						<LiveGhosts disp={layout} />
					</Clipped>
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
					{mode && (
						<div className="pointer-events-none absolute top-14 left-1/2 -translate-x-1/2 rounded-full bg-primary px-3 py-1 text-xs text-primary-foreground shadow">
							{mode.tipo === "adjuntar"
								? isTouch
									? t("Choose the card to attach to (tap an empty spot to cancel)")
									: t("Choose the card to attach to (Esc to cancel)")
								: mode.tipo === "nota"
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

/** What happens when the dragged items are dropped. */
function drop(
	ids: CardId[],
	p: { x: number; y: number },
	p0: { x: number; y: number },
	fromBattlefield: boolean,
	layout: BoardLayout,
	toBottom: boolean,
): { alCampo: boolean } | null {
	const d = dropDestination(layout, p.x, p.y, toBottom);
	if (!d) return null;
	const m = useTable.getState();
	const me = boardOf(m);
	const toBattlefield = d.zona.tipo === "de" && d.zona.zona === "campo";
	if (d.zona.tipo === "de" && d.zona.zona === "campo" && d.sitio.tipo === "enCampo") {
		if (fromBattlefield) {
			// Each one to its place, keeping the distances, in a single event:
			// they arrive together and an "undo" returns them together.
			const dx = p.x - p0.x;
			const dy = p.y - p0.y;
			const cards: [CardId, Pos][] = [];
			for (const id of ids) {
				const pos = m.cartas[id]?.pos;
				if (!pos) continue;
				const c = posToPx(layout.campo, pos);
				cards.push([id, pxToPos(layout.campo, c.x + dx, c.y + dy)]);
			}
			if (cards.length === 1 && cards[0])
				void moveCards([cards[0][0]], destination("campo", positions.campo(cards[0][1]), me));
			else if (cards.length > 1) void place(cards, me);
			return { alCampo: toBattlefield };
		}
		void moveCards(ids, { ...d, jugador: me });
		return { alCampo: toBattlefield };
	}
	// To the hand from the hand: it does not move (the order of the hand is screen-only).
	const start = m.cartas[ids[0] ?? -1]?.zona;
	if (
		d.zona.tipo === "de" &&
		start?.tipo === "de" &&
		start.zona === d.zona.zona &&
		d.zona.zona !== "biblioteca"
	) {
		return null;
	}
	void moveCards(ids, d);
	return { alCampo: toBattlefield };
}

/**
 * The background playmat. Mine is read from the settings (the deck's or the
 * general one), with its veil and blur, and is reread when changed mid-game;
 * if there is none, the one from the view (prepared at the start).
 */
/** The saved playmat of each deck, read once per app session. */
const LOADED_PLAYMATS: Record<string, TapeteGuardado | null> = {};
/** The playmats already painted once: on return, without a fade. */
const PAINTED_PLAYMATS = new Set<string>();

function PlaymatLayer({
	tapete: playmat,
	deckId,
}: {
	tapete: import("@/bindings/ImageRef").ImageRef | null;
	deckId: string | null;
}) {
	const version = useScreen((s) => s.tapeteCambiado);
	// The last thing read for each deck: when switching boards, the new deck's one
	// shows right away (or, if never read, none) instead of leaving the previous
	// deck's one for an instant until its own arrives. It comes from what has already
	// been read in this session (`LOADED_PLAYMATS`): remounting the board does not
	// make it flicker.
	const [loadedMats, setLoadedMatsState] = useState<Record<string, TapeteGuardado | null>>(() => ({
		...LOADED_PLAYMATS,
	}));
	const setLoadedMats = (
		f: (l: Record<string, TapeteGuardado | null>) => Record<string, TapeteGuardado | null>,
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
			let t: TapeteGuardado | null = null;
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
	const veil = own ? own.velo / 100 : 0.35;
	return (
		<div className="pointer-events-none absolute inset-0 overflow-hidden bg-gradient-to-b from-background to-muted/40">
			{url && (
				<img
					src={url}
					alt=""
					decoding="async"
					onLoad={() => {
						PAINTED_PLAYMATS.add(url);
						setLoaded(url);
					}}
					className={cn(
						"size-full object-cover transition-opacity duration-300",
						loaded === url || PAINTED_PLAYMATS.has(url) ? "opacity-100" : "opacity-0",
					)}
					style={
						own?.desenfoque ? { filter: `blur(${own.desenfoque}px)`, scale: "1.05" } : undefined
					}
					draggable={false}
				/>
			)}
			<div className="absolute inset-0 bg-black" style={{ opacity: veil }} />
		</div>
	);
}

/** The cards of my battlefield, with their attachments peeking out and the stacks together. */
function BattlefieldLayer({
	disp: layout,
	alPulsar: onPress,
	alDobleClic: onDoubleClick,
}: {
	disp: BoardLayout;
	alPulsar: PressHandler;
	alDobleClic: (c: CardView) => void;
}) {
	const me = useTable(boardOf);
	const ids = useTable((s) => cardsIn(s, zoneOf(me, "campo")));
	const cards = useTable((s) => s.cartas);
	const { w, h } = layout.carta;
	// The attached and stacked ones, next to their card (also those hanging from it
	// from someone else's battlefield).
	const all = withOthersCards(ids, cards);
	const { puestos: spots } = battlefieldSpots(all, cards, layout);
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
						alPulsar={onPress}
						alDobleClic={onDoubleClick}
					/>
				);
			})}
		</>
	);
}

/** The stack, on the left: the top one, first in the list. */
function StackLayer({
	disp: layout,
	alPulsar: onPress,
}: {
	disp: BoardLayout;
	alPulsar: PressHandler;
}) {
	const { t } = useLang();
	const mobile = useMobileTable();
	const ids = useTable((s) => cardsIn(s, sharedZone("pila")));
	if (ids.length === 0) return null;
	const { w, h } = layout.cartaPequena;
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
				height: Math.min(layout.campo.h - 70, 24 + top.length * (h * 0.45) + h * 0.55),
			}}
			data-tutorial="mesa-pila"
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
					alPulsar={onPress}
					insignias={false}
				/>
			))}
		</div>
	);
}

/** The hand in a fan. */
function HandLayer({
	disp: layout,
	alPulsar: onPress,
	alDobleClic: onDoubleClick,
}: {
	disp: BoardLayout;
	alPulsar: PressHandler;
	alDobleClic: (c: CardView) => void;
}) {
	const { t } = useLang();
	const me = useTable(boardOf);
	const all = useTable((s) => cardsIn(s, zoneOf(me, "mano")));
	// In a local game, the hand of whoever does not have the turn is not shown.
	const online = useNet((s) => s.papel !== null);
	const shown = useScreen((s) => s.manoMostrada);
	const isPrivate = useTable((s) => handHiddenByTurn(s, me, online, shown));
	const name = useTable((s) => s.jugadores[me]?.nombre ?? "");
	const ids = isPrivate ? NONE : all;
	// Someone else's hand (over the network): only how many, face down.
	const hiddenCount = useTable((s) =>
		s.zonas[`${me}:mano`]?.cartas == null ? countIn(s, zoneOf(me, "mano")) : 0,
	);
	const totalHidden = hiddenCount + (isPrivate ? all.length : 0);
	const cardBack = useTable((s) => s.jugadores[me]?.dorso ?? null);
	// From someone else's hand, the ones I know (looked at, shown) go face up in their place.
	const visibleItems = useTable((s) => s.zonas[`${me}:mano`]?.visibles ?? NO_VISIBLE);
	const isOthers = useTable((s) => s.yo !== null && s.yo !== me);
	const knownCards = new Map(hiddenCount > 0 && !isPrivate ? visibleItems : []);
	const { w, h } = layout.cartaPequena;
	const n = ids.length + totalHidden;
	const pos = fan(layout.mano, n, { w, h });
	// The 3D effect: the hand, tilted over the table and with its shadow on the playmat.
	const depth = useUi((s) => s.mesa.efecto3d);
	const preset3d = useUi((s) => PRESETS_3D[s.mesa.intensidad3d] ?? PRESETS_3D.media);
	return (
		<>
			<div
				className="pointer-events-none absolute text-center text-[11px] text-white/80"
				style={{ left: layout.mano.x, width: layout.mano.w, top: layout.mano.y - 14 }}
				data-tutorial="mesa-mano"
			>
				{n === 1 ? t("One card in hand") : t("{n} cards in hand", { n })}
			</div>
			{isPrivate && (
				// The curtain: whoever responds outside their turn uncovers their hand.
				<button
					type="button"
					className="absolute flex items-center justify-center gap-1.5 rounded-md border border-dashed border-white/40 bg-black/55 text-xs font-medium text-white backdrop-blur-sm hover:bg-black/70"
					style={{
						left: layout.mano.x,
						top: layout.mano.y,
						width: layout.mano.w,
						height: layout.mano.h,
						zIndex: 5000,
					}}
					onClick={() => useScreen.getState().mostrarMano(me)}
				>
					<Icon icon="lucide:eye" className="size-4" />
					{t("{nombre}'s hand: click to see it", { nombre: name })}
				</button>
			)}
			{isOthers && (
				<OtherHandMenu jugador={me}>
					<div
						className="absolute"
						style={{
							left: layout.mano.x,
							top: layout.mano.y,
							width: layout.mano.w,
							height: layout.mano.h,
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
						giro={p.giro}
						z={1000 + i}
						alPulsar={onPress}
						alDobleClic={onDoubleClick}
						insignias={false}
						levantar
						profundidad={depth}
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
							transform: `rotate(${p.giro}deg)`,
							zIndex: 1000 + i,
							...(depth ? handVars(preset3d) : null),
						}}
					>
						<div className={cn("size-full rounded-carta", depth && HAND_3D)}>
							{cardBack ? <CardImage imagen={cardBack} ancho={244} /> : <GenericCardBack />}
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
						giro={p.giro}
						z={1000 + i}
						alPulsar={onPress}
						alDobleClic={onDoubleClick}
						insignias={false}
						levantar
						profundidad={depth}
					/>
				);
			})}
		</>
	);
}

/** Library, graveyard, exile, command and sideboard. */
function Zones({ disp: layout, alPulsar: onPress }: { disp: BoardLayout; alPulsar: PressHandler }) {
	const { t } = useLang();
	const me = useTable(boardOf);
	const library = useTable((s) => s.zonas[`${me}:biblioteca`]);
	const cardBack = useTable((s) => s.jugadores[me]?.dorso ?? null);
	// The top one is painted face up if the game is played that way or if it has just
	// been revealed; looking at it (scry, look) does not turn it face up on the table.
	const topCard = useTable((s) => revealedTopCard(s, me));
	const libraryTopId = topCard?.id ?? null;
	// Revealed to everyone (not because of playing that way): its owner can stop revealing
	// it with the button (the engine does not let others cover it). With a finger there is no
	// button: on such a small card it would cover the magnifier; it stays in the library
	// menu (long press).
	const mine = useTable((s) => s.yo === me);
	const { tactil: isTouch } = useFormFactor();
	const isTopRevealed = (topCard?.revelada ?? false) && mine && !isTouch;
	const z = layout.zonas;
	// Reading the revealed top card enlarged: with the mouse, on hover; with a finger, a tap
	// on its magnifier button (tapping the library draws).
	const enlargeTop = useEnlarge(libraryTopId, false);
	// With the zones shrunk (the phone in portrait, or a small board of a grid of 4) the
	// name does not fit: smaller text and an ellipsis; this way neighboring labels do not overlap.
	const zone = (r: Rect, name: string, child: React.ReactNode, n: number, onView?: () => void) => {
		const narrow = r.w < 64;
		return (
			<div
				className="absolute flex flex-col items-center"
				style={{ left: r.x, top: r.y - 16, width: r.w, height: r.h + 16 }}
			>
				{onView && isTouch ? (
					// With a finger there is no double click: tapping the zone name opens it (with the
					// mouse, as always, the double click on the zone).
					<button
						type="button"
						onClick={onView}
						className={cn(
							"relative h-4 max-w-full truncate text-[10px] text-white/80 underline decoration-dotted before:absolute before:-inset-x-1 before:-inset-y-3 before:content-['']",
							narrow && "text-[9px]",
						)}
					>
						{name}
						{n > 0 ? ` · ${n}` : ""}
					</button>
				) : (
					<span
						className={cn(
							"h-4 max-w-full truncate text-[10px] text-white/80",
							narrow && "text-[9px]",
						)}
					>
						{name}
						{n > 0 ? ` · ${n}` : ""}
					</span>
				)}
				<div className="relative w-full flex-1 rounded-carta border border-dashed border-white/25 bg-black/20">
					{child}
				</div>
			</div>
		);
	};
	return (
		<>
			<LibraryMenu jugador={me}>
				<div
					// touch: the zone under the mouse is only for the keyboard shortcuts; the revealed
					// top card is read with the magnifier below.
					onPointerEnter={(e) => {
						useScreen.getState().setZonaSobre("biblioteca");
						// The revealed one is read enlarged, like any card on the table.
						enlargeTop?.onPointerEnter(e);
					}}
					// touch: ditto.
					onPointerLeave={(e) => {
						useScreen.getState().setZonaSobre(null);
						enlargeTop?.onPointerLeave(e);
					}}
					// Clicking your own draws; someone else's does nothing by accident (it goes through the menu).
					onClick={() => me === useTable.getState().yo && void op.drawCards()}
					className="cursor-pointer"
					data-tutorial="mesa-biblioteca"
				>
					{zone(
						z.biblioteca,
						t("Library"),
						(library?.cuantas ?? 0) > 0 &&
							(libraryTopId !== null ? (
								<>
									<LooseCard id={libraryTopId} />
									<button
										type="button"
										aria-label={t("Read the top card large")}
										onPointerDown={(e) => e.stopPropagation()}
										onClick={(e) => {
											e.stopPropagation();
											useTable.getState().setSobre(libraryTopId);
										}}
										data-lee=""
										className="absolute top-1 left-1 hidden size-6 items-center justify-center rounded-full bg-black/75 text-white ring-1 ring-white/40 before:absolute before:-inset-2 before:content-[''] [[data-tactil]_&]:flex"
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
													void op.performFor(me, { que: "ocultarArriba", n: 1 });
												}}
												className="absolute top-1 right-1 flex size-6 items-center justify-center rounded-full bg-black/75 text-white ring-1 ring-white/40 hover:bg-primary"
											>
												<Icon icon="lucide:eye-off" className="size-3.5" />
											</button>
										</WithTooltip>
									)}
								</>
							) : cardBack ? (
								<CardImage imagen={cardBack} ancho={244} />
							) : (
								<GenericCardBack />
							)),
						library?.cuantas ?? 0,
					)}
				</div>
			</LibraryMenu>
			<ZoneTop
				disp={layout}
				zona="cementerio"
				nombre={t("Graveyard")}
				r={z.cementerio}
				alPulsar={onPress}
				hacerZona={zone}
			/>
			<ZoneTop
				disp={layout}
				zona="exilio"
				nombre={t("Exile")}
				r={z.exilio}
				alPulsar={onPress}
				hacerZona={zone}
			/>
			<ZoneTop
				disp={layout}
				zona="mando"
				nombre={t("Command zone")}
				r={z.mando}
				alPulsar={onPress}
				hacerZona={zone}
			/>
			{z.banquillo.w > 0 && (
				<ZoneTop
					disp={layout}
					zona="banquillo"
					nombre={t("Sideboard")}
					r={z.banquillo}
					alPulsar={onPress}
					hacerZona={zone}
				/>
			)}
		</>
	);
}

/** A card simply painted (the revealed top card of the library). */
function LooseCard({ id }: { id: CardId }) {
	const c = useTable((s) => s.cartas[id]);
	if (!c) return null;
	return <CardImage imagen={visibleFace(c)} ancho={244} nombre={c.origen?.nombre} />;
}

/** Graveyard, exile and command: the top one, which can be dragged. */
function ZoneTop({
	zona: zone,
	nombre: name,
	r,
	alPulsar: onPress,
	hacerZona: renderZone,
}: {
	disp: BoardLayout;
	zona: "cementerio" | "exilio" | "mando" | "banquillo";
	nombre: string;
	r: Rect;
	alPulsar: PressHandler;
	hacerZona: (
		r: Rect,
		name: string,
		child: React.ReactNode,
		n: number,
		onView?: () => void,
	) => React.ReactNode;
}) {
	const me = useTable(boardOf);
	const v = useTable((s) => s.zonas[`${me}:${zone}`]);
	const ids = v?.cartas ?? [];
	const top = ids[ids.length - 1];
	const show = () => useScreen.getState().abrir({ tipo: "zona", jugador: me, zona: zone });
	return (
		<ZoneMenu zona={zone} jugador={me}>
			<div onDoubleClick={show} data-tutorial={`mesa-${zone}`}>
				{/* With a finger there is no double click: tapping the zone name opens it. */}
				{renderZone(
					r,
					name,
					zone === "banquillo"
						? (v?.cuantas ?? 0) > 0 && (
								<button
									type="button"
									onClick={show}
									className="flex size-full items-center justify-center"
								>
									<Icon icon="lucide:layers" className="size-6 text-white/60" />
								</button>
							)
						: top !== undefined && (
								<TableCardView
									id={top}
									x={r.w / 2}
									y={r.h / 2}
									w={r.w}
									h={r.h}
									z={1}
									alPulsar={onPress}
									insignias={false}
								/>
							),
					v?.cuantas ?? 0,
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
	recorte: clipId,
	z,
	children,
}: {
	recorte: string | undefined;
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

function Markers({ campo: battlefield }: { campo: Rect }) {
	const me = useTable(boardOf);
	const { t } = useLang();
	const markers = useTable((s) => s.general?.bolitas ?? NONE);
	const side = { S: 12, M: 18, L: 26 };
	return (
		<>
			{markers
				.filter((b) => b.campoDe === me)
				.map((b) => {
					const p = posToPx(battlefield, b.pos);
					const d = side[b.tamano];
					return (
						<button
							key={b.id}
							type="button"
							aria-label={t("Remove the marker (double tap)")}
							onDoubleClick={() => void perform({ que: "quitarBolita", id: b.id })}
							onPointerUp={(e) => {
								if (hasHover(e.pointerType)) return;
								if (markerDoubleTap.toque(b.id, e.timeStamp, e.clientX, e.clientY)) {
									void perform({ que: "quitarBolita", id: b.id });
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
	const a = useScreen((s) => s.arrastre);
	const cards = useTable((s) => s.cartas);
	const me = useTable(boardOf);
	const battlefieldCards = useTable((s) => cardsIn(s, zoneOf(me, "campo")));
	const quality = useUi((s) => s.mesa.calidad);
	// The 3D effect: what is carried lifts and tilts with the movement (`depth.ts`).
	const effect3d = useUi((s) => s.mesa.efecto3d);
	const reduceMotion = useNoAnimations();
	const in3d = effect3d && !reduceMotion;
	const preset3d = useUi((s) => PRESETS_3D[s.mesa.intensidad3d] ?? PRESETS_3D.media);
	const layer = useRef<HTMLDivElement>(null);
	useTilt(layer, a?.x ?? 0, a?.y ?? 0, a !== null && !a.soltado, in3d && a !== null, preset3d);
	// Already dropped, once they have all arrived it is removed in the same frame in
	// which the real ones (and their attachments) take their place; if the move does
	// not arrive, after a while.
	useLayoutEffect(() => {
		if (!a?.soltado) return;
		const arrived = a.ids.every((id) => {
			const c = cards[id];
			const s = useLive.getState().soltadas[id];
			return !c || !s || !dropStillHolds(s, c);
		});
		if (arrived) {
			useScreen.getState().setArrastre(null);
			return;
		}
		const t = window.setTimeout(() => useScreen.getState().setArrastre(null), DROP_MS);
		return () => window.clearTimeout(t);
	}, [a, cards]);
	if (!a) return null;
	const dx = a.x - a.x0;
	const dy = a.y - a.y0;
	const { w, h } = a.desde === "campo" || a.alCampo ? layout.carta : layout.cartaPequena;
	const width = a.desde === "campo" || a.alCampo ? cardImageWidth(w, quality) : 244;
	// What is attached to what is carried goes with it, behind, with its same battlefield geometry.
	const { puestos: spots } = battlefieldSpots(
		a.con.length > 0 ? withOthersCards(battlefieldCards, cards) : [],
		cards,
		layout,
	);
	return (
		<div ref={layer} className="pointer-events-none absolute inset-0" style={{ zIndex: 9000 }}>
			{a.con.map((id) => {
				const c = cards[id];
				const p = spots.get(id);
				if (!c || !p) return null;
				// Its card dropped and already in place: the real ones take the place of these.
				if (a.soltado) {
					const parent = c.adjuntaA ?? c.agrupadaBajo;
					const parentCard = parent === null ? undefined : cards[parent];
					const s = parent === null ? undefined : useLive.getState().soltadas[parent];
					if (!parentCard || !s || !dropStillHolds(s, parentCard)) return null;
				}
				return (
					<div
						key={id}
						className={cn(
							"absolute top-0 left-0 will-change-transform",
							// With the 3D effect it is opaque: the shadow lifts it, not transparency.
							!a.soltado && !in3d && "opacity-90 shadow-2xl",
						)}
						style={{
							width: w,
							height: h,
							transform: `translate(${p.x + dx - w / 2}px, ${p.y + dy - h / 2}px) rotate(${c.girada ? 90 : 0}deg)`,
						}}
					>
						<Lifted en3d={in3d}>
							<CardImage imagen={visibleFace(c)} ancho={cardImageWidth(w, quality)} />
						</Lifted>
					</div>
				);
			})}
			{a.ids.map((id, i) => {
				const c = cards[id];
				if (!c) return null;
				// Dropped and already in place: the real one takes this one's place, in the same frame.
				if (a.soltado) {
					const s = useLive.getState().soltadas[id];
					if (!s || !dropStillHolds(s, c)) return null;
				}
				const center =
					a.desde === "campo" && c.pos
						? posToPx(layout.campo, c.pos)
						: { x: a.x0 + i * 12, y: a.y0 + i * 6 };
				return (
					<div
						key={id}
						className={cn(
							"absolute top-0 left-0 will-change-transform",
							// With the 3D effect it is opaque: the shadow lifts it, not transparency.
							!a.soltado && !in3d && "opacity-90 shadow-2xl",
						)}
						style={{
							width: w,
							height: h,
							transform: `translate(${center.x + dx - w / 2}px, ${center.y + dy - h / 2}px) rotate(${c.girada ? 90 : 0}deg)`,
						}}
					>
						<Lifted en3d={in3d}>
							<CardImage imagen={visibleFace(c)} ancho={width} />
						</Lifted>
					</div>
				);
			})}
		</div>
	);
}

/** With the 3D effect, the carried card with its perspective, tilt and shadow. */
function Lifted({ en3d: in3d, children }: { en3d: boolean; children: React.ReactNode }) {
	if (!in3d) return children;
	return (
		<div className="size-full rounded-carta" style={LIFTED_STYLE}>
			{children}
		</div>
	);
}
