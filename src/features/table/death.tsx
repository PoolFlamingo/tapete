import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { useShallow } from "zustand/react/shallow";
import type { Cause } from "@/bindings/Cause";
import type { PlayerId } from "@/bindings/PlayerId";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { SelectField } from "@/components/fields";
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
import { useNet } from "@/stores/net-store";
import { useTable } from "@/stores/table-store";
import { perform } from "./actions";
import { useDamageSource } from "./damage-source";
import { causeKey, defaultEliminator, LOG_WAIT_MS } from "./death-logic";
import { standingWinners } from "./game-end-logic";
import { useScreen } from "./screen";

const NOBODY = "nadie";

/** The cause, with the figure behind it (the one the player's table sees). */
function useReason() {
	const { t } = useLang();
	const players = useTable((s) => s.players);
	return (id: PlayerId, c: Cause): string => {
		const j = players[id];
		switch (c.type) {
			case "life":
				return t("Life at 0 or less.");
			case "poison":
				return t("Poison: {cuantos}", { cuantos: j?.poison ?? 0 });
			case "commander":
				return t("Commander damage: {cuantos}", {
					cuantos: j?.commanderDamage[c.card] ?? 0,
				});
		}
	};
}

/**
 * **Death, confirmed by whoever dies** (G8). Rust reports that someone reached 0
 * life, the poison limit or a commander's (`PlayerView.fueraDeJuego`) and that
 * person confirms "Are you out?" (and by whom). In a local game, the player
 * confirms for each seat. For the others, over the network, it is a non-blocking
 * notice: after 15 s without an answer, anyone can record their death. With the
 * "Warn at 0 life" assist turned off, none of this happens.
 */
export function Eliminations() {
	const notify = useTable((s) => s.options?.assists.warnZeroLife ?? false);
	const end = useTable((s) => s.general?.end != null);
	const spectator = useNet((s) => s.role === "spectator");
	if (!notify || end || spectator) return null;
	return (
		<>
			<ConfirmElimination />
			<OthersNotices />
			<LastStanding />
		</>
	);
}

function useControlled(): PlayerId[] {
	const seats = useTable(useShallow((s) => s.seats));
	const me = useTable((s) => s.me ?? 0);
	const online = useNet((s) => s.role !== null);
	return online ? seats.filter((id) => id === me) : seats;
}

function ConfirmElimination() {
	const { t } = useLang();
	const reasonFor = useReason();
	const controlledPlayers = useControlled();
	const players = useTable((s) => s.players);
	const seats = useTable(useShallow((s) => s.seats));
	const active = useTable((s) => s.general?.turn.active ?? 0);
	const me = useTable((s) => s.me ?? 0);
	const last = useDamageSource((s) => s.last);
	// "I'm still in": the same thing is not asked again (until the cause changes).
	const [dismissed, setDismissed] = useState<Record<number, string>>({});
	const [chosen, setChosen] = useState<{ player: PlayerId; by: PlayerId | null } | null>(null);

	useEffect(() => {
		setDismissed((d) => {
			let handleChange = false;
			const n = { ...d };
			for (const id of Object.keys(d).map(Number)) {
				if (players[id]?.outOfGame == null) {
					delete n[id];
					handleChange = true;
				}
			}
			return handleChange ? n : d;
		});
	}, [players]);

	const pending = controlledPlayers.find((id) => {
		const c = players[id]?.outOfGame;
		return c != null && players[id]?.eliminated == null && dismissed[id] !== causeKey(c);
	});
	if (pending === undefined) return null;
	const j = players[pending];
	const cause = j?.outOfGame;
	if (!j || !cause) return null;
	const living = seats.filter((id) => players[id]?.eliminated == null);
	const fallback = defaultEliminator({
		cause: cause,
		player: pending,
		isActive: active,
		lastDamage: last[pending],
		alive: living,
	});
	const by = chosen?.player === pending ? chosen.by : fallback;
	const others = living.filter((id) => id !== pending);
	const isMe = pending === me && useNet.getState().role !== null;
	return (
		<Dialog
			open
			onOpenChange={(o) => {
				if (!o) setDismissed((d) => ({ ...d, [pending]: causeKey(cause) }));
			}}
		>
			<AdaptiveDialog className="sm:max-w-sm" unsavedChanges={false}>
				<DialogHeader>
					<DialogTitle className="flex items-center gap-2">
						<Icon icon="game-icons:death-skull" className="size-4 text-rose-400" />
						{isMe
							? t("Are you out of the game?")
							: t("Is {quien} out of the game?", { quien: j.name })}
					</DialogTitle>
					<DialogDescription>{reasonFor(pending, cause)}</DialogDescription>
				</DialogHeader>
				{others.length > 0 && (
					<div className="flex items-center justify-between gap-2.5 text-xs">
						<span>{t("Eliminated by")}</span>
						<SelectField<string>
							value={by === null ? NOBODY : String(by)}
							onChange={(v) => setChosen({ player: pending, by: v === NOBODY ? null : Number(v) })}
							options={[
								{ value: NOBODY, label: t("Nobody in particular") },
								...others.map((id) => ({
									value: String(id),
									label: players[id]?.name ?? "",
								})),
							]}
							width="w-44"
						/>
					</div>
				)}
				<DialogFooter>
					<Button
						variant="outline"
						onClick={() => setDismissed((d) => ({ ...d, [pending]: causeKey(cause) }))}
					>
						{t("I'm still in")}
					</Button>
					<Button
						variant="destructive"
						onClick={() => void perform({ type: "eliminate", player: pending, by: by })}
					>
						<Icon icon="game-icons:death-skull" className="size-4" />
						{isMe ? t("I'm out") : t("They're out")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

/**
 * Over the network, the others' notices: when a player reaches a limit a notice
 * appears and, after 15 s without their confirmation, the notice offers to
 * record it.
 */
function OthersNotices() {
	const { t } = useLang();
	const reasonFor = useReason();
	const online = useNet((s) => s.role !== null);
	const me = useTable((s) => s.me ?? 0);
	const seats = useTable(useShallow((s) => s.seats));
	const players = useTable((s) => s.players);
	const active = useTable((s) => s.general?.turn.active ?? 0);
	const timers = useRef<Map<number, number>>(new Map());
	const notifiedPlayers = useRef<Map<number, string>>(new Map());

	useEffect(() => {
		if (!online) return;
		const living = seats.filter((id) => players[id]?.eliminated == null);
		for (const id of seats) {
			if (id === me) continue;
			const j = players[id];
			const c = j?.outOfGame;
			const key = c && j?.eliminated == null ? causeKey(c) : null;
			if (key === null || !c || !j) {
				if (notifiedPlayers.current.has(id)) {
					notifiedPlayers.current.delete(id);
					toast.dismiss(`muerte-${id}`);
					const r = timers.current.get(id);
					if (r !== undefined) window.clearTimeout(r);
					timers.current.delete(id);
				}
				continue;
			}
			if (notifiedPlayers.current.get(id) === key) continue;
			notifiedPlayers.current.set(id, key);
			toast.warning(
				t("{quien} has hit a limit. {motivo}", {
					quien: j.name,
					motivo: reasonFor(id, c),
				}),
				{ id: `muerte-${id}`, duration: LOG_WAIT_MS },
			);
			const oldIndex = timers.current.get(id);
			if (oldIndex !== undefined) window.clearTimeout(oldIndex);
			timers.current.set(
				id,
				window.setTimeout(() => {
					const m = useTable.getState();
					const by = defaultEliminator({
						cause: c,
						player: id,
						isActive: m.general?.turn.active ?? active,
						lastDamage: undefined,
						alive: living,
					});
					toast.warning(
						t("{quien} hasn't confirmed whether they're out. Mark them out?", { quien: j.name }),
						{
							id: `muerte-${id}`,
							duration: Number.POSITIVE_INFINITY,
							action: {
								label: t("Mark as out"),
								onClick: () => void perform({ type: "eliminate", player: id, by: by }),
							},
						},
					);
				}, LOG_WAIT_MS),
			);
		}
	}, [online, me, seats, players, active, t, reasonFor]);

	useEffect(
		() => () => {
			for (const r of timers.current.values()) window.clearTimeout(r);
			timers.current.clear();
		},
		[],
	);
	return null;
}

/**
 * When only one remains standing (or one team), proposes ending the game with
 * them already marked as winner. Once each time it happens; if the death is
 * undone, the notice goes away.
 */
function LastStanding() {
	const { t } = useLang();
	const seats = useTable(useShallow((s) => s.seats));
	const players = useTable((s) => s.players);
	// Ending everyone's game is up to the host (and the local game).
	const canManage = useNet((s) => s.role === null || s.role === "host");
	const notified = useRef<string>("");
	useEffect(() => {
		if (!canManage) return;
		const wins = standingWinners(seats, (id) => {
			const j = players[id];
			return j ? { eliminated: j.eliminated != null, team: j.team } : undefined;
		});
		const key = wins.join(",");
		if (key === notified.current) return;
		notified.current = key;
		if (wins.length === 0) {
			toast.dismiss("solo-queda");
			return;
		}
		toast(
			t("Only {quien} is left standing. End the game?", {
				quien: wins.map((id) => players[id]?.name ?? "?").join(", "),
			}),
			{
				id: "solo-queda",
				duration: Number.POSITIVE_INFINITY,
				action: {
					label: t("End the game"),
					onClick: () => useScreen.getState().open({ kind: "terminar" }),
				},
				cancel: { label: t("Keep playing"), onClick: () => {} },
			},
		);
	}, [seats, players, t, canManage]);
	useEffect(() => () => void toast.dismiss("solo-queda"), []);
	return null;
}
