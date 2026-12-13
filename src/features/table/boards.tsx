import { useEffect, useMemo, useRef, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { useLang } from "@/components/language-provider";
import { cn } from "@/lib/utils";
import { useNet } from "@/stores/net-store";
import { useReplay } from "@/stores/replay-store";
import { boardOf, useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { PlanarPanel } from "./active-plane";
import { controlsOwner, SurroundingBoards } from "./arrows";
import { Board } from "./board";
import {
	boardOrder,
	clampRatio,
	distribute,
	GAP,
	MAX_RATIO,
	MIN_RATIO,
	type Rect,
	ratioFromPointer,
} from "./board-layout";
import { useBoardLayout } from "./board-layout-selector";
import { tableKey, useBoardOrder, withCustomOrder } from "./board-order";
import { ChatBubble, PingBadge } from "./chat";
import { fallenClasses } from "./fallen";
import { useNoAnimations } from "./fps";
import { MiniBoard } from "./mini-board";
import { PlayerLife } from "./player-life";
import { boardDeck } from "./privacy";
import { RecentLine } from "./recent-line";
import { SchemesPanel } from "./schemes";
import { TurnRing } from "./turn";
import { TurnAssists } from "./turn-assists";

/** The board being viewed, gray if its player is out. */
function ViewedBoard({ deckId }: { deckId: string | null }) {
	const out = useTable((s) => s.players[boardOf(s)]?.eliminated != null);
	const calm = useNoAnimations();
	return (
		<div className={cn("size-full", fallenClasses(out, calm))}>
			<Board deckId={deckId} />
		</div>
	);
}

/**
 * **The table's boards.** With a single player (or in "one board only") it is the
 * usual board. With several, `distribute` places them: the board of whoever is
 * being viewed is the interactive one and the others are miniatures that, when
 * clicked, become the big one. In "two boards" the separator can be dragged.
 */
export function Boards({ deckIds }: { deckIds: string[] }) {
	const { n, config } = useBoardLayout();
	// Each board with its player's playmat (not the first one's).
	const seats = useTable(useShallow((s) => s.seats));
	const viewing = useTable(boardOf);
	const deckId = boardDeck(deckIds, seats, viewing);
	// A single board: with one player, in "one board only" and on mobile (where the
	// others are not painted even as miniatures: the seat bar switches them).
	if (n < 2 || config.mode === "single" || config.mode === "mobile") {
		return (
			<div className="relative size-full">
				<ViewedBoard deckId={deckId} />
				<TurnRing />
				<BoardControls />
			</div>
		);
	}
	return <MultipleBoards deckId={deckId} />;
}

/**
 * What the player has at hand over the big board: the turn assists and the life
 * **of that board's player**. Over the network you can view someone else's board
 * without ceasing to be yourself: then the life is theirs, with their name, and
 * the damage dealt to them from there is theirs, not the viewer's.
 */
function BoardControls() {
	const me = useTable(controlsOwner);
	const viewing = useTable(boardOf);
	const other = useTable((s) => viewing !== me && s.players[viewing] != null);
	// The turn assists are for whoever plays: in a replay there is nobody.
	const replaying = useReplay((s) => s.isActive !== null);
	return (
		<div
			className="absolute right-3 z-[7000] flex flex-col items-end gap-1.5"
			style={{ bottom: "calc(min(220px, max(90px, 22%)) + 24px)" }}
		>
			<ChatBubble player={me} />
			<PlanarPanel />
			<SchemesPanel />
			{!replaying && <TurnAssists />}
			<PingBadge player={me} />
			{other && <RecentLine player={viewing} className="rounded bg-black/50 px-1.5 py-0.5" />}
			{other ? <PlayerLife player={viewing} foreign withName /> : <PlayerLife player={me} />}
		</div>
	);
}

/** What the table bar leaves free at the top, in px. */
const BAR_MARGIN = 52;
/** With the bar hidden, only the tab that brings it back. */
const TAB_MARGIN = 16;

function MultipleBoards({ deckId }: { deckId: string | null }) {
	const { t } = useLang();
	const { config: saved, change } = useBoardLayout();
	// While the separator is dragged the share lives only here, one change per frame at most, and
	// it is saved once on letting go: saving it on every pointer move rewrote the settings and
	// repainted the whole table hundreds of times a second.
	const [liveRatio, setLiveRatio] = useState<number | null>(null);
	const config = useMemo(
		() => (liveRatio === null ? saved : { ...saved, ratio: liveRatio }),
		[saved, liveRatio],
	);
	const stage = useRef<HTMLDivElement>(null);
	const [size, setSize] = useState({ w: 0, h: 0 });
	const seats = useTable(useShallow((s) => s.seats));
	const realMe = useTable((s) => s.me);
	const large = useTable(boardOf);
	const teamsByPlayer = useTable(useShallow((s) => seats.map((id) => s.players[id]?.team ?? null)));
	const online = useNet((s) => s.role !== null);
	// In a replay the bar is its own, which is not hidden.
	const replaying = useReplay((s) => s.isActive !== null);
	const barHidden = useUi((s) => s.table.barHidden) && !replaying;
	const largeColor = useTable((s) => {
		const j = s.players[large];
		const e = j?.team != null ? s.general?.teams.find((x) => x.id === j.team) : undefined;
		return e?.color ?? j?.color ?? "transparent";
	});

	useEffect(() => {
		const el = stage.current;
		if (!el) return;
		const ro = new ResizeObserver(([e]) =>
			setSize({ w: e.contentRect.width, h: e.contentRect.height }),
		);
		ro.observe(el);
		return () => ro.disconnect();
	}, []);

	// The order chosen by hand in «Board layout», if any (`board-order.ts`).
	const custom = useBoardOrder((s) => s.orders[tableKey(seats)]);
	const order = useMemo(
		() => withCustomOrder(boardOrder(seats, realMe, !online), custom),
		[seats, realMe, online, custom],
	);
	const rects = useMemo(() => {
		const teams = order.map((id) => teamsByPlayer[seats.indexOf(id)] ?? null);
		const screen: Rect = { x: 0, y: 0, w: size.w, h: size.h };
		return distribute(order.length, screen, config, Math.max(0, order.indexOf(large)), teams);
	}, [order, teamsByPlayer, seats, size, config, large]);

	const largeRect = rects[Math.max(0, order.indexOf(large))];
	// The center of each miniature as seen from the big board: the arrows coming
	// from that table or going to it come in through there.
	const surrounding = useMemo(() => {
		const m: Partial<Record<number, { x: number; y: number }>> = {};
		if (!largeRect) return m;
		order.forEach((id, i) => {
			const r = rects[i];
			if (id === large || !r) return;
			m[id] = {
				x: r.x + r.w / 2 - largeRect.x,
				y: r.y + r.h / 2 - largeRect.y,
			};
		});
		return m;
	}, [order, rects, largeRect, large]);
	const drag = (e: React.PointerEvent<HTMLDivElement>) => {
		e.preventDefault();
		const el = e.currentTarget;
		el.setPointerCapture(e.pointerId);
		const vertical = config.vertical;
		let ratio: number | null = null;
		let frame = 0;
		const handlePointerMove = (ev: PointerEvent) => {
			const r = stage.current?.getBoundingClientRect();
			if (!r) return;
			const screen: Rect = { x: 0, y: 0, w: r.width, h: r.height };
			ratio = ratioFromPointer(screen, ev.clientX - r.left, ev.clientY - r.top, vertical);
			if (frame) return;
			frame = requestAnimationFrame(() => {
				frame = 0;
				setLiveRatio(ratio);
			});
		};
		const handlePointerUp = () => {
			el.removeEventListener("pointermove", handlePointerMove);
			el.removeEventListener("pointerup", handlePointerUp);
			el.removeEventListener("pointercancel", handlePointerUp);
			el.removeEventListener("lostpointercapture", handlePointerUp);
			cancelAnimationFrame(frame);
			frame = 0;
			if (ratio !== null) change({ ratio: ratio });
			setLiveRatio(null);
		};
		el.addEventListener("pointermove", handlePointerMove);
		el.addEventListener("pointerup", handlePointerUp);
		el.addEventListener("pointercancel", handlePointerUp);
		// The capture can be lost without a `pointerup` (the window loses focus, full screen changes):
		// the drag ends there too.
		el.addEventListener("lostpointercapture", handlePointerUp);
	};

	return (
		<div className="relative size-full">
			<div
				ref={stage}
				className="absolute inset-x-0 bottom-0 overflow-hidden transition-[top] duration-200 motion-reduce:transition-none"
				style={{ top: barHidden ? TAB_MARGIN : BAR_MARGIN }}
			>
				{size.w > 0 && largeRect && (
					<div
						className="absolute"
						style={{
							left: largeRect.x,
							top: largeRect.y,
							width: largeRect.w,
							height: largeRect.h,
						}}
					>
						{/* Same radius as the bottom edge: the playmat does not show through the corners. */}
						<div className="absolute inset-0 overflow-hidden rounded-md">
							<SurroundingBoards.Provider value={surrounding}>
								<ViewedBoard deckId={deckId} />
							</SurroundingBoards.Provider>
						</div>
						<BoardControls />
						<div
							className="pointer-events-none absolute inset-0 z-[6600] rounded-md border-2"
							style={{ borderColor: largeColor }}
						/>
						<TurnRing />
					</div>
				)}
				{size.w > 0 &&
					order.map((id, i) => {
						const r = rects[i];
						if (id === large || !r || r.w <= 0 || r.h <= 0) return null;
						return (
							<div
								key={id}
								className="absolute"
								style={{ left: r.x, top: r.y, width: r.w, height: r.h }}
							>
								<MiniBoard player={id} w={r.w} h={r.h} />
							</div>
						);
					})}
				{size.w > 0 && config.mode === "split" && rects.length === 2 && (
					<div
						role="separator"
						tabIndex={0}
						aria-label={t("Divider between the boards")}
						aria-orientation={config.vertical ? "vertical" : "horizontal"}
						aria-valuemin={Math.round(MIN_RATIO * 100)}
						aria-valuemax={Math.round(MAX_RATIO * 100)}
						aria-valuenow={Math.round(clampRatio(config.ratio) * 100)}
						onPointerDown={drag}
						onKeyDown={(e) => {
							const step =
								e.key === "ArrowLeft" || e.key === "ArrowUp"
									? -0.05
									: e.key === "ArrowRight" || e.key === "ArrowDown"
										? 0.05
										: 0;
							if (step === 0) return;
							e.preventDefault();
							change({ ratio: clampRatio(config.ratio + step) });
						}}
						className="absolute z-[6500] rounded bg-white/0 transition hover:bg-primary/60 focus-visible:bg-primary/60 focus-visible:outline-none"
						style={
							config.vertical
								? {
										left: rects[0].x + rects[0].w - 4,
										top: 0,
										width: GAP + 8,
										height: "100%",
										cursor: "col-resize",
									}
								: {
										top: rects[0].y + rects[0].h - 4,
										left: 0,
										height: GAP + 8,
										width: "100%",
										cursor: "row-resize",
									}
						}
					/>
				)}
			</div>
		</div>
	);
}
