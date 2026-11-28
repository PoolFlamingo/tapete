import { useMemo, useRef, useState } from "react";
import { toast } from "sonner";
import type { ArtRef } from "@/bindings/ArtRef";
import type { DeckCard } from "@/bindings/DeckCard";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { ScrollArea } from "@/components/ui/scroll-area";
import { encodeParams, NEUTRAL_EDITS, thumbnailUrl } from "@/lib/image-url";
import { call } from "@/lib/ipc";
import { cn } from "@/lib/utils";
import { useDeck } from "@/stores/deck-store";
import { dragRect, type Grip, gripAt, type Rect } from "./rectangle";

/** Hasta dónde se agarra una esquina de la zona con el dedo, en px. */
const TOUCH_RADIUS = 30;

/** Dónde va cada tirador: centrado en su esquina de la zona. */
const CORNERS = [
	"top-0 left-0 -translate-x-1/2 -translate-y-1/2",
	"top-0 right-0 translate-x-1/2 -translate-y-1/2",
	"bottom-0 left-0 -translate-x-1/2 translate-y-1/2",
	"right-0 bottom-0 translate-x-1/2 translate-y-1/2",
];

/** La zona de la ilustración en una carta normal (más o menos): para empezar. */
const INITIAL_ZONE: Rect = { x: 0.08, y: 0.11, w: 0.84, h: 0.45 };

/**
 * «Recortar de una carta ya hecha»: se elige una carta del deck (sin diseño,
 * con su imagen) y se marca la zona de la ilustración arrastrando. Con el
 * ratón, cada arrastre marca otra. Con el dedo se agarra una esquina para
 * cambiarla de tamaño, el interior para moverla, o se arrastra por fuera para
 * marcar otra (`rectangulo.ts`).
 */
export function CropDialog({
	abierto: isOpen,
	onCerrar: onClose,
	onRecortado: onCropped,
}: {
	abierto: boolean;
	onCerrar: () => void;
	onRecortado: (a: ArtRef) => void;
}) {
	const { t, mensaje: message } = useLang();
	const cards = useDeck((s) => s.deck?.cards);
	const settings = useDeck((s) => s.deck?.settings);
	const [chosen, setChosen] = useState<DeckCard | null>(null);
	const [zone, setZone] = useState<Rect>(INITIAL_ZONE);
	const [busy, setBusy] = useState(false);
	const frame = useRef<HTMLDivElement>(null);
	// Lo que se agarró al tocar: qué, desde dónde y cómo estaba la zona.
	const tap = useRef<{
		agarre: Grip;
		desde: { x: number; y: number };
		base: Rect;
		id: number;
	} | null>(null);

	// Una por imagen: sin repetir copias ni cartas sin imagen.
	const withImage = useMemo(() => {
		const seen = new Set<string>();
		return (cards ?? []).filter((c) => {
			if (!c.front || c.front.origin === "designed" || seen.has(c.front.blob)) return false;
			seen.add(c.front.blob);
			return true;
		});
	}, [cards]);

	const point = (e: React.PointerEvent) => {
		const r = frame.current?.getBoundingClientRect();
		if (!r) return { x: 0, y: 0 };
		return {
			x: Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)),
			y: Math.min(1, Math.max(0, (e.clientY - r.top) / r.height)),
		};
	};
	const onDown = (e: React.PointerEvent) => {
		const mouse = e.pointerType === "mouse";
		// Un solo dedo a la vez: el segundo no cambia lo que ya se agarró.
		if (tap.current && !mouse) return;
		const r = frame.current?.getBoundingClientRect();
		if (!r) return;
		e.currentTarget.setPointerCapture(e.pointerId);
		const from = point(e);
		// Con el ratón, como siempre: pulsar en cualquier sitio marca otra zona. Las
		// asas y mover por dentro son del dedo (marcarla de nuevo es difícil a ojo).
		const grip = mouse ? "nuevo" : gripAt(zone, from, { w: r.width, h: r.height }, TOUCH_RADIUS);
		tap.current = { agarre: grip, desde: from, base: zone, id: e.pointerId };
		// Marcar otra desde cero: empieza vacía en el punto tocado.
		if (grip === "nuevo") setZone({ ...from, w: 0, h: 0 });
	};
	const onMove = (e: React.PointerEvent) => {
		const a = tap.current;
		if (!a || a.id !== e.pointerId) return;
		setZone(dragRect(a.agarre, a.base, a.desde, point(e)));
	};
	const onRelease = (e: React.PointerEvent) => {
		if (tap.current?.id === e.pointerId) tap.current = null;
	};

	const crop = async () => {
		if (!chosen?.front) return;
		setBusy(true);
		try {
			onCropped(await call("art_from_card", { blob: chosen.front.blob, ...zone }));
			setChosen(null);
			setZone(INITIAL_ZONE);
		} catch (e) {
			toast.error(message(e));
		} finally {
			setBusy(false);
		}
	};

	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && onClose()}>
			{isOpen && (
				<AdaptiveDialog className="flex max-h-[92vh] flex-col sm:max-w-3xl">
					<DialogHeader>
						<DialogTitle>{t("Recortar la ilustración de una carta")}</DialogTitle>
						<DialogDescription className="text-xs">
							{chosen
								? t("Arrastra sobre la carta para marcar la zona de la ilustración.")
								: t("Elige la carta ya hecha de la que sacar la ilustración.")}
						</DialogDescription>
					</DialogHeader>
					{chosen?.front && settings ? (
						<div className="flex min-h-0 flex-1 items-center justify-center">
							<div
								ref={frame}
								className="relative aspect-[63/88] w-[min(100%,calc(min(68dvh,720px)*63/88))] touch-none select-none"
								onPointerDown={onDown}
								onPointerMove={onMove}
								onPointerUp={onRelease}
								onPointerCancel={onRelease}
							>
								<img
									src={thumbnailUrl(
										chosen.front.blob,
										encodeParams(settings, NEUTRAL_EDITS, false, 0),
										745,
									)}
									alt=""
									draggable={false}
									className="size-full rounded-carta object-cover"
								/>
								<div
									className="pointer-events-none absolute border-2 border-cyan-400 bg-cyan-400/10 shadow-[0_0_0_9999px_rgba(0,0,0,0.45)]"
									style={{
										left: `${zone.x * 100}%`,
										top: `${zone.y * 100}%`,
										width: `${zone.w * 100}%`,
										height: `${zone.h * 100}%`,
									}}
								>
									{/* Las esquinas que se agarran con el dedo para cambiar el tamaño. */}
									{CORNERS.map((pos) => (
										<span
											key={pos}
											className={cn(
												"absolute hidden size-5 rounded-[2px] border-2 border-cyan-400 bg-background [[data-tactil]_&]:block",
												pos,
											)}
										/>
									))}
								</div>
							</div>
						</div>
					) : (
						<ScrollArea className="min-h-0 flex-1">
							<div className="grid grid-cols-3 gap-2 p-1 pr-2.5 sm:grid-cols-5">
								{withImage.map((c) =>
									c.front && settings ? (
										<button
											key={c.id}
											type="button"
											onClick={() => setChosen(c)}
											className="overflow-hidden rounded-carta ring-primary hover:ring-2"
										>
											<img
												src={thumbnailUrl(
													c.front.blob,
													encodeParams(settings, c.edits, false, 0),
													244,
												)}
												alt={c.meta.name}
												loading="lazy"
												className="aspect-[63/88] w-full object-cover"
											/>
										</button>
									) : null,
								)}
								{withImage.length === 0 && (
									<p className="col-span-3 text-xs text-muted-foreground sm:col-span-5">
										{t("No hay cartas con imagen en el deck.")}
									</p>
								)}
							</div>
						</ScrollArea>
					)}
					<DialogFooter className="sm:justify-between">
						<Button
							size="sm"
							variant="ghost"
							className={cn(!chosen && "invisible")}
							onClick={() => setChosen(null)}
						>
							{t("Elegir otra carta")}
						</Button>
						<Button
							size="sm"
							onClick={crop}
							disabled={!chosen || busy || zone.w < 0.05 || zone.h < 0.05}
						>
							{busy && <Icon icon="lucide:loader-2" className="animate-spin" />}
							{t("Usar esta zona")}
						</Button>
					</DialogFooter>
				</AdaptiveDialog>
			)}
		</Dialog>
	);
}
