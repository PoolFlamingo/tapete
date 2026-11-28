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

/** Cada cuánto se pasa al diseño el encuadre mientras se arrastra. */
const PUSH_MS = 100;
/** Tras el último giro de rueda, cuándo se da por acabado. */
const WHEEL_END_MS = 200;
/** El hueco de la ilustración (fracciones de la carta) si aún no hay capa. */
const TYPICAL_HOLE = [0.08, 0.12, 0.84, 0.45] as const;
/** Tras el último cambio de la carta, cuándo se pide la capa por adelantado
 *  (para que el primer arrastre ya vaya en directo). */
const LAYER_LEAD_MS = 500;

/**
 * La carta tal como saldrá, pintada por Rust (el mismo motor que el PDF).
 * Arrastrar sobre ella mueve la ilustración; la rueda la acerca o aleja. Con
 * el dedo, uno la mueve y dos (pellizco) la acercan o alejan (`gestos.ts`).
 *
 * Mientras solo cambia el encuadre, la ilustración se mueve en la pantalla
 * (`ArteEnVivo`, por debajo de la carta sin ilustración) y Rust no pinta
 * nada hasta que se para; entonces entra la carta exacta.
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
	/** `huella` es la del diseño de ahora. */
	alDia: boolean;
	/** Cambia con colecciones, letras o packs: la capa ya no vale. */
	recursos: unknown;
	avisos: DesignWarning[];
	lang: DesignLang;
	setLang: (l: DesignLang) => void;
	cara: number;
	setCara: (c: number) => void;
	/** La cara del diseño cuya ilustración enseña la parte elegida: ella misma
	 *  o, en la segunda parte de una aventura o una flip, la primera. */
	caraArte: number;
	onEncuadre: (framing: ArtFraming) => void;
	cargando: boolean;
	/** 2 en las de doble cara; en las partidas, aventuras… las caras son
	 *  partes de una sola cara impresa. */
	carasImpresas: number;
	/** El móvil: sin filas arriba ni abajo; lo suyo flota a los lados de la carta. */
	compacta?: boolean;
}) {
	const { t } = useLang();
	const { tactil: isTouch } = useFormFactor();
	const [showSafeArea, setShowSafeArea] = useState(false);
	const frame = useRef<HTMLDivElement>(null);
	// Los punteros que tocan la carta: uno arrastra, dos arrastran y pellizcan.
	const [gestures] = useState(createGestures);
	const [width, setWidth] = useState<ThumbnailWidth>(745);

	// La resolución de la vista según el tamaño en pantalla.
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

	// ── Capa para mover la ilustración en la pantalla.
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
		// Otras colecciones, letras o packs: la que hay ya no vale.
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
	// Por adelantado, cuando la carta se queda quieta: si no, los primeros
	// pasos del primer arrastre esperaban a la carta entera.
	useEffect(() => {
		const id = setTimeout(requestLayer, LAYER_LEAD_MS);
		return () => clearTimeout(id);
	}, [requestLayer]);

	// El encuadre mientras se arrastra o se gira la rueda: aquí, al momento;
	// al diseño, cada `EMPUJE_MS` y al acabar.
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
		// El hueco de la última capa (cambia poco aunque cambien los textos)
		// y, si la pieza va girada, el arrastre visto desde ella; sin capa
		// todavía, uno típico.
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
	// Si cambia el encuadre (los deslizadores del formulario), se pide la capa.
	const framingKey = art ? JSON.stringify(art.framing) : null;
	useEffect(() => {
		if (framingKey) requestLayer();
	}, [framingKey]);

	// Mientras cambia seguido (escribir, mover un deslizador) se pide más
	// pequeña para que siga al ratón; al parar, la buena.
	const burst = useBurst(fingerprint);
	const url = fingerprint
		? designUrl(fingerprint, burst ? (Math.min(width, 488) as ThumbnailWidth) : width)
		: null;
	const exact = fingerprint && upToDate ? designUrl(fingerprint, width) : null;
	const [layerReady, setLayerReady] = useState(false);
	const isLive = layerValid && layerReady && !!art;
	// Con la ilustración moviéndose en la pantalla, Rust no pinta los pasos
	// intermedios: solo la buena al parar.
	const frozen = useRef<string | null>(null);
	if (!(isLive && (burst || live !== null))) frozen.current = url;
	const { mostrada: shown, cargando: painting } = useLiveImage(frozen.current);
	const compose = isLive && (live !== null || shown !== exact);

	// Lo que han movido los dedos desde el último fotograma, a la carta. Se
	// cuenta una vez por fotograma, no a cada `pointermove`: con dos dedos llega
	// uno por dedo (ver `gestos.tomar`).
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
		// Sin «entrar» con el dedo, la capa se pide al tocar: antes de que
		// empiece el arrastre (los primeros pasos ya van en directo).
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
		printedFaces > 1 ? t("Cara {n}", { n: i + 1 }) : t("Parte {n}", { n: i + 1 });
	return (
		<div className="flex h-full flex-col" data-tutorial="disenar-vista">
			{!compact && (
				<div className="flex shrink-0 items-center gap-2.5 border-b px-3 py-2">
					<LanguagePicker
						valor={lang}
						onCambio={setLang}
						ancho="w-40"
						ariaLabel={t("Idioma de las cartas diseñadas")}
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
						{t("Margen de seguridad")}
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
						{/* Lo que en escritorio va en las filas de encima y de debajo de la carta. */}
						<div className="absolute top-1 left-1 z-10 flex flex-col gap-1">
							<LanguagePicker
								valor={lang}
								onCambio={setLang}
								ancho="w-10 justify-center px-1 [&>svg:last-child]:hidden"
								ariaLabel={t("Idioma de las cartas diseñadas")}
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
								aria-label={t("Margen de seguridad")}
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
					// táctil: sin «entrar» con el dedo, la capa se pide en `alBajar` (el toque que
					// empieza el arrastre) y, por adelantado, al quedarse quieta la carta.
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
									{t("Elige una carta de la lista para diseñarla.")}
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
						<WithTooltip
							content={t("Arrastra para mover la ilustración; la rueda la acerca o aleja.")}
						>
							<span className="absolute -bottom-4 left-1/2 -translate-x-1/2 text-muted-foreground">
								<Icon icon="lucide:move" className="size-3.5" />
							</span>
						</WithTooltip>
					)}
				</div>
				{/* Fuera de la carta: dentro, el toque empezaría un arrastre. */}
				{hasArt && shown && isTouch && (
					<TouchHelp className="absolute right-2 bottom-2 [[data-tactil]_&]:size-10 bg-background/80">
						{t(
							"Arrastra con un dedo para mover la ilustración; con dos dedos la acercas o la alejas.",
						)}
					</TouchHelp>
				)}
			</div>
			{!compact && <Issues avisos={notices} setLang={setLang} />}
		</div>
	);
}
