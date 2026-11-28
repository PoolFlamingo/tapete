import { useEffect, useMemo, useRef } from "react";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { useFormFactor } from "@/lib/form-factor";
import { cn } from "@/lib/utils";
import { NONE, useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { CardImage, visibleFace } from "./card-image";
import { counterName, isTemporary } from "./counters";
import { closeEnlarged, enlargedWidth, useCloseOnOutsideTap } from "./enlarge";
import { MobileEnlargedCard } from "./mobile-enlarged-card";
import { ptOf } from "./pt";
import { PANEL_WIDTH, useScreen } from "./screen";
import { useMobileTable } from "./table-format";
import { TopLayer } from "./top-layer";

/**
 * **The large view** when hovering over a card (`capturas/pablo/13`), to one
 * side of the table, with the **status panel**: counters, power and toughness
 * with where each bonus comes from, keywords, labels and who controls it.
 * Double-faced cards show both. If the pointed card is in the right half of the
 * screen, the large view comes out on the left so as not to cover it; the side
 * is decided when you start pointing at it.
 */
export function LargeView() {
	const { t } = useLang();
	const id = useTable((s) => s.sobre);
	const c = useTable((s) => (s.sobre !== null ? s.cartas[s.sobre] : undefined));
	const players = useTable((s) => s.jugadores);
	const allNotes = useTable((s) => s.general?.notas ?? NONE);
	const isDragging = useScreen((s) => s.arrastre !== null);
	const widthSetting = useUi((s) => s.mesa.vistaGrande);
	const { tactil: isTouch } = useFormFactor();
	const mobile = useMobileTable();
	const panel = useUi((s) => s.mesa.panelEstado);
	useCloseOnOutsideTap(isTouch && id !== null, closeEnlarged);
	const sidePanel = useScreen((s) => s.panel !== null) && !mobile;
	// Where the pointer is: the side is decided with the last known position when
	// pointing at a new card (not on every move, so that it does not jump).
	const lastX = useRef(0);
	useEffect(() => {
		const handleMove = (e: PointerEvent) => {
			lastX.current = e.clientX;
		};
		window.addEventListener("pointermove", handleMove, { passive: true });
		// With a finger there is no movement without touching: the last position is where it was touched.
		window.addEventListener("pointerdown", handleMove, { passive: true, capture: true });
		return () => {
			window.removeEventListener("pointermove", handleMove);
			window.removeEventListener("pointerdown", handleMove, true);
		};
	}, []);
	const onLeft = useMemo(() => id !== null && lastX.current > window.innerWidth / 2, [id]);
	if (id === null || !c || isDragging) return null;
	// Face down and mine: I see it (it is mine).
	const faces = c.origen ? c.origen.caras : [];
	const pt = ptOf(c);
	const counters = Object.entries(c.contadores);
	const isDoubleFaced = faces.length > 1 && !c.bocaAbajo;
	// What the mouse reads in the card's notices (does not untap, phased out, notes): with a
	// finger there is no tooltip, so it is also read here. With the mouse, as always.
	const notes = isTouch ? allNotes.filter((n) => n.carta === c.id) : NONE;
	const doesNotUntap = isTouch && c.noEndereza;
	const phasedOut = isTouch && c.faseFuera;
	const hasPanel =
		panel &&
		(doesNotUntap ||
			phasedOut ||
			notes.length > 0 ||
			counters.length > 0 ||
			pt?.cambiada ||
			c.palabrasClave.length > 0 ||
			c.etiquetas.length > 0 ||
			c.controlador !== c.dueno ||
			c.devolverA !== null ||
			c.habilidad);
	// With a finger, on a short screen the card has to fit top to bottom.
	const width = isTouch
		? enlargedWidth(widthSetting, window.innerHeight, hasPanel ? 120 : 0)
		: widthSetting;
	const height = (width * 88) / 63;
	const images = isDoubleFaced ? faces : [visibleFace(c, true)];
	const statusPanel = hasPanel ? (
		<div className="flex flex-col gap-1 rounded-lg border border-white/10 bg-black/75 p-2 text-[11px] text-white backdrop-blur">
			{c.habilidad && <p className="italic">{c.habilidad}</p>}
			{counters.map(([kind, n]) => (
				<div key={kind} className="flex justify-between">
					<span className="flex items-center gap-1">
						{isTemporary(kind) && <Icon icon="lucide:clock" className="size-3 text-amber-300" />}
						{counterName(kind, t)}
					</span>
					<b className="tabular-nums">{n}</b>
				</div>
			))}
			{pt?.cambiada && (
				<div className="flex flex-col gap-0.5 border-t border-white/10 pt-1">
					<div className="flex justify-between">
						<span>{t("Power / toughness")}</span>
						<b className="tabular-nums">
							{pt.f}/{pt.r}
						</b>
					</div>
					{c.pt.fijo && (
						<span className="text-white/70">
							{t("Set to {f}/{r}", { f: c.pt.fijo[0], r: c.pt.fijo[1] })}
						</span>
					)}
					{(c.pt.otros[0] !== 0 || c.pt.otros[1] !== 0) && (
						<span className="text-white/70">
							{t("Other bonuses: {f}/{r}", { f: c.pt.otros[0], r: c.pt.otros[1] })}
						</span>
					)}
					{(c.pt.hastaFinDeTurno[0] !== 0 || c.pt.hastaFinDeTurno[1] !== 0) && (
						<span className="text-white/70">
							{t("Until end of turn: {f}/{r}", {
								f: c.pt.hastaFinDeTurno[0],
								r: c.pt.hastaFinDeTurno[1],
							})}
						</span>
					)}
				</div>
			)}
			{c.palabrasClave.length > 0 && (
				<span className="flex flex-wrap items-center gap-x-1.5">
					{c.palabrasClave.map((p) => (
						<span key={p} className="flex items-center gap-0.5">
							{isTemporary(p) && <Icon icon="lucide:clock" className="size-3 text-amber-300" />}
							{counterName(p, t)}
						</span>
					))}
				</span>
			)}
			{c.etiquetas.length > 0 && <span>{c.etiquetas.map((e) => e.texto).join(" · ")}</span>}
			{doesNotUntap && <span>{t("Doesn't untap")}</span>}
			{phasedOut && <span>{t("Phase out")}</span>}
			{notes.map((n) => (
				<p key={n.id} className="break-words whitespace-pre-wrap">
					<span
						className="mr-1 inline-block size-2 rounded-full align-middle"
						style={{ background: players[n.autor]?.color }}
					/>
					{n.texto}
				</p>
			))}
			{c.devolverA !== null && (
				<span className="flex items-center gap-1 text-amber-300">
					<Icon icon="lucide:clock" className="size-3" />
					{t("Returns to {quien} at end of turn", {
						quien: players[c.devolverA]?.nombre ?? "",
					})}
				</span>
			)}
			{c.controlador !== c.dueno && (
				<span className="text-rose-300">
					{t("Controlled by {quien}; owned by {dueno}", {
						quien: players[c.controlador]?.nombre ?? "",
						dueno: players[c.dueno]?.nombre ?? "",
					})}
				</span>
			)}
		</div>
	) : null;
	if (mobile) {
		// On mobile: the whole card, uncropped, and the X outside it (`mobile-enlarged-card.tsx`).
		return (
			<TopLayer>
				<MobileEnlargedCard
					caras={images.length}
					cara={(i) => (
						<CardImage
							imagen={images[i] ?? images[0]}
							ancho={488}
							nombre={c.origen?.nombre}
							className="bg-transparent object-contain"
						/>
					)}
					panel={statusPanel}
					aLaIzquierda={onLeft}
					onCerrar={closeEnlarged}
				/>
			</TopLayer>
		);
	}
	return (
		<TopLayer>
			<div
				className={`pointer-events-none absolute top-14 z-[8000] flex flex-col gap-2 ${onLeft ? "left-3" : "right-3"}`}
				style={{
					width: isDoubleFaced ? width * 2 + 8 : width,
					// With the side panel open, the card goes to its left.
					...(sidePanel && !onLeft ? { right: PANEL_WIDTH + 20 } : {}),
				}}
			>
				<div className="relative flex gap-2">
					{isTouch && (
						<Button
							size="icon-sm"
							variant="secondary"
							onPointerDown={(e) => e.stopPropagation()}
							onClick={closeEnlarged}
							aria-label={t("Close")}
							data-lee-cierra=""
							// Without the touch minimum (2.5 rem) it covered the corner of the title.
							className="pointer-events-auto absolute -top-2 -left-2 z-10 !min-h-8 !min-w-8 rounded-full shadow-lg"
						>
							<Icon icon="lucide:x" className="size-4" />
						</Button>
					)}
					{images.map((image, i) => (
						<div
							key={i}
							// With a finger (tablet), tapping it closes it and the tap does not pass to what is
							// underneath; with the mouse it catches nothing (it is read by hovering).
							{...(isTouch
								? {
										"data-lee-cierra": "",
										onPointerDown: (e: React.PointerEvent) => e.stopPropagation(),
										onClick: (e: React.MouseEvent) => {
											e.stopPropagation();
											closeEnlarged();
										},
									}
								: {})}
							className={cn(
								"overflow-hidden rounded-carta shadow-2xl",
								isTouch && "pointer-events-auto",
							)}
							style={{ width: width, height: height }}
						>
							<CardImage imagen={image} ancho={488} nombre={c.origen?.nombre} />
						</div>
					))}
				</div>
				{statusPanel}
			</div>
		</TopLayer>
	);
}
