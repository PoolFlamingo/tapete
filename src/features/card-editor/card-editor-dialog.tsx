import { useMemo, useRef, useState } from "react";
import type { Adjustments } from "@/bindings/Adjustments";
import type { CardEdits } from "@/bindings/CardEdits";
import type { DeckCard } from "@/bindings/DeckCard";
import type { Rotation } from "@/bindings/Rotation";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { SliderRow } from "@/components/fields";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogCuerpo,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { WithHelp } from "@/components/with-help";
import { cardById } from "@/features/preview/card-actions";
import { encodeParams, NEUTRAL_EDITS, thumbnailUrl } from "@/lib/image-url";
import { useBurst, useLiveImage, useThrottled } from "@/lib/live-image";
import { useDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";
import { applyEdits, copiesOf, type Scope } from "./propagate";

/** Los once retoques, en el orden de fabricard. */
const ADJUSTMENTS: { k: keyof Adjustments; nombre: string; min: number }[] = [
	{ k: "brightness", nombre: markForTranslation("Brillo"), min: -100 },
	{ k: "exposure", nombre: markForTranslation("Exposición"), min: -100 },
	{ k: "contrast", nombre: markForTranslation("Contraste"), min: -100 },
	{ k: "saturation", nombre: markForTranslation("Saturación"), min: -100 },
	{ k: "warmth", nombre: markForTranslation("Calidez"), min: -100 },
	{ k: "vibrance", nombre: markForTranslation("Intensidad"), min: -100 },
	{ k: "sharpness", nombre: markForTranslation("Nitidez"), min: 0 },
	{ k: "clarity", nombre: markForTranslation("Claridad"), min: 0 },
	{ k: "noiseReduction", nombre: markForTranslation("Reducción de ruido"), min: 0 },
	{ k: "vignette", nombre: markForTranslation("Viñeta"), min: 0 },
	{ k: "fade", nombre: markForTranslation("Desvanecido"), min: 0 },
];

const ROTATIONS: Rotation[] = ["r0", "r90", "r180", "r270"];

/**
 * «Editar carta»: giro, encuadre y los once retoques. Mientras se arrastra un
 * deslizador se aproxima con un filtro CSS; al soltar (o tras 150 ms quieto)
 * se pide a Rust la imagen de verdad, que es lo que acaba viéndose: el mismo
 * render que irá al PDF.
 */
export function CardEditorDialog() {
	const dialog = useUi((s) => s.dialogo);
	const id = dialog?.tipo === "editar" ? dialog.id : null;
	const card = id ? cardById(id) : undefined;
	return (
		<Dialog open={!!card?.front} onOpenChange={(o) => !o && useUi.getState().abrir(null)}>
			{card?.front && <Content carta={card} />}
		</Dialog>
	);
}

/** Filtro CSS provisional: la diferencia entre el borrador y lo ya pintado por Rust. */
function approximateFilter(draft: Adjustments, painted: Adjustments): string {
	const d = (k: keyof Adjustments) => (draft[k] - painted[k]) / 100;
	const brightness = 1 + d("brightness") * 0.6 + d("exposure") * 0.8;
	return `brightness(${brightness.toFixed(3)}) contrast(${(1 + d("contrast")).toFixed(3)}) saturate(${(1 + d("saturation") + d("vibrance") * 0.5).toFixed(3)})`;
}

function Content({ carta: card }: { carta: DeckCard }) {
	const { t } = useLang();
	const settings = useDeck((s) => s.deck?.settings);
	const copies = useDeck((s) => (s.deck ? copiesOf(s.deck.cards, card).length : 0));
	const [draft, setDraft] = useState<CardEdits>(card.edits);
	const dragStart = useRef<{ x: number; y: number; ox: number; oy: number } | null>(null);
	const frame = useRef<HTMLDivElement>(null);

	// Lo pintado sigue al borrador en tiempo real: como mucho cada 60 ms
	// mientras se arrastra o se mueve un deslizador, y más pequeño entretanto.
	const painted = useThrottled(draft, 60);
	const burst = useBurst(painted);

	const front = card.front;
	const url = useMemo(
		() =>
			front && settings
				? thumbnailUrl(front.blob, encodeParams(settings, painted, false, 0), burst ? 488 : 745)
				: null,
		[front, settings, painted, burst],
	);
	const { mostrada: shown, cargando: loading } = useLiveImage(url);
	// Los retoques que aún no se ven se aproximan con CSS sobre la imagen que
	// hay: para eso se recuerda con qué retoques se pidió cada URL.
	const byUrl = useRef(new Map<string, CardEdits>());
	if (url && !byUrl.current.has(url)) {
		if (byUrl.current.size > 64) byUrl.current.clear();
		byUrl.current.set(url, painted);
	}
	const onScreen = (shown && byUrl.current.get(shown)) || painted;

	if (!settings || !url) return null;

	const adjust = (k: keyof Adjustments, v: number) =>
		setDraft((b) => ({ ...b, adjust: { ...b.adjust, [k]: v } }));
	const framing = (c: Partial<CardEdits["crop"]>) =>
		setDraft((b) => ({ ...b, crop: { ...b.crop, ...c } }));
	const rotate = (step: 1 | -1) =>
		setDraft((b) => ({
			...b,
			rotation: ROTATIONS[(ROTATIONS.indexOf(b.rotation) + step + 4) % 4],
		}));

	const save = (scope: Scope) => {
		useDeck.getState().setCartas((cs) => applyEdits(cs, card, draft, scope));
		useUi
			.getState()
			.anunciar(
				scope === "todas"
					? t("Retoques aplicados a todas las cartas")
					: scope === "copias"
						? t("Carta y sus {n} copias retocadas", { n: copies })
						: t("Carta retocada"),
			);
		useUi.getState().abrir(null);
	};

	// Arrastrar la imagen mueve el encuadre (si hay zoom).
	const onDown = (e: React.PointerEvent) => {
		if (draft.crop.zoom <= 1) return;
		(e.target as HTMLElement).setPointerCapture(e.pointerId);
		dragStart.current = {
			x: e.clientX,
			y: e.clientY,
			ox: draft.crop.offsetX,
			oy: draft.crop.offsetY,
		};
	};
	const onMove = (e: React.PointerEvent) => {
		const a = dragStart.current;
		const m = frame.current;
		if (!a || !m) return;
		const r = m.getBoundingClientRect();
		const margin = 1 - 1 / draft.crop.zoom;
		const dx = ((e.clientX - a.x) / r.width / Math.max(margin, 0.01)) * -2;
		const dy = ((e.clientY - a.y) / r.height / Math.max(margin, 0.01)) * -2;
		framing({
			offsetX: Math.max(-1, Math.min(1, a.ox + dx)),
			offsetY: Math.max(-1, Math.min(1, a.oy + dy)),
		});
	};
	const onRelease = () => {
		dragStart.current = null;
	};

	const isScryfall = card.source.kind === "scryfall" || card.source.kind === "token";
	const cropsFooter = isScryfall && draft.crop.zoom > 1.05;
	const changed = JSON.stringify(draft) !== JSON.stringify(card.edits);

	return (
		<AdaptiveDialog className="flex max-h-[92vh] flex-col sm:max-w-4xl">
			<DialogHeader>
				<DialogTitle>{t("Editar {carta}", { carta: card.meta.name || t("carta") })}</DialogTitle>
			</DialogHeader>
			<div className="flex min-h-0 flex-1 flex-col gap-4 sm:flex-row">
				{/* En móvil la carta queda arriba, pequeña, y los deslizadores se desplazan debajo. */}
				<div className="flex shrink-0 flex-col items-center gap-2 sm:w-[46%]">
					<div
						ref={frame}
						className="relative aspect-[63/88] w-full max-w-[12rem] touch-none sm:max-w-sm overflow-hidden rounded-carta bg-muted shadow-md"
						style={{ cursor: draft.crop.zoom > 1 ? "grab" : "default" }}
						onPointerDown={onDown}
						onPointerMove={onMove}
						onPointerUp={onRelease}
						onPointerCancel={onRelease}
					>
						{shown && (
							<img
								src={shown}
								alt=""
								draggable={false}
								className="size-full select-none object-cover"
								style={{ filter: approximateFilter(draft.adjust, onScreen.adjust) }}
							/>
						)}
						{loading && (
							<Icon
								icon="lucide:loader-2"
								className="absolute top-2 right-2 size-4 animate-spin text-white drop-shadow"
							/>
						)}
					</div>
					{cropsFooter && (
						<p className="flex items-center gap-1.5 text-[11px] text-amber-600 dark:text-amber-400">
							<Icon icon="lucide:alert-triangle" className="size-3.5" />
							{t("Con este zoom se recorta el pie de la carta (artista y copyright).")}
						</p>
					)}
				</div>
				<DialogCuerpo className="flex-1">
					<div className="flex flex-col gap-3 pr-1">
						<div className="flex items-center gap-1.5">
							<span className="flex-1 text-xs font-medium">{t("Giro")}</span>
							<Button
								size="icon-sm"
								variant="outline"
								onClick={() => rotate(-1)}
								aria-label={t("Girar a la izquierda")}
							>
								<Icon icon="lucide:rotate-ccw" />
							</Button>
							<span className="w-10 text-center font-mono text-[11px]">
								{ROTATIONS.indexOf(draft.rotation) * 90}°
							</span>
							<Button
								size="icon-sm"
								variant="outline"
								onClick={() => rotate(1)}
								aria-label={t("Girar a la derecha")}
							>
								<Icon icon="lucide:rotate-cw" />
							</Button>
						</div>
						<SliderRow
							etiqueta={t("Zoom")}
							valor={draft.crop.zoom}
							min={1}
							max={2}
							paso={0.01}
							sufijo="×"
							onChange={(v) => framing({ zoom: v })}
						/>
						<SliderRow
							etiqueta={t("Encuadre horizontal")}
							valor={draft.crop.offsetX}
							min={-1}
							max={1}
							paso={0.01}
							onChange={(v) => framing({ offsetX: v })}
						/>
						<SliderRow
							etiqueta={t("Encuadre vertical")}
							valor={draft.crop.offsetY}
							min={-1}
							max={1}
							paso={0.01}
							onChange={(v) => framing({ offsetY: v })}
						/>
						<div className="h-px bg-border" />
						{ADJUSTMENTS.map((r) => (
							<SliderRow
								key={r.k}
								etiqueta={t(r.nombre)}
								valor={draft.adjust[r.k]}
								min={r.min}
								max={100}
								onChange={(v) => adjust(r.k, v)}
							/>
						))}
					</div>
				</DialogCuerpo>
			</div>
			<DialogFooter className="sm:justify-between">
				<Button
					size="sm"
					variant="ghost"
					onClick={() => setDraft(NEUTRAL_EDITS)}
					disabled={JSON.stringify(draft) === JSON.stringify(NEUTRAL_EDITS)}
				>
					<Icon icon="lucide:undo-2" />
					{t("Restablecer todo")}
				</Button>
				<div className="flex flex-col gap-2 sm:flex-row sm:flex-wrap sm:justify-end">
					<WithHelp
						className="[[data-tactil]_&]:flex [[data-tactil]_&]:[&>button:first-child]:flex-1"
						content={t(
							"Solo los retoques de color; el giro y el encuadre se quedan en esta carta.",
						)}
					>
						<Button size="sm" variant="outline" onClick={() => save("todas")}>
							{t("Aplicar a todas las cartas")}
						</Button>
					</WithHelp>
					{copies > 0 && (
						<WithHelp
							className="[[data-tactil]_&]:flex [[data-tactil]_&]:[&>button:first-child]:flex-1"
							content={t("Las que llevan la misma imagen: giro, encuadre y retoques, todo igual.")}
						>
							<Button size="sm" variant="outline" onClick={() => save("copias")}>
								{t("Aplicar también a sus copias ({n})", { n: copies })}
							</Button>
						</WithHelp>
					)}
					<Button size="sm" onClick={() => save("carta")} disabled={!changed}>
						{t("Aplicar")}
					</Button>
				</div>
			</DialogFooter>
		</AdaptiveDialog>
	);
}
