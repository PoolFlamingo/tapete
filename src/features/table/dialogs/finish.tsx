import { useState } from "react";
import type { PlayerId } from "@/bindings/PlayerId";
import type { WinMethod } from "@/bindings/WinMethod";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { SelectField } from "@/components/fields";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { useFormFactor } from "@/lib/form-factor";
import { cn } from "@/lib/utils";
import { useTable } from "@/stores/table-store";
import { perform } from "../actions";
import { standingWinners } from "../game-end-logic";
import { useScreen } from "../screen";

export const WIN_METHODS: { value: WinMethod; name: string }[] = [
	{ value: "combat", name: markForTranslation("Combat") },
	{ value: "combo", name: markForTranslation("Combo") },
	{ value: "commander", name: markForTranslation("Commander damage") },
	{ value: "poison", name: markForTranslation("Poison") },
	{ value: "mill", name: markForTranslation("Mill") },
	{ value: "alternate", name: markForTranslation("Alternate win") },
	{ value: "nonCombat", name: markForTranslation("Noncombat damage") },
	{ value: "concession", name: markForTranslation("Concession") },
	{ value: "draw", name: markForTranslation("Draw##tie") },
];

/**
 * **Ending the game** (`capturas/pablo/21.jpg`, without ratings): who is still
 * standing and who is out, who won (or several: a draw or a team) and how.
 * Ending is final; afterwards, "Another game" or leaving.
 */
export function FinishDialog() {
	const { t } = useLang();
	const seats = useTable((s) => s.seats);
	const players = useTable((s) => s.players);
	const isSolo = seats.length === 1;
	// If only one remains standing (or one team), it is proposed as the winner.
	const [winners, setWinners] = useState<PlayerId[]>(() =>
		isSolo
			? [seats[0] ?? 0]
			: standingWinners(seats, (id) => {
					const j = useTable.getState().players[id];
					return j ? { eliminated: j.eliminated != null, team: j.team } : undefined;
				}),
	);
	const [how, setHow] = useState<WinMethod>("combat");
	const [note, setNote] = useState("");
	// A phone held sideways (~390 dp high): "how" and the note in one row and the
	// buttons too, so that "End" is visible without scrolling.
	const { size: sizePercent, horizontal } = useFormFactor();
	const sideways = sizePercent === "movil" && horizontal;
	const close = () => useScreen.getState().open(null);
	const toggle = (j: PlayerId) =>
		setWinners((g) => (g.includes(j) ? g.filter((x) => x !== j) : [...g, j]));
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-md" unsavedChanges={false}>
				<DialogHeader>
					<DialogTitle>{t("Who won?")}</DialogTitle>
					<DialogDescription>
						{t("Ending is final: the game can't be continued.")}
					</DialogDescription>
				</DialogHeader>
				<div className="flex flex-col gap-1.5">
					{seats.map((id) => {
						const j = players[id];
						if (!j) return null;
						return (
							<button
								key={id}
								type="button"
								onClick={() => toggle(id)}
								className={cn(
									"flex items-center justify-between rounded-lg border px-2.5 py-1.5 text-xs",
									winners.includes(id) && "border-primary bg-primary/10",
								)}
							>
								<span className="flex items-center gap-1.5">
									<span className="size-2.5 rounded-full" style={{ background: j.color }} />
									{j.name}
								</span>
								<span className="text-muted-foreground">
									{!j.eliminated
										? t("Still standing")
										: j.eliminated.by === null || players[j.eliminated.by] === undefined
											? t("Out in round {r}", { r: j.eliminated.round })
											: t("Out in round {r}, by {quien}", {
													r: j.eliminated.round,
													quien: players[j.eliminated.by]?.name ?? "?",
												})}
								</span>
							</button>
						);
					})}
					{isSolo && (
						<button
							type="button"
							onClick={() => setWinners([])}
							className={cn(
								"rounded-lg border px-2.5 py-1.5 text-left text-xs",
								winners.length === 0 && "border-primary bg-primary/10",
							)}
						>
							{t("The opponent (I lost)")}
						</button>
					)}
				</div>
				<div className={cn("flex gap-2.5", sideways ? "flex-row" : "flex-col")}>
					<SelectField<WinMethod>
						value={how}
						onChange={setHow}
						options={WIN_METHODS.map((c) => ({ value: c.value, label: t(c.name) }))}
						width={sideways ? "w-1/2" : "w-full"}
					/>
					<Input
						value={note}
						onChange={(e) => setNote(e.target.value)}
						maxLength={200}
						placeholder={t("A note (optional)")}
						className={cn("h-8 text-xs", sideways && "w-1/2")}
					/>
				</div>
				{/* With `!`: `AdaptiveDialog` stacks the footer on mobile with a heavier rule. */}
				<DialogFooter className={cn(sideways && "!flex-row [&>*]:flex-1")}>
					<Button variant="outline" onClick={close}>
						{t("Cancel")}
					</Button>
					<Button
						onClick={() => {
							close();
							void perform({
								type: "finish",
								outcome: { winners: winners, how: how, note: note },
							});
						}}
					>
						<Icon icon="game-icons:checkered-flag" className="size-4" />
						{t("Finish##end")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}
