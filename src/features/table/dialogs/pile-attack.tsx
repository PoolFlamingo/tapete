import { useMemo, useState } from "react";
import type { CardId } from "@/bindings/CardId";
import type { Endpoint } from "@/bindings/Endpoint";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogBody,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { NONE, useTable } from "@/stores/table-store";
import { HoldStepButton } from "../hold-step";
import { ghostName } from "../mobile/life-logic";
import { pileTargets, withPart } from "../pile-attack";
import { pileSize } from "../piles";
import { useScreen } from "../screen";
import { splitAttack } from "../targeting";

const close = () => useScreen.getState().open(null);

const STEP =
	"flex size-7 shrink-0 items-center justify-center rounded-md border hover:bg-accent disabled:opacity-30";

/** **A pile that attacks several targets**: how many go to each one; the rest stay. */
export function PileAttackDialog({ pile }: { pile: CardId }) {
	const { t } = useLang();
	const card = useTable((s) => s.cards[pile]);
	const cards = useTable((s) => s.cards);
	const players = useTable((s) => s.players);
	const variants = useTable((s) => s.variants);
	const general = useTable((s) => s.general);
	const others = useTable((s) => s.general?.extraGhosts ?? NONE).length;
	const size = card ? pileSize({ cards }, card) : 0;
	const targets = useMemo(
		() => (card ? pileTargets({ cards, players, variants, general }, card) : []),
		[card, cards, players, variants, general],
	);
	// By target and not by place: the list may change while it is open (someone is out).
	const [chosen, setChosen] = useState<Record<string, number>>({});
	if (!card) return null;
	const parts = targets.map((e) => chosen[keyOf(e)] ?? 0);
	const sent = parts.reduce((n, x) => n + x, 0);
	const name = (e: Endpoint) => {
		if (e.type === "player") return players[e.id]?.name ?? "?";
		if (e.type === "card") return cards[e.id]?.origin?.name ?? t("a card");
		return ghostName(t, e.type === "ghost" ? null : e.id, others);
	};
	const change = (i: number, delta: number) => {
		const next = withPart(parts, i, delta, size);
		setChosen(Object.fromEntries(targets.map((e, j) => [keyOf(e), next[j] ?? 0])));
	};
	const attack = () => {
		close();
		void splitAttack(
			pile,
			targets.flatMap((e, i): [Endpoint, number][] => {
				const n = parts[i] ?? 0;
				return n > 0 ? [[e, n]] : [];
			}),
			t,
		);
	};
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-sm" unsavedChanges={false}>
				<DialogHeader>
					<DialogTitle>
						{t("Attack with {name}", { name: `${card.origin?.name ?? t("a card")} ×${size}` })}
					</DialogTitle>
					<DialogDescription>
						{t("How many attack each target. The ones left over stay where they are.")}
					</DialogDescription>
				</DialogHeader>
				<DialogBody>
					{targets.length === 0 ? (
						<p className="p-2.5 text-center text-xs text-muted-foreground">
							{t("There is nobody to attack.")}
						</p>
					) : (
						<ul className="flex flex-col gap-1 p-1">
							{targets.map((e, i) => (
								<li
									key={keyOf(e)}
									className="flex min-w-0 items-center gap-2 rounded-md border px-2.5 py-1.5 text-xs"
								>
									<span className="min-w-0 flex-1 truncate font-medium">{name(e)}</span>
									<HoldStepButton
										sign={-1}
										label={`${name(e)}: ${t("Less")}`}
										disabled={parts[i] === 0}
										onStep={(d) => change(i, d)}
										className={STEP}
									>
										−
									</HoldStepButton>
									<b className="min-w-6 text-center tabular-nums">{parts[i]}</b>
									<HoldStepButton
										sign={1}
										label={`${name(e)}: ${t("More")}`}
										disabled={sent >= size}
										onStep={(d) => change(i, d)}
										className={STEP}
									>
										+
									</HoldStepButton>
								</li>
							))}
						</ul>
					)}
				</DialogBody>
				<DialogFooter className="items-center">
					<span className="mr-auto text-xs text-muted-foreground">
						{t("Not attacking: {n}", { n: size - sent })}
					</span>
					<Button variant="outline" onClick={close}>
						{t("Cancel")}
					</Button>
					<Button onClick={attack} disabled={sent === 0}>
						{t("Attack##verb")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

const keyOf = (e: Endpoint) => `${e.type}-${"id" in e ? e.id : 0}`;
