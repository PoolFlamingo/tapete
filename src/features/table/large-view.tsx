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
import { seatName } from "./ghosts/logic";
import { GivenBreakdown, LinkedBreakdown, PairLine } from "./linked/badges";
import { partnerOf } from "./linked/pairs";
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
	const id = useTable((s) => s.over);
	const c = useTable((s) => (s.over !== null ? s.cards[s.over] : undefined));
	const players = useTable((s) => s.players);
	const allNotes = useTable((s) => s.general?.notes ?? NONE);
	const isDragging = useScreen((s) => s.dragging !== null);
	const widthSetting = useUi((s) => s.table.largeView);
	const { touch: isTouch } = useFormFactor();
	const mobile = useMobileTable();
	const panel = useUi((s) => s.table.statusPanel);
	const combat = useTable((s) => s.variants?.combat === true);
	const paired = useTable((s) => s.over !== null && partnerOf(s.general?.pairs, s.over) !== null);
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
	const faces = c.origin ? c.origin.faces : [];
	const pt = ptOf(c);
	const counters = Object.entries(c.counters);
	// With the combat assistance, what the card has in combat of its own (read from its text).
	const own = combat && !c.faceDown ? (c.origin?.info.combatTraits?.[c.face] ?? []) : [];
	const isDoubleFaced = faces.length > 1 && !c.faceDown;
	// What the mouse reads in the card's notices (does not untap, phased out, notes): with a
	// finger there is no tooltip, so it is also read here. With the mouse, as always.
	const notes = isTouch ? allNotes.filter((n) => n.card === c.id) : NONE;
	const doesNotUntap = isTouch && c.doesNotUntap;
	const phasedOut = isTouch && c.phasedOut;
	const hasPanel =
		panel &&
		(doesNotUntap ||
			phasedOut ||
			notes.length > 0 ||
			counters.length > 0 ||
			pt?.changed ||
			c.keywords.length > 0 ||
			(c.linked?.length ?? 0) > 0 ||
			(c.given?.length ?? 0) > 0 ||
			paired ||
			own.length > 0 ||
			c.labels.length > 0 ||
			c.controller !== c.owner ||
			c.returnTo !== null ||
			c.ability);
	// With a finger, on a short screen the card has to fit top to bottom.
	const width = isTouch
		? enlargedWidth(widthSetting, window.innerHeight, hasPanel ? 120 : 0)
		: widthSetting;
	const height = (width * 88) / 63;
	const images = isDoubleFaced ? faces : [visibleFace(c, true)];
	const statusPanel = hasPanel ? (
		<div className="flex flex-col gap-1 rounded-lg border border-white/10 bg-black/75 p-2 text-[11px] text-white backdrop-blur">
			{c.ability && <p className="italic">{c.ability}</p>}
			{counters.map(([kind, n]) => (
				<div key={kind} className="flex justify-between">
					<span className="flex items-center gap-1">
						{isTemporary(kind) && <Icon icon="lucide:clock" className="size-3 text-amber-300" />}
						{counterName(kind, t)}
					</span>
					<b className="tabular-nums">{n}</b>
				</div>
			))}
			{pt?.changed && (
				<div className="flex flex-col gap-0.5 border-t border-white/10 pt-1">
					<div className="flex justify-between">
						<span>{t("Power / toughness")}</span>
						<b className="tabular-nums">
							{pt.f}/{pt.r}
						</b>
					</div>
					{c.pt.fixed && (
						<span className="text-white/70">
							{t("Set to {power}/{toughness}", { power: c.pt.fixed[0], toughness: c.pt.fixed[1] })}
						</span>
					)}
					{(c.pt.others[0] !== 0 || c.pt.others[1] !== 0) && (
						<span className="text-white/70">
							{t("Other bonuses: {power}/{toughness}", {
								power: c.pt.others[0],
								toughness: c.pt.others[1],
							})}
						</span>
					)}
					{(c.pt.untilEndOfTurn[0] !== 0 || c.pt.untilEndOfTurn[1] !== 0) && (
						<span className="text-white/70">
							{t("Until end of turn: {power}/{toughness}", {
								power: c.pt.untilEndOfTurn[0],
								toughness: c.pt.untilEndOfTurn[1],
							})}
						</span>
					)}
				</div>
			)}
			{c.linked && c.linked.length > 0 && <LinkedBreakdown linked={c.linked} />}
			{c.given && c.given.length > 0 && <GivenBreakdown given={c.given} />}
			<PairLine id={c.id} />
			{own.length > 0 && (
				<span className="flex flex-wrap items-center gap-x-1.5 text-white/80">
					<Icon icon="game-icons:crossed-swords" className="size-3" />
					{own.map((p) => (
						<span key={p}>{counterName(p, t)}</span>
					))}
				</span>
			)}
			{c.keywords.length > 0 && (
				<span className="flex flex-wrap items-center gap-x-1.5">
					{c.keywords.map((p) => (
						<span key={p} className="flex items-center gap-0.5">
							{isTemporary(p) && <Icon icon="lucide:clock" className="size-3 text-amber-300" />}
							{counterName(p, t)}
						</span>
					))}
				</span>
			)}
			{c.labels.length > 0 && <span>{c.labels.map((e) => e.text).join(" · ")}</span>}
			{doesNotUntap && <span>{t("Doesn't untap")}</span>}
			{phasedOut && <span>{t("Phase out")}</span>}
			{notes.map((n) => (
				<p key={n.id} className="break-words whitespace-pre-wrap">
					<span
						className="mr-1 inline-block size-2 rounded-full align-middle"
						style={{ background: players[n.author]?.color }}
					/>
					{n.text}
				</p>
			))}
			{c.returnTo !== null && (
				<span className="flex items-center gap-1 text-amber-300">
					<Icon icon="lucide:clock" className="size-3" />
					{t("Returns to {who} at end of turn", {
						who: seatName(useTable.getState(), c.returnTo, t),
					})}
				</span>
			)}
			{c.controller !== c.owner && (
				<span className="text-rose-300">
					{t("Controlled by {who}; owned by {owner}", {
						who: seatName(useTable.getState(), c.controller, t),
						owner: seatName(useTable.getState(), c.owner, t),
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
					faces={images.length}
					face={(i) => (
						<CardImage
							image={images[i] ?? images[0]}
							width={488}
							name={c.origin?.name}
							card={c}
							className="bg-transparent object-contain"
						/>
					)}
					panel={statusPanel}
					toTheLeft={onLeft}
					onClose={closeEnlarged}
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
							data-closes-enlarged=""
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
										"data-closes-enlarged": "",
										onPointerDown: (e: React.PointerEvent) => e.stopPropagation(),
										onClick: (e: React.MouseEvent) => {
											e.stopPropagation();
											closeEnlarged();
										},
									}
								: {})}
							className={cn(
								"overflow-hidden rounded-card shadow-2xl",
								isTouch && "pointer-events-auto",
							)}
							style={{ width: width, height: height }}
						>
							<CardImage image={image} width={488} name={c.origin?.name} card={c} />
						</div>
					))}
				</div>
				{statusPanel}
			</div>
		</TopLayer>
	);
}
