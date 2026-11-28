import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { ArtFraming } from "@/bindings/ArtFraming";
import type { CardDesign } from "@/bindings/CardDesign";
import type { DesignLang } from "@/bindings/DesignLang";
import type { DesignWarning } from "@/bindings/DesignWarning";
import type { LayerInfo } from "@/bindings/LayerInfo";
import { Icon } from "@/components/icon";
import { LanguagePicker } from "@/components/language-picker";
import { useLang } from "@/components/language-provider";
import { TouchHelp } from "@/components/touch-help";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { useFormFactor } from "@/lib/form-factor";
import { artUrl, designUrl, layerUrl, type ThumbnailWidth } from "@/lib/image-url";
import { call } from "@/lib/ipc";
import { useBurst, useLiveImage } from "@/lib/live-image";
import { cn } from "@/lib/utils";
import { dragOnPiece, type FramingChange, layerKey, moveFraming, unrotatedHole } from "./framing";
import { createGestures, gestureChange } from "./gestures";
import { CARD_CONTROLS } from "./height";
import { Issues } from "./issues";
import { LiveArt } from "./live-art";

/** How often the framing is passed on to the design while dragging. */
const PUSH_MS = 100;
/** After the last wheel turn, when it is considered finished. */
const WHEEL_END_MS = 200;
/** The art slot (fractions of the card) if there is no layer yet. */
const TYPICAL_HOLE = [0.08, 0.12, 0.84, 0.45] as const;
/** After the last change to the card, when the layer is requested ahead of time (so that the
 *  first drag is already live). */
const LAYER_LEAD_MS = 500;

/**
 * The card as it will come out, painted by Rust (the same engine as the PDF). Dragging on it moves
 * the art; the wheel zooms in or out. With a finger, one moves it and two (pinch) zoom in or out
 * (`gestures.ts`).
 *
 * While only the framing changes, the art moves on screen (`LiveArt`, below the card without art)
 * and Rust paints nothing until it stops; then the exact card comes in.
 */
export function DesignPreview({
	design,
	huella: fingerprint,
	alDia: upToDate,
	recursos: resources,
	avisos: notices,
	lang,
	setLang,
	cara: face,
	setCara: setFace,
	caraArte: artFace,
	onEncuadre: onFraming,
	cargando: loading,
	carasImpresas: printedFaces,
	compacta: compact = false,
}: {
	design: CardDesign | null;
	huella: string | null;
	/** `huella` is that of the current design. */
	alDia: boolean;
	/** Changes with collections, fonts or packs: the layer is no longer valid. */
	recursos: unknown;
	avisos: DesignWarning[];
	lang: DesignLang;
	setLang: (l: DesignLang) => void;
	cara: number;
	setCara: (c: number) => void;
	/** The face of the design whose art the chosen part shows: itself or, on the second part of an
	 *  adventure or a flip card, the first one. */
	caraArte: number;
	onEncuadre: (framing: ArtFraming) => void;
	cargando: boolean;
	/** 2 on double-faced ones; on split cards, adventures… the faces are parts of a single printed
	 *  face. */
	carasImpresas: number;
	/** Mobile: no rows above or below; its controls float on the sides of the card. */
	compacta?: boolean;
}) {
	const { t } = useLang();
	const { tactil: isTouch } = useFormFactor();
	const [showSafeArea, setShowSafeArea] = useState(false);
	const frame = useRef<HTMLDivElement>(null);
	// The pointers touching the card: one drags, two drag and pinch.
	const [gestures] = useState(createGestures);
	const [width, setWidth] = useState<ThumbnailWidth>(745);

	// The resolution of the preview according to its size on screen.
	useEffect(() => {
		const m = frame.current;
		if (!m) return;
		const ro = new ResizeObserver(() => {
			const w = m.clientWidth * (window.devicePixelRatio || 1);
			setWidth(w > 760 ? 1000 : w > 500 ? 745 : 488);
		});
		ro.observe(m);
		return () => ro.disconnect();
	}, []);

	// ── Layer for moving the art on screen.
	const art = design?.faces[artFace]?.art ?? null;
	const hasArt = !!art;
	const key = useMemo(
		() => (design ? layerKey(design, artFace, lang) : null),
		[design, artFace, lang],
	);
	const [layer, setLayer] = useState<(LayerInfo & { clave: string; ancho: ThumbnailWidth }) | null>(
		null,
	);
	const requested = useRef<string | null>(null);
	useEffect(() => {
		// Different collections, fonts or packs: the current one is no longer valid.
		setLayer(null);
		requested.current = null;
	}, [resources]);
	const requestLayer = useCallback(() => {
		if (!design || !key || !hasArt) return;
		const k = `${key}|${width}`;
		if (requested.current === k) return;
		requested.current = k;
		call("design_overlay", { design, face: artFace, lang, width: width })
			.then((c) => {
				if (requested.current !== k) return;
				setLayer(c ? { ...c, clave: key, ancho: width } : null);
			})
			.catch(() => {
				if (requested.current === k) requested.current = null;
			});
	}, [design, key, hasArt, artFace, lang, width]);
	const layerValid = !!layer && layer.clave === key && layer.cara === artFace;
	// Ahead of time, when the card stays still: otherwise the first steps of the first drag waited
	// for the whole card.
	useEffect(() => {
		const id = setTimeout(requestLayer, LAYER_LEAD_MS);
		return () => clearTimeout(id);
	}, [requestLayer]);

	// The framing while dragging or turning the wheel: here, at once; to the design, every `PUSH_MS`
	// and when done.
	const [live, setLive] = useState<ArtFraming | null>(null);
	const liveRef = useRef<ArtFraming | null>(null);
	const pendingPush = useRef<{ t: ReturnType<typeof setTimeout> | null; f: ArtFraming | null }>({
		t: null,
		f: null,
	});
	const wheelEndTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
	const moveIt = (c: FramingChange) => {
		const base = liveRef.current ?? art?.framing;
		if (!base || !art) return;
		// The slot of the last layer (it changes little even if the texts change) and, if the piece is
		// rotated, the drag as seen from it; without a layer yet, a typical one.
		const angle = layerValid ? (layer?.giro ?? 0) : 0;
		const hole = unrotatedHole(layerValid && layer ? layer.arte : TYPICAL_HOLE, angle);
		const f = moveFraming(base, dragOnPiece(c, angle), {
			...hole,
			iw: Math.max(1, art.image.width),
			ih: Math.max(1, art.image.height),
		});
		liveRef.current = f;
		setLive(f);
		const e = pendingPush.current;
		if (e.t) {
			e.f = f;
			return;
		}
		onFraming(f);
		e.t = setTimeout(() => {
			e.t = null;
			if (e.f) onFraming(e.f);
			e.f = null;
		}, PUSH_MS);
	};
	const finishGesture = () => {
		const e = pendingPush.current;
		if (e.t) clearTimeout(e.t);
		e.t = null;
		e.f = null;
		const f = liveRef.current;
		if (f) onFraming(f);
		liveRef.current = null;
		setLive(null);
	};
	useEffect(
		() => () => {
			if (pendingPush.current.t) clearTimeout(pendingPush.current.t);
			if (wheelEndTimer.current) clearTimeout(wheelEndTimer.current);
		},
		[],
	);
	// If the framing changes (the form sliders), the layer is requested.
	const framingKey = art ? JSON.stringify(art.framing) : null;
	useEffect(() => {
		if (framingKey) requestLayer();
	}, [framingKey]);

	// While it keeps changing (typing, moving a slider) it is requested smaller so that it follows
	// the mouse; on stopping, the good one.
	const burst = useBurst(fingerprint);
	const url = fingerprint
		? designUrl(fingerprint, burst ? (Math.min(width, 488) as ThumbnailWidth) : width)
		: null;
	const exact = fingerprint && upToDate ? designUrl(fingerprint, width) : null;
	const [layerReady, setLayerReady] = useState(false);
	const isLive = layerValid && layerReady && !!art;
	// With the art moving on screen, Rust does not paint the intermediate steps: only the good one on
	// stopping.
	const frozen = useRef<string | null>(null);
	if (!(isLive && (burst || live !== null))) frozen.current = url;
	const { mostrada: shown, cargando: painting } = useLiveImage(frozen.current);
	const compose = isLive && (live !== null || shown !== exact);

	// How far the fingers have moved since the last frame, applied to the card. It is counted once
	// per frame, not on every `pointermove`: with two fingers one arrives per finger (see
	// `gestures.tomar`).
	const frameRequest = useRef<number | null>(null);
	const applyGestures = () => {
		if (frameRequest.current !== null) cancelAnimationFrame(frameRequest.current);
		frameRequest.current = null;
		const m = frame.current;
		const g = m && gestures.tomar();
		if (!m || !g) return;
		const r = m.getBoundingClientRect();
		const zoom = liveRef.current?.zoom ?? art?.framing.zoom ?? 1;
		moveIt(gestureChange(g, { w: r.width, h: r.height }, zoom));
	};
	useEffect(
		() => () => {
			if (frameRequest.current !== null) cancelAnimationFrame(frameRequest.current);
		},
		[],
	);
	const onDown = (e: React.PointerEvent) => {
		if (!hasArt || (e.pointerType === "mouse" && e.button !== 0)) return;
		// Without a finger “entering”, the layer is requested on touch: before the drag starts (the
		// first steps are already live).
		requestLayer();
		e.currentTarget.setPointerCapture(e.pointerId);
		applyGestures();
		gestures.bajar(e.pointerId, e.clientX, e.clientY);
	};
	const onMove = (e: React.PointerEvent) => {
		if (gestures.cantidad() === 0) return;
		gestures.mover(e.pointerId, e.clientX, e.clientY);
		if (frameRequest.current === null) frameRequest.current = requestAnimationFrame(applyGestures);
	};
	const onRelease = (e: React.PointerEvent) => {
		if (gestures.cantidad() === 0) return;
		applyGestures();
		gestures.subir(e.pointerId);
		if (gestures.cantidad() === 0) finishGesture();
	};
	const onWheel = (e: React.WheelEvent) => {
		if (!hasArt || e.ctrlKey) return;
		requestLayer();
		moveIt({ zoom: e.deltaY < 0 ? 0.04 : -0.04 });
		if (wheelEndTimer.current) clearTimeout(wheelEndTimer.current);
		wheelEndTimer.current = setTimeout(() => {
			wheelEndTimer.current = null;
			if (gestures.cantidad() === 0) finishGesture();
		}, WHEEL_END_MS);
	};

	const faces = design?.faces.length ?? 0;
	const faceName = (i: number) =>
		printedFaces > 1 ? t("Face {n}", { n: i + 1 }) : t("Part {n}", { n: i + 1 });
	return (
		<div className="flex h-full flex-col" data-tutorial="disenar-vista">
			{!compact && (
				<div className="flex shrink-0 items-center gap-2.5 border-b px-3 py-2">
					<LanguagePicker
						valor={lang}
						onCambio={setLang}
						ancho="w-40"
						ariaLabel={t("Language of designed cards")}
					/>
					{faces > 1 && (
						<ToggleGroup
							type="single"
							size="sm"
							value={String(face)}
							onValueChange={(v) => v && setFace(Number(v))}
						>
							{design?.faces.map((_, i) => (
								<ToggleGroupItem key={i} value={String(i)} className="px-2.5 text-xs">
									{faceName(i)}
								</ToggleGroupItem>
							))}
						</ToggleGroup>
					)}
					<label className="ml-auto flex items-center gap-1.5 text-xs text-muted-foreground">
						<Switch checked={showSafeArea} onCheckedChange={setShowSafeArea} />
						{t("Safe area")}
					</label>
				</div>
			)}
			<div
				className={cn(
					"relative flex min-h-0 flex-1 items-center justify-center overflow-hidden p-4",
					compact && "py-1",
				)}
				style={compact ? { paddingInline: CARD_CONTROLS } : undefined}
			>
				{compact && (
					<>
						{/* What on desktop goes in the rows above and below the card. */}
						<div className="absolute top-1 left-1 z-10 flex flex-col gap-1">
							<LanguagePicker
								valor={lang}
								onCambio={setLang}
								ancho="w-10 justify-center px-1 [&>svg:last-child]:hidden"
								ariaLabel={t("Language of designed cards")}
								soloBandera
							/>
							{faces > 1 &&
								design?.faces.map((_, i) => (
									<Button
										key={i}
										size="icon-sm"
										variant={i === face ? "secondary" : "ghost"}
										aria-label={faceName(i)}
										aria-pressed={i === face}
										onClick={() => setFace(i)}
									>
										{i + 1}
									</Button>
								))}
						</div>
						<div className="absolute top-1 right-1 z-10 flex flex-col items-end gap-1">
							<Button
								size="icon-sm"
								variant={showSafeArea ? "secondary" : "ghost"}
								aria-label={t("Safe area")}
								aria-pressed={showSafeArea}
								onClick={() => setShowSafeArea((v) => !v)}
							>
								<Icon icon="lucide:square-dashed" />
							</Button>
							<Issues avisos={notices} setLang={setLang} compacta />
						</div>
					</>
				)}
				<div
					ref={frame}
					className={cn(
						"relative aspect-[63/88] h-full max-h-full max-w-full touch-none select-none",
						hasArt && "cursor-grab active:cursor-grabbing",
					)}
					// touch: without a finger “entering”, the layer is requested in `onDown` (the touch that
					// starts the drag) and, ahead of time, when the card stays still.
					onPointerEnter={requestLayer}
					onPointerDown={onDown}
					onPointerMove={onMove}
					onPointerUp={onRelease}
					onPointerCancel={onRelease}
					onWheel={onWheel}
				>
					{shown ? (
						<img
							src={shown}
							alt=""
							draggable={false}
							className="size-full object-contain drop-shadow-lg"
						/>
					) : (
						<div className="flex size-full items-center justify-center rounded-carta bg-muted">
							{loading ? (
								<Icon
									icon="lucide:loader-2"
									className="size-6 animate-spin text-muted-foreground"
								/>
							) : (
								<span className="px-6 text-center text-xs text-muted-foreground">
									{t("Pick a card from the list to design it.")}
								</span>
							)}
						</div>
					)}
					{layerValid && layer && art && (
						<LiveArt
							capa={layer}
							urlCapa={layerUrl(layer.huella, layer.ancho)}
							urlArte={artUrl(art.image.blob, width >= 745 ? 2000 : 1000)}
							framing={live ?? art.framing}
							visible={compose}
							onLista={setLayerReady}
						/>
					)}
					{showSafeArea && shown && (
						<div
							className="pointer-events-none absolute rounded-[3%] border border-dashed border-cyan-400/90"
							style={{ inset: `${(3 / 88) * 100}% ${(3 / 63) * 100}%` }}
						/>
					)}
					{painting && !compose && (
						<Icon
							icon="lucide:loader-2"
							className="absolute top-2 right-2 size-4 animate-spin text-white drop-shadow"
						/>
					)}
					{hasArt && shown && !isTouch && (
						<WithTooltip content={t("Drag to move the illustration; the wheel zooms in or out.")}>
							<span className="absolute -bottom-4 left-1/2 -translate-x-1/2 text-muted-foreground">
								<Icon icon="lucide:move" className="size-3.5" />
							</span>
						</WithTooltip>
					)}
				</div>
				{/* Outside the card: inside it, the touch would start a drag. */}
				{hasArt && shown && isTouch && (
					<TouchHelp className="absolute right-2 bottom-2 [[data-tactil]_&]:size-10 bg-background/80">
						{t(
							"Drag with one finger to move the illustration; with two fingers you zoom in or out.",
						)}
					</TouchHelp>
				)}
			</div>
			{!compact && <Issues avisos={notices} setLang={setLang} />}
		</div>
	);
}
