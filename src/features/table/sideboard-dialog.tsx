import { useEffect, useMemo, useState } from "react";
import { toast } from "sonner";
import type { PlayerId } from "@/bindings/PlayerId";
import type { SideboardView } from "@/bindings/SideboardView";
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
import { call } from "@/lib/ipc";
import { cn } from "@/lib/utils";
import { useNet } from "@/stores/net-store";
import { useTable } from "@/stores/table-store";
import {
	adjust,
	type CardGroup,
	group,
	hasSideboardChange,
	idsFor,
	isValidSideboarding,
	type NameCounts,
	NO_SIDEBOARDING,
	type PlayerSideboarding,
	total,
	useMatch,
} from "./matches";

type SideboardData = { id: PlayerId; deck: CardGroup[]; sideboard: CardGroup[] };

const grouped = (b: SideboardView, id: PlayerId): SideboardData => ({
	id,
	deck: group(b.deck),
	sideboard: group(b.sideboard),
});

/**
 * **The sideboard between two games** of a match: each player swaps cards of the
 * deck for cards of their sideboard (always as many out as in) and, when the
 * next game starts, Rust assembles the new decks. In a local game each one's is
 * changed; over the network each one changes only their own (the guest sends it
 * to the host, who has everyone's decks) and the next game is started by the
 * host.
 */
export function SideboardDialog({ onClose }: { onClose: () => void }) {
	const { t, message: errorMessage } = useLang();
	const currentMatch = useMatch();
	const everyone = useTable((s) => s.seats);
	const me = useTable((s) => s.me);
	const players = useTable((s) => s.players);
	const netRole = useNet((s) => s.role);
	// Over the network, each one only touches their own deck.
	const seats = useMemo(
		() => (netRole !== null && me !== null ? [me] : everyone),
		[netRole, me, everyone],
	);
	const isGuest = netRole === "player";
	const [data, setData] = useState<SideboardData[]>([]);
	const [changes, setChanges] = useState<Record<number, PlayerSideboarding>>({});
	const [current, setCurrent] = useState<PlayerId>(seats[0] ?? 0);
	const [starting, setStarting] = useState(false);

	useEffect(() => {
		let alive = true;
		Promise.all(seats.map(async (id) => grouped(await call("table_sideboard", { player: id }), id)))
			.then((d) => alive && setData(d))
			.catch((e) => {
				if (alive) toast.error(errorMessage(e));
			});
		return () => {
			alive = false;
		};
	}, [seats, errorMessage]);

	const from = data.find((d) => d.id === current);
	const change = changes[current] ?? NO_SIDEBOARDING;
	const allValid = useMemo(() => Object.values(changes).every(isValidSideboarding), [changes]);
	const played = currentMatch?.state?.plays ?? 0;
	const next = played + 1;

	const changeCount = (side: "leaves" | "enters", name: string, delta: number, max: number) =>
		setChanges((c) => {
			const previous = c[current] ?? NO_SIDEBOARDING;
			return {
				...c,
				[current]: { ...previous, [side]: adjust(previous[side], name, delta, max) },
			};
		});

	const start = async () => {
		setStarting(true);
		try {
			for (const d of data) {
				const c = changes[d.id];
				if (!c || !hasSideboardChange(c)) continue;
				await call("table_sideboard_swap", {
					player: d.id,
					leaves: idsFor(d.deck, c.leaves),
					enters: idsFor(d.sideboard, c.enters),
				});
			}
			// The guest only leaves their change: the game is started by the host.
			if (!isGuest) await call("table_next_game");
			onClose();
		} catch (e) {
			toast.error(errorMessage(e));
		} finally {
			setStarting(false);
		}
	};

	return (
		<Dialog open onOpenChange={(o) => !o && onClose()}>
			<AdaptiveDialog className="sm:max-w-2xl" unsavedChanges={false}>
				<DialogHeader>
					<DialogTitle>{t("Sideboard")}</DialogTitle>
					<DialogDescription>
						{t("Swap cards between the deck and the sideboard: as many must come out as go in.")}
					</DialogDescription>
				</DialogHeader>
				{seats.length > 1 && (
					<div className="flex flex-wrap gap-1.5">
						{seats.map((id) => {
							const c = changes[id] ?? NO_SIDEBOARDING;
							return (
								<button
									key={id}
									type="button"
									onClick={() => setCurrent(id)}
									className={cn(
										"rounded-full border px-2.5 py-1 text-xs",
										id === current && "border-primary bg-primary/10",
										!isValidSideboarding(c) && "border-destructive text-destructive",
									)}
								>
									{players[id]?.name ?? "?"}
									{hasSideboardChange(c) && ` · ${total(c.leaves)}`}
								</button>
							);
						})}
					</div>
				)}
				{from && (
					<div className="grid grid-cols-2 gap-2.5">
						<CardColumn
							title={t("Deck ({cuantas})", {
								cuantas: from.deck.reduce((a, g) => a + g.ids.length, 0),
							})}
							groups={from.deck}
							count={change.leaves}
							onTouch={(name, delta, max) => changeCount("leaves", name, delta, max)}
							label={(card) => t("Take {carta} out of the deck", { carta: card })}
						/>
						<CardColumn
							title={t("Sideboard ({cuantas})", {
								cuantas: from.sideboard.reduce((a, g) => a + g.ids.length, 0),
							})}
							groups={from.sideboard}
							count={change.enters}
							onTouch={(name, delta, max) => changeCount("enters", name, delta, max)}
							label={(card) => t("Put {carta} into the deck", { carta: card })}
							empty={t("There are no cards in the sideboard.")}
						/>
					</div>
				)}
				<p
					className={cn(
						"text-xs",
						isValidSideboarding(change) ? "text-muted-foreground" : "text-destructive",
					)}
				>
					{isValidSideboarding(change)
						? t("{sale} out, {entra} in.", {
								sale: total(change.leaves),
								entra: total(change.enters),
							})
						: t("The same number of cards must come out and go in ({sale} out, {entra} in).", {
								sale: total(change.leaves),
								entra: total(change.enters),
							})}
				</p>
				{isGuest && (
					<p className="text-xs text-muted-foreground">{t("The host starts the next game.")}</p>
				)}
				<DialogFooter>
					<Button variant="outline" onClick={onClose}>
						{t("Cancel")}
					</Button>
					<Button disabled={!allValid || starting} onClick={() => void start()}>
						{isGuest ? (
							<Icon icon="lucide:check" className="size-4" />
						) : (
							<Icon icon="lucide:play" className="size-4" />
						)}
						{isGuest ? t("Save") : t("Start game {siguiente}", { siguiente: next })}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

function CardColumn({
	title,
	groups,
	count: counts,
	onTouch: onAdjust,
	label,
	empty,
}: {
	title: string;
	groups: CardGroup[];
	count: NameCounts;
	onTouch: (name: string, delta: number, max: number) => void;
	/** The label of a card's buttons. */
	label: (name: string) => string;
	empty?: string;
}) {
	return (
		<div className="flex min-w-0 flex-col gap-1.5">
			<h3 className="text-xs font-medium">{title}</h3>
			<ScrollArea className="h-72 rounded-lg border">
				<ul className="flex flex-col gap-0.5 p-1">
					{groups.length === 0 && empty && (
						<li className="p-2 text-xs text-muted-foreground">{empty}</li>
					)}
					{groups.map((g) => {
						const n = counts[g.name] ?? 0;
						return (
							<li
								key={g.name}
								className={cn(
									"flex items-center gap-1.5 rounded-md px-1.5 py-0.5 text-xs",
									n > 0 && "bg-primary/10",
								)}
							>
								<span className="min-w-0 flex-1 truncate">{g.name}</span>
								<span className="text-muted-foreground tabular-nums">×{g.ids.length}</span>
								<Stepper
									label={label(g.name)}
									disabled={n === 0}
									onClick={() => onAdjust(g.name, -1, g.ids.length)}
								>
									<Icon icon="lucide:minus" className="size-3" />
								</Stepper>
								<b className="min-w-3 text-center tabular-nums">{n}</b>
								<Stepper
									label={label(g.name)}
									disabled={n >= g.ids.length}
									onClick={() => onAdjust(g.name, 1, g.ids.length)}
								>
									<Icon icon="lucide:plus" className="size-3" />
								</Stepper>
							</li>
						);
					})}
				</ul>
			</ScrollArea>
		</div>
	);
}

function Stepper({
	label,
	disabled,
	onClick,
	children,
}: {
	label: string;
	disabled: boolean;
	onClick: () => void;
	children: React.ReactNode;
}) {
	return (
		<button
			type="button"
			aria-label={label}
			disabled={disabled}
			onClick={onClick}
			className="flex size-5 shrink-0 items-center justify-center rounded-full border bg-background/50 hover:bg-accent disabled:opacity-30"
		>
			{children}
		</button>
	);
}
