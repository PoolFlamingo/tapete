import { useMemo } from "react";
import { useShallow } from "zustand/react/shallow";
import type { CardId } from "@/bindings/CardId";
import type { PlayerId } from "@/bindings/PlayerId";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import {
	Dialog,
	DialogBody,
	DialogDescription,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { ScrollArea } from "@/components/ui/scroll-area";
import { useFormFactor } from "@/lib/form-factor";
import { cn } from "@/lib/utils";
import { useTable } from "@/stores/table-store";
import { perform } from "../actions";
import { type CommanderInfo, commandersOf, safeDelta, taxOf } from "../commander-damage";
import { HoldStepButton } from "../hold-step";
import { useScreen } from "../screen";

const close = () => useScreen.getState().open(null);

/** The table's width: the players' column and one per commander, in px. */
const tableWidth = (commanders: number) => 112 + commanders * 132;

/**
 * **The commander damage table**: who has taken how much from each commander on
 * the table (the rows are the players and the columns, the commanders), and
 * under each commander the number of times it has been cast and its tax. It is
 * only bookkeeping: the engine lowers life with each point.
 *
 * On a phone where the table does not fit (upright, from three commanders on; sideways, with
 * several players with several of them) each commander is a card with the players under it:
 * nothing scrolls sideways.
 */
export function CommanderDamageDialog() {
	const { t } = useLang();
	const cards = useTable((s) => s.cards);
	// `commandersOf` makes new objects: computed apart from the selector.
	const commanders = useMemo(() => commandersOf(cards), [cards]);
	const seats = useTable(useShallow((s) => s.seats));
	const limit = useTable((s) => s.options?.commanderDamageLimit ?? 21);
	const { size, horizontal } = useFormFactor();
	const stacked = size === "phone" && tableWidth(commanders.length) > (horizontal ? 720 : 376);
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-4xl" unsavedChanges={false}>
				<DialogHeader>
					<DialogTitle>{t("Commander damage")}</DialogTitle>
					<DialogDescription>
						{t(
							"How much each player has taken from each commander. At {limit} or more from a single one, they're out.",
							{ limit: limit },
						)}
					</DialogDescription>
				</DialogHeader>
				{commanders.length === 0 ? (
					<p className="p-2.5 text-center text-xs text-muted-foreground">
						{t("There are no commanders on the table.")}
					</p>
				) : stacked ? (
					<DialogBody>
						<ul className="grid grid-cols-[minmax(0,1fr)] items-start gap-2 p-1 text-xs landscape:grid-cols-[repeat(2,minmax(0,1fr))]">
							{commanders.map((c) => (
								<StackedCommander key={c.id} c={c} seats={seats} limit={limit} />
							))}
						</ul>
					</DialogBody>
				) : (
					<ScrollArea className="max-h-[60vh]">
						<table
							className="w-full table-fixed border-separate border-spacing-1 text-xs"
							style={{ minWidth: tableWidth(commanders.length) }}
						>
							<thead>
								<tr>
									<th className="w-28 text-left font-medium text-muted-foreground">
										{t("Player")}
									</th>
									{commanders.map((c) => (
										<CommanderHeading key={c.id} c={c} />
									))}
								</tr>
							</thead>
							<tbody>
								{seats.map((j) => (
									<PlayerRow key={j} player={j} commanders={commanders} limit={limit} />
								))}
							</tbody>
						</table>
					</ScrollArea>
				)}
			</AdaptiveDialog>
		</Dialog>
	);
}

function PlayerDot({ player }: { player: PlayerId }) {
	const color = useTable((s) => s.players[player]?.color ?? "transparent");
	return <span className="size-2 shrink-0 rounded-full" style={{ background: color }} />;
}

/** A commander on the phone: its tax and, under it, what each of the others has taken. */
function StackedCommander({
	c,
	seats,
	limit,
}: {
	c: CommanderInfo;
	seats: PlayerId[];
	limit: number;
}) {
	return (
		<li className="flex flex-col gap-1 rounded-lg border bg-card/50 p-2">
			<div className="flex min-w-0 items-center gap-1.5 text-sm font-medium">
				<PlayerDot player={c.owner} />
				<span className="truncate">{c.name}</span>
			</div>
			<CastCount c={c} />
			{seats.map((j) => (
				<StackedPlayer key={j} player={j} commander={c} limit={limit} />
			))}
		</li>
	);
}

function StackedPlayer({
	player,
	commander,
	limit,
}: {
	player: PlayerId;
	commander: CommanderInfo;
	limit: number;
}) {
	const name = useTable((s) => s.players[player]?.name ?? "");
	const out = useTable((s) => s.players[player]?.eliminated != null);
	const damage = useTable((s) => s.players[player]?.commanderDamage[commander.id] ?? 0);
	// Its owner takes none from it: there is only something to do if too much was noted.
	if (commander.owner === player && damage === 0) return null;
	return (
		<div
			className={cn(
				"flex min-w-0 items-center gap-2 rounded-md border px-2 py-0.5",
				out && "opacity-50",
				damage >= limit && "border-rose-500 bg-rose-500/15 text-rose-400",
			)}
		>
			<PlayerDot player={player} />
			<span className="min-w-0 flex-1 truncate">{name}</span>
			<DamageSteps player={player} commander={commander} />
		</div>
	);
}

/** The times it counts for its tax, and the tax. */
function CastCount({ c }: { c: CommanderInfo }) {
	const { t } = useLang();
	const castCount = useTable((s) => s.players[c.owner]?.castCount[c.id] ?? 0);
	const tax = useTable((s) => taxOf(s.players[c.owner], c.id));
	return (
		<div className="mt-1 flex items-center justify-between gap-1 text-[10px] text-muted-foreground">
			<span>{t("Tax: {cost}", { cost: tax })}</span>
			<span className="flex items-center gap-0.5">
				<StepButton
					label={t("One less time")}
					disabled={castCount === 0}
					onClick={() => void perform({ type: "castCount", commander: c.id, delta: -1 })}
				>
					<Icon icon="lucide:minus" className="size-3" />
				</StepButton>
				<b className="min-w-3 text-center tabular-nums">{castCount}</b>
				<StepButton
					label={t("One more time")}
					onClick={() => void perform({ type: "castCount", commander: c.id, delta: 1 })}
				>
					<Icon icon="lucide:plus" className="size-3" />
				</StepButton>
			</span>
		</div>
	);
}

function CommanderHeading({ c }: { c: CommanderInfo }) {
	return (
		<th className="rounded-md border bg-card/50 p-1.5 align-top font-normal">
			<div className="flex items-center gap-1 font-medium">
				<PlayerDot player={c.owner} />
				<span className="truncate">{c.name}</span>
			</div>
			<CastCount c={c} />
		</th>
	);
}

function PlayerRow({
	player,
	commanders,
	limit,
}: {
	player: PlayerId;
	commanders: CommanderInfo[];
	limit: number;
}) {
	const name = useTable((s) => s.players[player]?.name ?? "");
	const out = useTable((s) => s.players[player]?.eliminated != null);
	return (
		<tr className={cn(out && "opacity-50")}>
			<th className="rounded-md border bg-card/50 p-1.5 text-left font-medium">
				<span className="flex items-center gap-1">
					<PlayerDot player={player} />
					<span className="truncate">{name}</span>
				</span>
			</th>
			{commanders.map((c) => (
				<DamageCell key={c.id} player={player} commander={c} limit={limit} />
			))}
		</tr>
	);
}

function DamageCell({
	player,
	commander,
	limit,
}: {
	player: PlayerId;
	commander: CommanderInfo;
	limit: number;
}) {
	const damage = useTable((s) => s.players[player]?.commanderDamage[commander.id] ?? 0);
	return (
		<td
			className={cn(
				"rounded-md border p-1 text-center",
				commander.owner === player && "bg-muted/30 text-muted-foreground",
				damage >= limit && "border-rose-500 bg-rose-500/15 text-rose-400",
			)}
		>
			<DamageSteps player={player} commander={commander} />
		</td>
	);
}

/** The damage of a commander to a player, with its buttons. */
function DamageSteps({ player, commander }: { player: PlayerId; commander: CommanderInfo }) {
	const { t } = useLang();
	const damage = useTable((s) => s.players[player]?.commanderDamage[commander.id] ?? 0);
	const name = useTable((s) => s.players[player]?.name ?? "");
	// A commander does not deal commander damage to its owner: the cell is disabled
	// (you can only remove what was already there, in case too much was noted).
	const own = commander.owner === player;
	// Held, it repeats faster than the view may come back: the current value is read each time.
	const handleMove = (delta: number) => {
		const now = useTable.getState().players[player]?.commanderDamage[commander.id] ?? 0;
		void perform({
			type: "commanderDamage",
			player: player,
			commander: commander.id as CardId,
			delta: safeDelta(now, delta),
		});
	};
	return (
		<span className="flex items-center justify-center gap-1">
			<HoldStepButton
				className={STEP_BUTTON}
				sign={-1}
				label={t("Remove {commander} damage from {player}", {
					commander: commander.name,
					player: name,
				})}
				disabled={damage === 0}
				onStep={handleMove}
			>
				<Icon icon="lucide:minus" className="size-3" />
			</HoldStepButton>
			<b className="min-w-5 text-sm tabular-nums">{damage}</b>
			<HoldStepButton
				className={STEP_BUTTON}
				label={t("Deal {commander} damage to {player}", {
					commander: commander.name,
					player: name,
				})}
				sign={1}
				disabled={own}
				onStep={handleMove}
			>
				<Icon icon="lucide:plus" className="size-3" />
			</HoldStepButton>
		</span>
	);
}

const STEP_BUTTON =
	"flex size-5 items-center justify-center [[data-touch]_&]:size-8 rounded-full border bg-background/50 hover:bg-accent disabled:opacity-30";

function StepButton({
	label,
	disabled,
	onClick,
	children,
}: {
	label: string;
	disabled?: boolean;
	onClick: () => void;
	children: React.ReactNode;
}) {
	return (
		<button
			type="button"
			aria-label={label}
			disabled={disabled}
			onClick={onClick}
			className={STEP_BUTTON}
		>
			{children}
		</button>
	);
}
