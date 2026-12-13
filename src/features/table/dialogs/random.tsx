import { useMemo, useState } from "react";
import type { Event } from "@/bindings/Event";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { NumberField, SelectField } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Dialog, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Switch } from "@/components/ui/switch";
import { useTable } from "@/stores/table-store";
import { perform } from "../actions";
import { LiveRoll } from "../dice/live";
import { rollFrom } from "../dice/queue";
import { coinTally, useStyleFor } from "../dice/result";
import { useScreen } from "../screen";

const DICE = [4, 6, 8, 10, 12, 20] as const;
/** The coins flipped at once at most (the engine's cap, `resolve.rs`). */
const MAX_COINS = 50;

/**
 * **Dice and coins** (`capturas/pablo/01.jpg`): coins (until losing, with
 * Krark's thumbs), quick rolls, N X-sided dice, d100 and the planar die. The
 * result is decided by Rust and shows here and in the log.
 */
export function RandomDialog() {
	const { t } = useLang();
	const [n, setN] = useState(2);
	const [faces, setFaces] = useState<number>(6);
	const [thumbs, setThumbs] = useState(0);
	// Several coins at once (Yusri, Fortune's Flame: "flip that many coins").
	const [coins, setCoins] = useState(1);
	const [untilLoss, setUntilLoss] = useState(false);
	// The last random event (with who rolled, to paint their dice).
	const last = useTable((s) => {
		for (let i = s.log.length - 1; i >= 0; i--) {
			const ev = s.log[i];
			const c = ev?.change;
			if (c && (c.type === "dice" || c.type === "coins" || c.type === "planarDie")) return ev;
		}
		return null;
	});
	// Rolling closes it: the roll and its result show over the table (`dice/layer.tsx`).
	const launch = (a: Parameters<typeof perform>[0]) =>
		void perform(a).then((ok) => ok && useScreen.getState().open(null));
	const rollDice = (dice: [number, number][]) => launch({ type: "rollDice", dice: dice });
	return (
		<Dialog open onOpenChange={(o) => !o && useScreen.getState().open(null)}>
			<AdaptiveDialog className="sm:max-w-md" unsavedChanges={false}>
				<DialogHeader>
					<DialogTitle>{t("Dice and coins")}</DialogTitle>
					<DialogDescription>{t("The result also appears in the game log.")}</DialogDescription>
				</DialogHeader>
				<LastRoll last={last} />
				<section className="flex flex-col gap-1.5">
					<h4 className="text-xs font-semibold">{t("Coin")}</h4>
					<div className="flex flex-wrap items-center gap-2.5 text-xs">
						{!untilLoss && (
							<NumberField
								value={coins}
								onChange={(v) => setCoins(v ?? 1)}
								min={1}
								max={MAX_COINS}
								step={1}
								width="w-14"
								ariaLabel={t("How many coins")}
							/>
						)}
						<Button
							size="sm"
							onClick={() =>
								launch({
									type: "coin",
									count: untilLoss ? 1 : Math.max(1, Math.min(MAX_COINS, coins)),
									untilLost: untilLoss,
									thumbs: thumbs,
								})
							}
						>
							<Icon icon="game-icons:two-coins" className="size-3.5" />
							{coins > 1 && !untilLoss ? t("Flip the coins") : t("Flip the coin")}
						</Button>
						<label className="flex items-center gap-1.5">
							<Switch checked={untilLoss} onCheckedChange={setUntilLoss} />
							{t("Until you lose")}
						</label>
						<label className="flex items-center gap-1.5">
							{t("Krark's Thumbs")}
							<NumberField
								value={thumbs}
								onChange={(v) => setThumbs(v ?? 0)}
								min={0}
								max={4}
								step={1}
								width="w-14"
							/>
						</label>
					</div>
				</section>
				<section className="flex flex-col gap-1.5">
					<h4 className="text-xs font-semibold">{t("Quick rolls")}</h4>
					<div className="flex flex-wrap gap-1.5">
						{DICE.map((d) => (
							<Button key={d} size="sm" variant="outline" onClick={() => rollDice([[d, 1]])}>
								d{d}
							</Button>
						))}
						<Button size="sm" variant="outline" onClick={() => rollDice([[100, 1]])}>
							d100
						</Button>
						<Button size="sm" variant="outline" onClick={() => launch({ type: "planarDie" })}>
							{t("Planar die")}
						</Button>
					</div>
				</section>
				<section className="flex items-center gap-2.5 text-xs">
					<NumberField
						value={n}
						onChange={(v) => setN(v ?? 1)}
						min={1}
						max={100}
						step={1}
						width="w-16"
						ariaLabel={t("How many dice")}
					/>
					<span>{t("dice of")}</span>
					<SelectField<string>
						value={String(faces)}
						onChange={(v) => setFaces(Number(v))}
						options={[...DICE, 100].map((d) => ({ value: String(d), label: `d${d}` }))}
						width="w-20"
					/>
					<Button size="sm" onClick={() => rollDice([[faces, n]])}>
						<Icon icon="game-icons:rolling-dices" className="size-3.5" />
						{t("Roll")}
					</Button>
				</section>
			</AdaptiveDialog>
		</Dialog>
	);
}

/**
 * The last roll, as it falls on the table (`LiveRoll`: 3D with physics and
 * shadows, the same fall as in the game because the physics goes by the seed)
 * and, underneath, what is not visible on the pieces: the sum or the face of the
 * planar die.
 */
function LastRoll({ last }: { last: Event | null }) {
	const { t } = useLang();
	const roll = useMemo(() => (last ? rollFrom(last) : null), [last]);
	const { style } = useStyleFor(roll?.actor ?? null);
	if (!roll) return null;
	const c = roll.change;
	const sum = c.type === "dice" ? c.rolls.reduce((a, x) => a + x.value, 0) : 0;
	const tally = c.type === "coins" ? coinTally(c.coinFlips) : null;
	return (
		<div className="flex flex-col items-center gap-1 rounded-lg bg-muted/50">
			<LiveRoll roll={roll} style={style} sound={false} className="h-40 w-full" />
			{c.type === "dice" && (
				<span className="pb-2 text-xs text-muted-foreground">
					{c.rolls.length > 1 || c.rolls.some((x) => x.faces === 100)
						? `${c.rolls.map((x) => x.value).join(" · ")} — ${t("Sum: {n}", { n: sum })}`
						: c.rolls.map((x) => x.value).join(" · ")}
				</span>
			)}
			{tally && c.type === "coins" && c.coinFlips.length > 1 && (
				<span className="pb-2 text-xs text-muted-foreground">
					{t("Won: {won} · Lost: {lost}", tally)}
				</span>
			)}
			{c.type === "planarDie" && (
				<span className="pb-2 text-xs">
					<span className="font-semibold">
						{c.face === "planeswalk"
							? t("Planeswalk")
							: c.face === "chaos"
								? t("Chaos")
								: t("Blank")}
					</span>
					<span className="ml-2 text-muted-foreground">
						{t("This roll cost {n}", { n: c.cost })}
					</span>
				</span>
			)}
		</div>
	);
}
