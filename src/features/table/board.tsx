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

/** Cuánto se mantiene pulsada una carta con el ratón para abrir su menú (si está activado), en ms. */
const LONG_CLICK_MS = 500;
/** Las zonas que se abren con un doble clic (o doble toque). */
const OPENABLE_ZONES: Zone[] = ["cementerio", "exilio", "mando", "banquillo"];
/** Sin cartas conocidas en una zona oculta (una referencia estable para el store). */
const NO_VISIBLE: [number, CardId][] = [];

/**
 * **El tablero del jugador** (`capturas/pablo/00.jpg`): el tapete de fondo,
 * el campo libre, la mano en abanico abajo y las zonas a la derecha. Lleva
 * también el arrastre (eventos de puntero propios: la mesa es posición
 * libre con animación entre zonas, no listas ordenadas), el recuadro de
 * selección y los atajos de teclado.
 *
 * **Con el dedo** (plan del móvil, M3.9): un gesto por elemento. Sobre una
 * carta, moverse más de 8 px la arrastra, mantenerla quieta 500 ms abre su
 * menú, un toque la lee en grande y dos toques son el doble clic. En un hueco
 * del campo, un dedo hace el recuadro. Dos dedos mueven el campo y lo
 * acercan (`gestos.ts`): mientras se mueven solo se transforma la capa del
 * campo y al soltar se recoloca todo con el zoom nuevo.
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
	// El zoom y el corrimiento del campo (solo con dos dedos), y si hay un gesto en marcha.
	const [view, setView] = useState<BattlefieldView>(FULL_VIEW);
	const [liveGesture, setLiveGesture] = useState(false);
	const battlefieldLayer = useRef<HTMLDivElement>(null);
	// Los dedos que tocan ahora (por id de puntero) y lo que cancela el gesto de uno solo.
	const fingers = useRef(new Map<number, ScreenPoint>());
	const cancelGesture = useRef<(() => void) | null>(null);
	const doubleTap = useRef(createDoubleTap());

	// Medido antes del primer pintado: sin él, el primer fotograma reparte las
	// cartas en un tablero de 0×0 y todas entran deslizándose desde la esquina.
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
	// Con zoom, `campo` es el campo ampliado y `visible` lo que se ve (`gestos.ts`).
	const layout = useMemo(() => withView(base, view), [base, view]);
	const layoutRef = useRef(layout);
	layoutRef.current = layout;
	const baseRef = useRef(base);
	baseRef.current = base;
	const viewRef = useRef(view);
	viewRef.current = view;

	// Otro tablero, otro campo: se vuelve a verlo entero. Y si cambia de tamaño, no deja huecos.
	useEffect(() => setView(FULL_VIEW), [me]);
	useEffect(() => {
		setView((v) => (isFullView(v) ? v : clampView(v, base.campo.w, base.campo.h)));
	}, [base.campo.w, base.campo.h]);
	// La vista nueva ya está pintada: fuera el transform provisional del gesto.
	useLayoutEffect(() => {
		if (battlefieldLayer.current) battlefieldLayer.current.style.transform = "";
	}, [view]);

	/** El punto del puntero relativo al tablero. */
	const point = useCallback((e: { clientX: number; clientY: number }) => {
		const r = stage.current?.getBoundingClientRect();
		return { x: e.clientX - (r?.left ?? 0), y: e.clientY - (r?.top ?? 0) };
	}, []);

	// ── Dos dedos: mover y acercar el campo ──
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
			// El segundo dedo anula lo que hiciera el primero sobre una carta o el campo.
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
			// Las cartas se recolocan de golpe en su sitio nuevo, sin deslizarse.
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
			// Con el dedo no hay doble clic en la zona: dos toques en su carta de arriba la abren.
			useScreen.getState().abrir({ tipo: "zona", jugador: c.zona.jugador, zona: c.zona.zona });
		}
	}, []);

	// ── Pulsar y arrastrar una carta ──
	const onPress: PressHandler = useCallback(
		(e, c) => {
			if (e.button !== 0) return;
			e.stopPropagation();
			// Con dos dedos no se toca ninguna carta: es mover el campo.
			if (e.pointerType === "touch" && fingers.current.size > 1) return;
			const m = useTable.getState();
			// Alt + clic: un aro de aviso sobre la carta, en todas las pantallas (en red).
			if (e.altKey) {
				vivo.sendPing(c.id, null);
				return;
			}
			// Elegir objetivo (adjuntar, flecha).
			if (chooseCard(c, t)) return;
			if (e.ctrlKey || e.metaKey || e.shiftKey) {
				m.alternar(c.id);
				return;
			}
			// La que se pulsa va la primera: es la que se lleva el puntero.
			const ids = m.seleccion.includes(c.id)
				? [c.id, ...m.seleccion.filter((x) => x !== c.id)]
				: [c.id];
			if (!m.seleccion.includes(c.id)) m.seleccionar([c.id]);
			const onBattlefield = c.zona.tipo === "de" && c.zona.zona === "campo";
			const p0 = point(e);
			const kind = e.pointerType;
			// El lápiz tiene «encima» y doble clic nativo (`carta-mesa.tsx`): va como el ratón.
			const byTouch = !hasHover(kind);
			let started = false;
			// Lo adjunto a lo que se lleva (equipos, auras, montones) se lleva con ello.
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
			// Con el dedo: quieto 500 ms (sin moverse más de 8 px) abre el menú.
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
			// Con el ratón, mantener pulsado (Ajustes > Mesa) abre el menú de la carta.
			let holdTimer: number | undefined;
			if (!byTouch && useUi.getState().mesa.clicSostenido) {
				const { clientX, clientY } = e;
				holdTimer = window.setTimeout(() => {
					window.removeEventListener("pointermove", handlePointerMove);
					window.removeEventListener("pointerup", handlePointerUp);
					// Soltar el botón no elige la opción que quede debajo del menú.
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
			// Un segundo dedo, o que el sistema se quede con el gesto: se deja todo como estaba.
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
				if (useNet.getState().papel === "espectador") return; // no se arrastra
				if (othersBattlefield(useTable.getState(), c)) return; // ni lo que no controlo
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
				// En red, los demás ven la carta moverse (20 por segundo).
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
					// Un toque (no una pulsación larga, que ya abrió el menú): la lee en
					// grande y, dos seguidos, es el doble clic.
					if (byTouch && !isLongPress) {
						useTable.getState().setSobre(c.id);
						if (doubleTap.current.toque(c.id, performance.now(), ev.clientX, ev.clientY)) {
							onDoubleClick(c);
						}
					}
					return;
				}
				// La carta deja de verse en vuelo; queda el cursor.
				const f = point(ev);
				vivo.cursor(boardOf(useTable.getState()), pxToPos(layoutRef.current.campo, f.x, f.y), true);
				// Dónde estaban, para no pintarlas ahí mientras llega el movimiento ni
				// animarlas otra vez desde allí: la carta se mueve y acaba donde toca.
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
					// Sigue pintada donde se soltó hasta que llega a su sitio: ni
					// desaparece un momento ni aparece en el de antes.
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

	// ── Recuadro de selección en el campo vacío ──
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
		// Un segundo dedo (es mover el campo) o el sistema se queda con el gesto.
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

	// ── El cursor, para que los demás lo vean (en red) ──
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

	// ── Atajos de teclado ──
	useEffect(() => {
		const handleKey = (e: KeyboardEvent) => {
			const el = e.target as HTMLElement | null;
			if (el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.isContentEditable)) {
				return;
			}
			if (e.altKey) return; // Alt+dígito son los avisos (`chat.tsx`)
			if (useNet.getState().papel === "espectador") return; // quien mira no juega
			if (useScreen.getState().dialogo || document.querySelector('[role="dialog"]')) return;
			if (document.querySelector('[role="menu"]')) return;
			// Esc, además de soltar la selección, vuelve a ver el campo entero.
			if (e.key === "Escape") setView(FULL_VIEW);
			const m = useTable.getState();
			const card = m.sobre ?? (m.seleccion.length > 0 ? (m.seleccion[0] ?? null) : null);
			// Sobre el campo protegido de otro, ningún atajo: el motor lo rechazaría sin que se
			// viera por qué (con el ratón, su menú solo deja mirar o tomar el control).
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
	// Con zoom (o moviéndolo) las cartas se recortan al hueco del campo.
	const clip = liveGesture || !isFullView(view);
	const clipId = clip ? polygonOf(visible) : undefined;

	return (
		<div
			ref={stage}
			className="relative size-full touch-none overflow-hidden select-none"
			data-tutorial="mesa-tablero"
		>
			{/* Hasta saber cuánto mide, nada que colocar (ni que deslizar desde 0×0). */}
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
							// táctil: mantenerlo pulsado abre el menú (el sistema manda el mismo evento).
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
					{/* Las cartas del campo, en una capa sin tamaño que se recorta (con zoom) y
					    se transforma (mientras se mueve con dos dedos). Sin zoom no hace nada. */}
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
							aria-label={t("Ver el campo entero")}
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
									? t("Elige la carta a la que se adjunta (toca el campo vacío para cancelar)")
									: t("Elige la carta a la que se adjunta (Esc para cancelar)")
								: mode.tipo === "nota"
									? isTouch
										? t(
												"Elige la carta del campo a la que se ata la nota (toca el campo vacío para cancelar)",
											)
										: t("Elige la carta del campo a la que se ata la nota (Esc para cancelar)")
									: isTouch
										? t("Elige la carta o el jugador objetivo (toca el campo vacío para cancelar)")
										: t("Elige la carta o el jugador objetivo (Esc para cancelar)")}
						</div>
					)}
				</>
			)}
		</div>
	);
}

/** Lo que pasa al soltar lo arrastrado. */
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
			// Cada una a su sitio, manteniendo las distancias, en un solo evento:
			// llegan juntas y un «deshacer» las devuelve juntas.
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
	// A la mano desde la mano: no se mueve (el orden de la mano es de pantalla).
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
 * El tapete de fondo. El mío se lee de los ajustes (el del deck o el
 * general), con su velo y su desenfoque, y se relee al cambiarlo a media
 * partida; si no hay, el de la vista (el que se preparó al empezar).
 */
/** El tapete guardado de cada deck, leído una vez por sesión de la app. */
const LOADED_PLAYMATS: Record<string, TapeteGuardado | null> = {};
/** Los tapetes que ya se pintaron una vez: al volver, sin fundido. */
const PAINTED_PLAYMATS = new Set<string>();

function PlaymatLayer({
	tapete: playmat,
	deckId,
}: {
	tapete: import("@/bindings/ImageRef").ImageRef | null;
	deckId: string | null;
}) {
	const version = useScreen((s) => s.tapeteCambiado);
	// Lo último que se leyó de cada deck: al cambiar de tablero, el del deck
	// nuevo se ve ya (o, si nunca se leyó, ninguno) en vez de dejar un instante
	// el del deck anterior hasta que llegue el suyo. Sale de lo ya leído en esta
	// sesión (`TAPETES_LEIDOS`): volver a montar el tablero no lo hace parpadear.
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
	// El que ya se pintó: el de ahora entra encima con un fundido, sin hueco.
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
	// Sin deck (el tablero de otro jugador) no se leen mis ajustes: vale el
	// tapete que la partida preparó para él.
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

/** Las cartas de mi campo, con sus adjuntas asomando y los montones juntos. */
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
	// Las adjuntas y las amontonadas, junto a su carta (también las que cuelgan
	// de ella desde el campo de otro).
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

/** La pila, a la izquierda: la de arriba, la primera de la lista. */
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
				// En el móvil, a la derecha de la barra de jugadores.
				mobile && "left-[7.5rem]",
			)}
			style={{
				width: w + 16,
				height: Math.min(layout.campo.h - 70, 24 + top.length * (h * 0.45) + h * 0.55),
			}}
			data-tutorial="mesa-pila"
		>
			<div className="mb-1 text-[10px] font-semibold tracking-wider text-white/80 uppercase">
				{t("Pila")}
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

/** La mano en abanico. */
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
	// En una partida local, la mano de quien no tiene el turno no se enseña.
	const online = useNet((s) => s.papel !== null);
	const shown = useScreen((s) => s.manoMostrada);
	const isPrivate = useTable((s) => handHiddenByTurn(s, me, online, shown));
	const name = useTable((s) => s.jugadores[me]?.nombre ?? "");
	const ids = isPrivate ? NONE : all;
	// La mano de otro (en red): solo cuántas, boca abajo.
	const hiddenCount = useTable((s) =>
		s.zonas[`${me}:mano`]?.cartas == null ? countIn(s, zoneOf(me, "mano")) : 0,
	);
	const totalHidden = hiddenCount + (isPrivate ? all.length : 0);
	const cardBack = useTable((s) => s.jugadores[me]?.dorso ?? null);
	// De la mano de otro, las que conozco (mirada, enseñadas) van boca arriba en su sitio.
	const visibleItems = useTable((s) => s.zonas[`${me}:mano`]?.visibles ?? NO_VISIBLE);
	const isOthers = useTable((s) => s.yo !== null && s.yo !== me);
	const knownCards = new Map(hiddenCount > 0 && !isPrivate ? visibleItems : []);
	const { w, h } = layout.cartaPequena;
	const n = ids.length + totalHidden;
	const pos = fan(layout.mano, n, { w, h });
	// El efecto 3D: la mano, inclinada sobre la mesa y con su sombra en el tapete.
	const depth = useUi((s) => s.mesa.efecto3d);
	const preset3d = useUi((s) => PRESETS_3D[s.mesa.intensidad3d] ?? PRESETS_3D.media);
	return (
		<>
			<div
				className="pointer-events-none absolute text-center text-[11px] text-white/80"
				style={{ left: layout.mano.x, width: layout.mano.w, top: layout.mano.y - 14 }}
				data-tutorial="mesa-mano"
			>
				{n === 1 ? t("Una carta en la mano") : t("{n} cartas en la mano", { n })}
			</div>
			{isPrivate && (
				// La cortina: quien responde fuera de su turno destapa su mano.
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
					{t("Mano de {nombre}: pulsa para verla", { nombre: name })}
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

/** Biblioteca, cementerio, exilio, mando y banquillo. */
function Zones({ disp: layout, alPulsar: onPress }: { disp: BoardLayout; alPulsar: PressHandler }) {
	const { t } = useLang();
	const me = useTable(boardOf);
	const library = useTable((s) => s.zonas[`${me}:biblioteca`]);
	const cardBack = useTable((s) => s.jugadores[me]?.dorso ?? null);
	// La de arriba se pinta boca arriba si se juega así o si se acaba de revelar;
	// mirarla (escrutar, mirar) no la pone boca arriba en la mesa.
	const topCard = useTable((s) => revealedTopCard(s, me));
	const libraryTopId = topCard?.id ?? null;
	// Revelada a todos (no por jugar así): su dueño la puede dejar de revelar con el
	// botón (el motor no deja a otro taparla). Con el dedo el botón no va: en una carta
	// tan pequeña taparía la lupa; queda en el menú de la biblioteca (pulsación larga).
	const mine = useTable((s) => s.yo === me);
	const { tactil: isTouch } = useFormFactor();
	const isTopRevealed = (topCard?.revelada ?? false) && mine && !isTouch;
	const z = layout.zonas;
	// Leer en grande la de arriba revelada: con el ratón, al pasar; con el dedo, un toque
	// en su botón de la lupa (tocar la biblioteca roba).
	const enlargeTop = useEnlarge(libraryTopId, false);
	// Con las zonas encogidas (el móvil de pie, o un tablero pequeño de una rejilla de 4) el
	// nombre no cabe: letra menor y puntos suspensivos; así los rótulos vecinos no se pisan.
	const zone = (r: Rect, name: string, child: React.ReactNode, n: number, onView?: () => void) => {
		const narrow = r.w < 64;
		return (
			<div
				className="absolute flex flex-col items-center"
				style={{ left: r.x, top: r.y - 16, width: r.w, height: r.h + 16 }}
			>
				{onView && isTouch ? (
					// Con el dedo no hay doble clic: tocar el nombre de la zona la abre (con el
					// ratón, como siempre, el doble clic en la zona).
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
					// táctil: la zona bajo el ratón es solo de los atajos de teclado; la carta de
					// arriba revelada se lee con la lupa de abajo.
					onPointerEnter={(e) => {
						useScreen.getState().setZonaSobre("biblioteca");
						// La revelada se lee en grande, como cualquier carta de la mesa.
						enlargeTop?.onPointerEnter(e);
					}}
					// táctil: ídem.
					onPointerLeave={(e) => {
						useScreen.getState().setZonaSobre(null);
						enlargeTop?.onPointerLeave(e);
					}}
					// Pulsar la propia roba; la de otro no hace nada sin querer (va por el menú).
					onClick={() => me === useTable.getState().yo && void op.drawCards()}
					className="cursor-pointer"
					data-tutorial="mesa-biblioteca"
				>
					{zone(
						z.biblioteca,
						t("Biblioteca"),
						(library?.cuantas ?? 0) > 0 &&
							(libraryTopId !== null ? (
								<>
									<LooseCard id={libraryTopId} />
									<button
										type="button"
										aria-label={t("Leer la de arriba en grande")}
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
										<WithTooltip content={t("Dejar de revelar la de arriba")}>
											<button
												type="button"
												aria-label={t("Dejar de revelar la de arriba")}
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
				nombre={t("Cementerio")}
				r={z.cementerio}
				alPulsar={onPress}
				hacerZona={zone}
			/>
			<ZoneTop
				disp={layout}
				zona="exilio"
				nombre={t("Exilio")}
				r={z.exilio}
				alPulsar={onPress}
				hacerZona={zone}
			/>
			<ZoneTop
				disp={layout}
				zona="mando"
				nombre={t("Mando")}
				r={z.mando}
				alPulsar={onPress}
				hacerZona={zone}
			/>
			{z.banquillo.w > 0 && (
				<ZoneTop
					disp={layout}
					zona="banquillo"
					nombre={t("Banquillo")}
					r={z.banquillo}
					alPulsar={onPress}
					hacerZona={zone}
				/>
			)}
		</>
	);
}

/** Una carta pintada sin más (la de arriba de la biblioteca revelada). */
function LooseCard({ id }: { id: CardId }) {
	const c = useTable((s) => s.cartas[id]);
	if (!c) return null;
	return <CardImage imagen={visibleFace(c)} ancho={244} nombre={c.origen?.nombre} />;
}

/** Cementerio, exilio y mando: la de arriba, que se puede arrastrar. */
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
				{/* Con el dedo no hay doble clic: tocar el nombre de la zona la abre. */}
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

/** Las bolitas de colores del campo. */
/** El `clip-path` que deja ver solo `r`. */
function polygonOf(r: Rect): string {
	return `polygon(${r.x}px ${r.y}px, ${r.x + r.w}px ${r.y}px, ${r.x + r.w}px ${r.y + r.h}px, ${r.x}px ${r.y + r.h}px)`;
}

/**
 * Lo que se pinta sobre el campo (bolitas, flechas, fantasmas) recortado, con
 * zoom, al campo que se ve, como las cartas: así no queda encima de la mano ni
 * de las zonas (ni recoge sus toques; `clip-path` también recorta dónde se
 * toca). Sin zoom no envuelve nada: todo queda como siempre.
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

/** El doble toque de las bolitas (con el dedo no llega un `dblclick` fiable). */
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
							aria-label={t("Quitar la bolita (doble toque)")}
							onDoubleClick={() => void perform({ que: "quitarBolita", id: b.id })}
							onPointerUp={(e) => {
								if (hasHover(e.pointerType)) return;
								if (markerDoubleTap.toque(b.id, e.timeStamp, e.clientX, e.clientY)) {
									void perform({ que: "quitarBolita", id: b.id });
								}
							}}
							// Con zoom van en una capa recortada que no recoge toques (`Recortado`).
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
 * Lo que se arrastra, siguiendo al puntero (sin esperar a Rust). Al soltar se
 * queda donde se soltó hasta que la carta llega a su sitio (`soltado`): así no
 * desaparece un momento ni se ve en el de antes.
 */
function DraggedCards({ disp: layout }: { disp: BoardLayout }) {
	const a = useScreen((s) => s.arrastre);
	const cards = useTable((s) => s.cartas);
	const me = useTable(boardOf);
	const battlefieldCards = useTable((s) => cardsIn(s, zoneOf(me, "campo")));
	const quality = useUi((s) => s.mesa.calidad);
	// El efecto 3D: lo que se lleva se levanta y se inclina con el movimiento (`profundidad.ts`).
	const effect3d = useUi((s) => s.mesa.efecto3d);
	const reduceMotion = useNoAnimations();
	const in3d = effect3d && !reduceMotion;
	const preset3d = useUi((s) => PRESETS_3D[s.mesa.intensidad3d] ?? PRESETS_3D.media);
	const layer = useRef<HTMLDivElement>(null);
	useTilt(layer, a?.x ?? 0, a?.y ?? 0, a !== null && !a.soltado, in3d && a !== null, preset3d);
	// Ya soltada, cuando todas han llegado se quita en el mismo fotograma en que
	// las reales (y sus adjuntas) ocupan su sitio; si el movimiento no llega, al
	// rato.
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
	// Lo adjunto a lo que se lleva va con ello, detrás, con su misma geometría del campo.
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
				// Soltada su carta y ya en su sitio: las reales ocupan el lugar de estas.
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
							// Con el efecto 3D va opaca: la levanta la sombra, no la transparencia.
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
				// Soltada y ya en su sitio: la real ocupa el lugar de esta, en el mismo fotograma.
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
							// Con el efecto 3D va opaca: la levanta la sombra, no la transparencia.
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

/** Con el efecto 3D, la carta llevada con su perspectiva, inclinación y sombra. */
function Lifted({ en3d: in3d, children }: { en3d: boolean; children: React.ReactNode }) {
	if (!in3d) return children;
	return (
		<div className="size-full rounded-carta" style={LIFTED_STYLE}>
			{children}
		</div>
	);
}
