import { useEffect, useState } from "react";
import { toast } from "sonner";
import { useShallow } from "zustand/react/shallow";
import type { GameSummary } from "@/bindings/GameSummary";
import type { PressureSummary } from "@/bindings/PressureSummary";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";
import { call } from "@/lib/ipc";
import { useNet } from "@/stores/net-store";
import { useTable } from "@/stores/table-store";
import { perform } from "./actions";
import { ChangeDeckDialog } from "./change-deck-dialog";
import { leave } from "./connection";
import { WIN_METHODS } from "./dialogs/finish";
import { formatDuration } from "./game-end-logic";
import { offersDeckChange, useMatch } from "./matches";
import { viewCurrentReplay } from "./replay";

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
 * What the ghosts that fight did: a simulated pressure, not a forecast. It says what happened, never
 * a percentage or a grade.
 */
function Pressure({ p }: { p: PressureSummary }) {
	const { t } = useLang();
	const rows: [string, string | number][] = [
		[t("Turns in which they attacked you"), p.attacks],
		[t("Life lost"), p.taken],
		[t("Damage that didn't reach you"), p.stopped],
		[t("Ghosts out of the game"), t("{n} of {total}", { n: p.out, total: p.ghosts })],
	];
	return (
		<div className="flex w-full flex-col gap-0.5 rounded-lg border bg-background/40 p-2 text-left text-xs">
			<span className="flex items-center gap-1.5 text-muted-foreground">
				<Icon icon="game-icons:ghost" className="size-3.5 shrink-0" />
				{t("Against the ghosts (simulated pressure)")}
			</span>
			{rows.map(([label, value]) => (
				<span key={label} className="flex items-baseline justify-between gap-2">
					<span className="min-w-0">{label}</span>
					<b className="shrink-0 tabular-nums">{value}</b>
				</span>
			))}
			{p.heldSince !== null && (
				<span className="text-primary">
					{t("You have held since turn {n}: no life lost from then on.", { n: p.heldSince })}
				</span>
			)}
		</div>
	);
}

/**
 * **On ending** (`capturas/pablo/21`): who won and how, how each one ended up
 * (and who eliminated them), how long it lasted, and another game or leave.
 */
export function GameOver() {
	const { t, message: errorMessage } = useLang();
	const end = useTable((s) => s.general?.end ?? null);
	const players = useTable((s) => s.players);
	const seats = useTable(useShallow((s) => s.seats));
	const currentMatch = useMatch();
	const summary = useSummary();
	// Over the network, the host opens the next game; the guest, if the game allows it,
	// only changes their deck.
	const netRole = useNet((s) => s.role);
	const isGuest = netRole === "player";
	const [hidden, setHidden] = useState(false);
	const [changingDeck, setChangingDeck] = useState(false);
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
	const state = currentMatch?.state ?? null;
	const decides = state?.finished ?? false;
	// The main action: whoever runs the game starts another one in a tap (with a match, the next
	// game); a guest only waits for the host to start it. There is no sideboard: what is played is
	// the list, and changing deck is a separate button, only if the game allows it.
	const another = !isGuest ? (state ? !decides : true) : false;
	const startAnother = () => {
		if (!state) return void perform({ type: "restart" });
		call("table_next_game").catch((e) => toast.error(errorMessage(e)));
	};
	const anotherLabel = state ? t("Next game") : t("Another game");
	const waitingForHost = isGuest && !decides;
	// A spectator has no deck to change.
	const changeDeck = netRole !== "spectator" && offersDeckChange(currentMatch);
	// Set aside: a button to return to the result and the one for another game.
	if (hidden && !changingDeck)
		return (
			<div className="absolute inset-x-0 bottom-3 z-[8800] mx-auto flex w-fit items-center gap-2">
				<Button
					size="sm"
					className="rounded-full shadow-lg"
					variant={another ? "outline" : "default"}
					onClick={() => setHidden(false)}
				>
					<Icon icon="game-icons:checkered-flag" className="size-4" />
					{t("See the result")}
				</Button>
				{another && (
					<Button size="sm" className="rounded-full shadow-lg" onClick={startAnother}>
						<Icon icon="lucide:rotate-ccw" className="size-4" />
						{anotherLabel}
					</Button>
				)}
				{waitingForHost && (
					<span className="rounded-full bg-card px-3 py-1.5 text-xs shadow-lg">
						{t("Waiting for the host to start another one")}
					</span>
				)}
			</div>
		);
	const name = (g: number) => players[g]?.name ?? "?";
	const winners = end.winners.map(name);
	const how = WIN_METHODS.find((c) => c.value === end.how)?.name ?? "";
	return (
		<div className="enter-fade absolute inset-0 z-[8800] flex items-center justify-center bg-black/60 backdrop-blur-sm">
			<div className="entra flex max-h-[96%] w-[34rem] max-w-[94%] flex-col items-center gap-2.5 rounded-xl border bg-card p-2.5 py-4 text-center shadow-2xl">
				<Icon icon="game-icons:checkered-flag" className="size-6 text-primary" />
				<h2 className="text-base font-semibold">
					{winners.length === 0
						? seats.length > 1
							? t("Draw##tie")
							: t("The opponent won")
						: t("{who} won", { who: winners.join(", ") })}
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
													{t("Place {place}", { place: p.placing })}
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
														: t("Out in round {r}, by {who}", {
																r: p.round,
																who: name(p.by),
															})}
											</span>
										</div>
									);
								})}
							</div>
						)}
						{summary && (
							<p className="text-[11px] text-muted-foreground tabular-nums">
								{t("Rounds: {rounds} · Duration: {duration}", {
									rounds: summary.rounds,
									duration: formatDuration(summary.durationMs),
								})}
							</p>
						)}
						{summary?.pressure && <Pressure p={summary.pressure} />}
						{state && (
							<div className="flex w-full flex-col gap-1 rounded-lg border bg-background/40 p-2 text-xs">
								<span className="text-muted-foreground">
									{t("Best of {total}: game {current}", {
										total: state.bestOf,
										current: state.plays,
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
											: t("{who} wins the match", {
													who: state.winners.map(name).join(", "),
												})}
									</b>
								)}
							</div>
						)}
					</div>
				</ScrollArea>
				<div className="flex flex-wrap justify-center gap-2.5">
					{another && (
						<Button autoFocus onClick={startAnother}>
							<Icon icon="lucide:rotate-ccw" className="size-4" />
							{anotherLabel}
						</Button>
					)}
					{changeDeck && (
						<Button variant="outline" onClick={() => setChangingDeck(true)}>
							<Icon icon="game-icons:card-exchange" className="size-4" />
							{t("Change deck")}
						</Button>
					)}
					<Button variant="outline" autoFocus={!another} onClick={() => setHidden(true)}>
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
				</div>
				{waitingForHost && (
					<p className="text-center text-xs text-muted-foreground">
						{t("Waiting for the host to start another one")}
					</p>
				)}
			</div>
			{changingDeck && <ChangeDeckDialog onClose={() => setChangingDeck(false)} />}
		</div>
	);
}
