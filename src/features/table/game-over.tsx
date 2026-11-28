import { useEffect, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import type { GameSummary } from "@/bindings/GameSummary";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";
import { call } from "@/lib/ipc";
import { useNet } from "@/stores/net-store";
import { useTable } from "@/stores/table-store";
import { perform } from "./actions";
import { leave } from "./connection";
import { WIN_METHODS } from "./dialogs/finish";
import { formatDuration } from "./game-end-logic";
import { useMatch } from "./matches";
import { viewCurrentReplay } from "./replay";
import { SideboardDialog } from "./sideboard-dialog";

/** The game summary (places, rounds, duration), requested from Rust on ending. */
export function useSummary(): GameSummary | null {
	const end = useTable((s) => s.general?.end ?? null);
	const [r, setR] = useState<GameSummary | null>(null);
	useEffect(() => {
		if (!end) return setR(null);
		let alive = true;
		call("table_summary")
			.then((x) => alive && setR(x))
			.catch(() => alive && setR(null));
		return () => {
			alive = false;
		};
	}, [end]);
	return r;
}

/**
 * **On ending** (`capturas/pablo/21`): who won and how, how each one ended up
 * (and who eliminated them), how long it lasted, and another game or leave.
 */
export function GameOver() {
	const { t } = useLang();
	const end = useTable((s) => s.general?.end ?? null);
	const players = useTable((s) => s.players);
	const seats = useTable(useShallow((s) => s.seats));
	const currentMatch = useMatch();
	const summary = useSummary();
	// Over the network, the host opens the match's next game; the guest only
	// changes their sideboard.
	const isGuest = useNet((s) => s.role) === "player";
	const [hidden, setHidden] = useState(false);
	const [sideboard, setSideboard] = useState(false);
	useEffect(() => {
		if (end) setHidden(false);
	}, [end]);
	// Escape sets it aside to see the table (like "View table").
	useEffect(() => {
		if (!end || hidden) return;
		const keyName = (e: KeyboardEvent) => e.key === "Escape" && setHidden(true);
		window.addEventListener("keydown", keyName);
		return () => window.removeEventListener("keydown", keyName);
	}, [end, hidden]);
	if (!end) return null;
	// Set aside: a button to return to the result (and to "Another game").
	if (hidden && !sideboard)
		return (
			<div className="absolute bottom-3 left-1/2 z-[8800] -translate-x-1/2">
				<Button size="sm" className="rounded-full shadow-lg" onClick={() => setHidden(false)}>
					<Icon icon="game-icons:checkered-flag" className="size-4" />
					{t("See the result")}
				</Button>
			</div>
		);
	const name = (g: number) => players[g]?.name ?? "?";
	const winners = end.winners.map(name);
	const how = WIN_METHODS.find((c) => c.value === end.how)?.name ?? "";
	const state = currentMatch?.state ?? null;
	const decides = state?.finished ?? false;
	return (
		<div className="absolute inset-0 z-[8800] flex items-center justify-center bg-black/60 backdrop-blur-sm">
			<div className="flex max-h-[96%] w-[34rem] max-w-[94%] flex-col items-center gap-2.5 rounded-xl border bg-card p-2.5 py-4 text-center shadow-2xl">
				<Icon icon="game-icons:checkered-flag" className="size-6 text-primary" />
				<h2 className="text-base font-semibold">
					{winners.length === 0
						? seats.length > 1
							? t("Draw##tie")
							: t("The opponent won")
						: t("{quien} won", { quien: winners.join(", ") })}
				</h2>
				<p className="text-xs text-muted-foreground">{t(how)}</p>
				{/* With many players and a short screen (a phone sideways), the summary scrolls. */}
				<ScrollArea className="min-h-0 w-full" viewportClassName="max-h-[55dvh]">
					<div className="flex flex-col items-center gap-2.5 p-0.5">
						{end.note && <p className="text-xs">{end.note}</p>}
						{summary && seats.length > 1 && (
							<div className="flex w-full flex-col gap-0.5 rounded-lg border bg-background/40 p-2 text-xs">
								{summary.placings.map((p) => {
									const j = players[p.player];
									return (
										<div key={p.player} className="flex items-center justify-between gap-2">
											<span className="flex min-w-0 items-center gap-1.5">
												<span className="w-16 shrink-0 text-left whitespace-nowrap text-muted-foreground tabular-nums">
													{t("Place {puesto}", { puesto: p.placing })}
												</span>
												<span
													className="size-2.5 shrink-0 rounded-full"
													style={{ background: j?.color }}
												/>
												<span className="truncate">{name(p.player)}</span>
											</span>
											<span className="shrink-0 text-muted-foreground">
												{p.round === null
													? t("Still standing")
													: p.by === null
														? t("Out in round {r}", { r: p.round })
														: t("Out in round {r}, by {quien}", {
																r: p.round,
																quien: name(p.by),
															})}
											</span>
										</div>
									);
								})}
							</div>
						)}
						{summary && (
							<p className="text-[11px] text-muted-foreground tabular-nums">
								{t("Rounds: {rondas} · Duration: {duracion}", {
									rondas: summary.rounds,
									duracion: formatDuration(summary.durationMs),
								})}
							</p>
						)}
						{state && (
							<div className="flex w-full flex-col gap-1 rounded-lg border bg-background/40 p-2 text-xs">
								<span className="text-muted-foreground">
									{t("Best of {total}: game {actual}", {
										total: state.bestOf,
										actual: state.plays,
									})}
								</span>
								<span className="flex flex-wrap justify-center gap-x-4 gap-y-0.5 tabular-nums">
									{seats.map((id) => (
										<span key={id}>
											{name(id)}: <b>{state.score[id] ?? 0}</b>
										</span>
									))}
								</span>
								{decides && (
									<b className="text-primary">
										{state.winners.length === 0
											? t("The match ends in a draw")
											: t("{quien} wins the match", {
													quien: state.winners.map(name).join(", "),
												})}
									</b>
								)}
							</div>
						)}
					</div>
				</ScrollArea>
				<div className="flex flex-wrap justify-center gap-2.5">
					<Button variant="outline" autoFocus onClick={() => setHidden(true)}>
						{t("View the table")}
					</Button>
					<Button variant="outline" onClick={() => void viewCurrentReplay()}>
						<Icon icon="lucide:history" className="size-4" />
						{t("Watch replay")}
					</Button>
					<Button variant="outline" onClick={() => void leave(false)}>
						<Icon icon="lucide:log-out" className="size-4" />
						{t("Exit")}
					</Button>
					{state
						? !decides &&
							(isGuest ? (
								<Button variant="outline" onClick={() => setSideboard(true)}>
									<Icon icon="lucide:rotate-ccw" className="size-4" />
									{t("Sideboard")}
								</Button>
							) : (
								<Button onClick={() => setSideboard(true)}>
									<Icon icon="lucide:rotate-ccw" className="size-4" />
									{t("Next game")}
								</Button>
							))
						: // Another game is started by the host (Rust does not do it for a guest).
							!isGuest && (
								<Button onClick={() => void perform({ type: "restart" })}>
									<Icon icon="lucide:rotate-ccw" className="size-4" />
									{t("Another game")}
								</Button>
							)}
				</div>
			</div>
			{sideboard && <SideboardDialog onClose={() => setSideboard(false)} />}
		</div>
	);
}
