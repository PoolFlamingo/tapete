import { type ReactNode, useState } from "react";
import type { CardId } from "@/bindings/CardId";
import type { Fight } from "@/bindings/Fight";
import { ConfirmDialog } from "@/components/confirm";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	DropdownMenu,
	DropdownMenuContent,
	DropdownMenuItem,
	DropdownMenuSeparator,
	DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { cn } from "@/lib/utils";
import { useTable } from "@/stores/table-store";
import { destination, moveCards, perform } from "../actions";
import { buryDead, useCombatLeft } from "../combat-deaths";
import * as op from "../operations";
import { type AttackGroup, clashesOf, fightsAgainst, ghostAttackers } from "./attack";
import { seatName } from "./logic";
import { clashText } from "./texts";

/**
 * **The ghosts' attack, to answer it** (`Turn.ghosts`): what the combat panel shows besides an
 * ordinary combat. Nothing here decides a rule: each button is an action that already existed.
 */

/** The attackers of a combat: one per row and, on a phone sideways, where height is short, two. */
export const ATTACKER_ROWS =
	"flex flex-col gap-1.5 landscape:[[data-form-factor=phone]_&]:grid landscape:[[data-form-factor=phone]_&]:grid-cols-2";

/** One ghost's attackers in a row that opens: «Ghost 3 · 2 creatures · 5 damage». */
export function GhostGroup({
	group,
	folded,
	children,
}: {
	group: AttackGroup;
	folded: boolean;
	children: ReactNode;
}) {
	const { t } = useLang();
	const [open, setOpen] = useState(!folded);
	const name = useTable((s) => seatName(s, group.seat, t));
	return (
		<li className="flex flex-col gap-1.5">
			<button
				type="button"
				aria-expanded={open}
				onClick={() => setOpen(!open)}
				className="flex min-w-0 items-center gap-1.5 rounded-lg bg-muted/50 px-2 py-1 text-left"
			>
				<Icon icon="game-icons:ghost" className="size-4 shrink-0" />
				<span className="min-w-0 flex-1 truncate">
					<b>{name}</b>
					{" · "}
					{t("{n} creatures##attack", { n: group.attackers.length })}
					{" · "}
					{t("{n} damage##attack", { n: group.damage })}
				</span>
				<Icon
					icon="lucide:chevron-down"
					className={cn("size-3.5 shrink-0 opacity-70", open && "rotate-180")}
				/>
			</button>
			{open && <ul className={ATTACKER_ROWS}>{children}</ul>}
		</li>
	);
}

/** What the ghosts did to each other this turn, in one line. */
export function ClashLine() {
	const { t } = useLang();
	const general = useTable((s) => s.general);
	const players = useTable((s) => s.players);
	const clashes = clashesOf(general);
	const cards = useTable((s) => s.cards);
	if (clashes.length === 0) return null;
	return (
		<p className="text-[11px] text-muted-foreground">
			{clashes.map((c) => clashText(c, { players, general, cards }, t)).join(" · ")}
		</p>
	);
}

/** «All the attackers…»: what an instant or a card like Settle the Wreckage does to all of them. */
export function AttackersMenu({ fight }: { fight: Fight }) {
	const { t } = useLang();
	const cards = useTable((s) => s.cards);
	const me = useTable((s) => s.me);
	const ids = ghostAttackers(fight, cards);
	if (ids.length === 0 || me === null) return null;
	const to = (zone: "exile" | "graveyard" | "hand", list: CardId[]) =>
		void moveCards(list, destination(zone));
	return (
		<DropdownMenu>
			<DropdownMenuTrigger asChild>
				<Button size="sm" variant="outline" className="min-w-0 [[data-touch]_&]:min-h-10">
					<Icon icon="game-icons:crossed-swords" />
					<span className="truncate">{t("All the attackers…")}</span>
				</Button>
			</DropdownMenuTrigger>
			<DropdownMenuContent align="start" className="z-[9000] w-64">
				<DropdownMenuItem onSelect={() => to("exile", ids)}>
					<Icon icon="game-icons:portal" />
					{t("Exile them")}
				</DropdownMenuItem>
				<DropdownMenuItem onSelect={() => to("graveyard", ids)}>
					<Icon icon="game-icons:tombstone" />
					{t("Destroy them")}
				</DropdownMenuItem>
				<DropdownMenuItem onSelect={() => to("hand", ids)}>
					<Icon icon="lucide:hand" />
					{t("Return them to the hand")}
				</DropdownMenuItem>
				<DropdownMenuSeparator />
				<DropdownMenuItem onSelect={() => void perform({ type: "removeArrows", from: null })}>
					<Icon icon="lucide:x" />
					{t("Take them out of the combat")}
				</DropdownMenuItem>
				<DropdownMenuItem
					onSelect={() =>
						void perform({
							type: "combatEffect",
							player: me,
							effect: "~Prevent combat damage",
							value: true,
						})
					}
				>
					<Icon icon="game-icons:fog" />
					{t("Prevent the combat damage of this turn")}
				</DropdownMenuItem>
			</DropdownMenuContent>
		</DropdownMenu>
	);
}

/** The attack is over (confirmed, exiled…): my turn starts when I say so. */
export function MyTurnButton() {
	const { t } = useLang();
	return (
		<Button
			size="sm"
			className="pointer-events-auto rounded-full shadow-lg"
			onClick={() => void op.passTurn()}
		>
			<Icon icon="lucide:skip-forward" />
			{t("My turn")}
		</Button>
	);
}

/** What is asked before the turn passes: the damage not confirmed, or who has not been buried. */
export function PassQuestionDialog() {
	const { t } = useLang();
	const q = useCombatLeft((s) => s.question);
	const cards = useTable((s) => s.cards);
	const close = () => useCombatLeft.setState({ question: null });
	if (!q) return null;
	if (q.kind === "damage") {
		return (
			<ConfirmDialog
				isOpen
				onClose={close}
				title={t("Their damage isn't confirmed")}
				description={t(
					"The ghosts' attack is still on the table. If your turn starts now, it does nothing to you.",
				)}
				action={t("Without damage")}
				onConfirm={() => void op.passTurnNow()}
				alternativeAction={{ text: t("Confirm the damage"), onClick: confirmTheirDamage }}
			/>
		);
	}
	return (
		<ConfirmDialog
			isOpen
			onClose={close}
			title={t("Would die: {names}", {
				names: q.ids.map((id) => cards[id]?.origin?.name ?? t("a card")).join(", "),
			})}
			description={t("The last combat says so, and they are still on the table.")}
			action={t("Leave them there")}
			onConfirm={() => void op.passTurnNow()}
			alternativeAction={{
				text: t("To the graveyard"),
				onClick: async () => (await buryDead(q.ids)) && (await op.passTurnNow()),
			}}
		/>
	);
}

async function confirmTheirDamage(): Promise<boolean> {
	const m = useTable.getState();
	if (!m.general || m.me === null) return false;
	for (const f of fightsAgainst(m.general, m.me)) {
		const ok = await perform({ type: "resolveCombat", against: f.defender, outcome: f.outcome });
		if (!ok) return false;
	}
	return true;
}
