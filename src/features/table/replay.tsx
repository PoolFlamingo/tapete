import { useCallback, useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { SelectField } from "@/components/fields";
import { Icon } from "@/components/icon";
import { standaloneTranslation, useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Slider } from "@/components/ui/slider";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { errorMessage } from "@/lib/errors";
import { call } from "@/lib/ipc";
import { useReplay } from "@/stores/replay-store";
import { useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { isSubscribed, subscribe } from "./connection";
import { forgetPositions } from "./flip";
import { formatDuration } from "./game-end-logic";
import { originalsWithoutImage } from "./originals";
import {
	moveDuration,
	nextMilestone,
	pauseBetween,
	previousMilestone,
	SPEEDS,
} from "./replay-logic";

/**
 * **The replay of a finished game** (H3): the table in "view only" with a
 * timeline. Rust (`table/replay.rs`) computes the game at each point; here you
 * only choose where to go, at what pace and as whom you watch.
 */
const EVERYTHING = "everything";

/** Opens a game from the history and goes to the table to watch it. */
export async function viewHistoryReplay(id: string): Promise<boolean> {
	try {
		const v = await call("replay_open", { id });
		useReplay.getState().set(v);
		if (!isSubscribed()) await subscribe();
		void originalsWithoutImage();
		useUi.getState().setView("table");
		return true;
	} catch (e) {
		toast.error(errorMessage(e, standaloneTranslation));
		return false;
	}
}

/** Replays the game that just finished, without leaving the table. */
export async function viewCurrentReplay(): Promise<boolean> {
	try {
		useReplay.getState().set(await call("replay_current"));
		void originalsWithoutImage();
		return true;
	} catch (e) {
		toast.error(errorMessage(e, standaloneTranslation));
		return false;
	}
}

export async function leaveReplay() {
	try {
		await call("replay_leave");
	} catch (e) {
		toast.error(errorMessage(e, standaloneTranslation));
	}
	const fromHistory = useReplay.getState().isActive?.fromHistory ?? false;
	useReplay.getState().set(null);
	if (fromHistory) useTable.getState().close();
}

/** The bottom bar: time, play, jumps, speed and "view as". */
export function ReplayBar() {
	const { t } = useLang();
	const rep = useReplay((s) => s.isActive);
	const put = useReplay((s) => s.set);
	const players = useTable((s) => s.players);
	const seats = useTable((s) => s.seats);
	const [playing, setPlaying] = useState(false);
	const [speed, setSpeed] = useState(1);
	// Only the last destination is requested while dragging: they are not queued.
	const requested = useRef<{ pos: number; como: number | null } | null>(null);
	const inProgress = useRef(false);
	const currentSpeed = useRef(speed);
	currentSpeed.current = speed;

	const goTo = useCallback(
		async (pos: number, how: number | null) => {
			requested.current = { pos, como: how };
			if (inProgress.current) return;
			inProgress.current = true;
			try {
				while (requested.current) {
					const p = requested.current;
					requested.current = null;
					// Before requesting it: the view arrives through the channel and the cards already
					// need to know whether they slide to their new place and for how long.
					const now = useReplay.getState();
					const ms =
						p.como === (now.isActive?.asPlayer ?? null)
							? moveDuration(now.isActive?.pos ?? p.pos, p.pos, currentSpeed.current)
							: 0;
					// A jump does not slide: what came before is not where the cards come from.
					if (ms === 0) forgetPositions();
					now.animate(ms);
					put(await call("replay_seek", { pos: p.pos, asPlayer: p.como }));
				}
			} catch (e) {
				toast.error(errorMessage(e, standaloneTranslation));
				setPlaying(false);
			} finally {
				inProgress.current = false;
			}
		},
		[put],
	);

	const pos = rep?.pos ?? 0;
	const total = rep?.total ?? 0;
	const how = rep?.asPlayer ?? null;

	// Playing: the next event arrives after the real gap, clamped and sped up.
	useEffect(() => {
		if (!playing || !rep) return;
		if (pos >= total) {
			setPlaying(false);
			return;
		}
		const wait = pauseBetween(rep.tMs[pos - 1], rep.tMs[pos], speed);
		const id = window.setTimeout(() => void goTo(pos + 1, how), wait);
		return () => window.clearTimeout(id);
	}, [playing, rep, pos, total, speed, how, goTo]);

	// Shortcuts: space, arrows, Home and End.
	useEffect(() => {
		const handleKey = (e: KeyboardEvent) => {
			const t = e.target as HTMLElement | null;
			if (t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.isContentEditable)) return;
			// A button or the slider with focus already respond to those keys: not twice.
			if (t?.closest("button, [role='slider']")) return;
			if (e.code === "Space") setPlaying((r) => !r);
			else if (e.code === "ArrowRight") void goTo(Math.min(total, pos + 1), how);
			else if (e.code === "ArrowLeft") void goTo(Math.max(0, pos - 1), how);
			else if (e.code === "Home") void goTo(0, how);
			else if (e.code === "End") void goTo(total, how);
			else return;
			e.preventDefault();
		};
		window.addEventListener("keydown", handleKey);
		return () => window.removeEventListener("keydown", handleKey);
	}, [goTo, pos, total, how]);

	if (!rep) return null;
	const milestone = [...rep.milestones].reverse().find((h) => h.pos <= pos);
	const start = rep.tMs[0] ?? 0;
	const now = pos === 0 ? start : (rep.tMs[pos - 1] ?? start);
	const name = (id: number) => players[id]?.name ?? "?";

	return (
		<div
			className="absolute bottom-2 left-1/2 z-[7000] flex w-[min(860px,94%)] -translate-x-1/2 flex-col gap-1.5 rounded-xl border border-white/10 bg-black/70 px-3 py-2 text-white shadow-lg backdrop-blur-md"
			data-tutorial="table-replay"
		>
			<div className="flex items-center gap-2 text-xs">
				<span className="font-medium">{t("Replay")}</span>
				<span className="truncate text-white/70">
					{milestone
						? t("Turn {n} · round {r}", { n: milestone.turn, r: milestone.round }) +
							" · " +
							name(milestone.active)
						: t("Before the first turn")}
				</span>
				<span className="ml-auto text-white/60 tabular-nums">
					{formatDuration(now - start)} / {formatDuration((rep.tMs[total - 1] ?? start) - start)}
				</span>
			</div>
			<div className="relative">
				<Slider
					min={0}
					max={Math.max(1, total)}
					step={1}
					value={[pos]}
					onValueChange={([v]) => void goTo(v ?? 0, how)}
					aria-label={t("Timeline")}
				/>
				{rep.milestones.map((h) => (
					<span
						key={h.pos}
						className="pointer-events-none absolute top-1/2 h-2.5 w-px -translate-y-1/2 bg-white/40"
						style={{ left: `${(h.pos / Math.max(1, total)) * 100}%` }}
					/>
				))}
			</div>
			<div className="flex flex-wrap items-center gap-1">
				<ControlButton help={t("To the start")} onClick={() => void goTo(0, how)}>
					<Icon icon="lucide:skip-back" className="size-4" />
				</ControlButton>
				<ControlButton
					help={t("Previous turn")}
					onClick={() => void goTo(previousMilestone(rep.milestones, pos), how)}
				>
					<Icon icon="lucide:chevrons-left" className="size-4" />
				</ControlButton>
				<ControlButton
					help={playing ? t("Pause") : t("Play##replay")}
					onClick={() => {
						if (!playing && pos >= total) void goTo(0, how);
						setPlaying((r) => !r);
					}}
				>
					{playing ? (
						<Icon icon="lucide:pause" className="size-4" />
					) : (
						<Icon icon="lucide:play" className="size-4" />
					)}
				</ControlButton>
				<ControlButton
					help={t("Next turn")}
					onClick={() => void goTo(nextMilestone(rep.milestones, pos, total), how)}
				>
					<Icon icon="lucide:chevrons-right" className="size-4" />
				</ControlButton>
				<ControlButton help={t("To the end")} onClick={() => void goTo(total, how)}>
					<Icon icon="lucide:skip-forward" className="size-4" />
				</ControlButton>
				<span className="mx-1 whitespace-nowrap text-[11px] text-white/60 tabular-nums">
					{pos} / {total}
				</span>
				<span className="ml-auto flex flex-wrap items-center justify-end gap-1.5 whitespace-nowrap text-[11px]">
					<span className="text-white/60">{t("Speed")}</span>
					<SelectField<string>
						value={String(speed)}
						onChange={(v) => setSpeed(Number(v))}
						options={SPEEDS.map((v) => ({ value: String(v), label: `${v}×` }))}
						width="w-20"
						ariaLabel={t("Speed")}
					/>
					<span className="text-white/60">{t("View as")}</span>
					<SelectField<string>
						value={how === null ? EVERYTHING : String(how)}
						onChange={(v) => void goTo(pos, v === EVERYTHING ? null : Number(v))}
						options={[
							{ value: EVERYTHING, label: t("Everything visible") },
							...seats.map((id) => ({ value: String(id), label: name(id) })),
						]}
						width="w-44"
						ariaLabel={t("View as")}
					/>
					<Button
						size="sm"
						variant="outline"
						className="h-7 border-white/20 bg-transparent text-white hover:bg-white/10 hover:text-white"
						onClick={() => void leaveReplay()}
					>
						<Icon icon="lucide:log-out" className="size-4" />
						{t("Leave replay")}
					</Button>
				</span>
			</div>
		</div>
	);
}

function ControlButton({
	help,
	onClick,
	children,
}: {
	help: string;
	onClick: () => void;
	children: React.ReactNode;
}) {
	return (
		<WithTooltip content={help}>
			<Button
				size="icon-sm"
				variant="ghost"
				onClick={onClick}
				aria-label={help}
				className="text-white hover:bg-white/10 hover:text-white"
			>
				{children}
			</Button>
		</WithTooltip>
	);
}
