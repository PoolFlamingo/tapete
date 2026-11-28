import { useMemo, useState } from "react";
import type { CardId } from "@/bindings/CardId";
import type { Destination } from "@/bindings/Destination";
import type { DigMode } from "@/bindings/DigMode";
import type { DigRest } from "@/bindings/DigRest";
import type { Filter } from "@/bindings/Filter";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { NumberField, Row, SelectField } from "@/components/fields";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Switch } from "@/components/ui/switch";
import { useTable } from "@/stores/table-store";
import { destination, perform, sharedDestination } from "../actions";
import { CardImage, visibleFace } from "../card-image";
import { enlargeHandlers } from "../enlarge";
import { useScreen } from "../screen";

type Preset = "descubrir" | "cascada" | "hasta" | "revelarN" | "jodah" | "sunbird" | "medida";

const EMPTY_FILTER: Filter = {
	nonLand: false,
	supertype: null,
	kind: null,
	cmc: null,
	colors: [],
	name: null,
};

/**
 * What each "Reveal and cast" preset sends (`capturas/playgroup/64–69`): the
 * shape, the filter, how many hits to stop at and where the rest goes.
 */
export function digPlan(
	preset: Preset,
	n: number,
	kind: string,
	stopAfter: number,
	rest: DigRest,
	custom: { nonLand: boolean; legendary: boolean },
): { mode: DigMode; filter: Filter; stopAfter: number; rest: DigRest } {
	switch (preset) {
		case "descubrir":
			return {
				mode: { type: "untilMatch" },
				filter: { ...EMPTY_FILTER, nonLand: true, cmc: ["lessOrEqual", n] },
				stopAfter: 1,
				rest: "bottomRandom",
			};
		case "cascada":
			return {
				mode: { type: "untilMatch" },
				filter: { ...EMPTY_FILTER, nonLand: true, cmc: ["less", n] },
				stopAfter: 1,
				rest: "bottomRandom",
			};
		case "hasta":
			return {
				mode: { type: "untilMatch" },
				filter: { ...EMPTY_FILTER, kind: kind.trim() || null },
				stopAfter: stopAfter,
				rest: rest,
			};
		case "revelarN":
			return { mode: { type: "revealN", n }, filter: EMPTY_FILTER, stopAfter: 1, rest: rest };
		case "jodah":
			return {
				mode: { type: "untilMatch" },
				filter: { ...EMPTY_FILTER, nonLand: true, supertype: "Legendary", cmc: ["less", n] },
				stopAfter: 1,
				rest: "bottomRandom",
			};
		case "sunbird":
			return {
				mode: { type: "revealN", n },
				filter: EMPTY_FILTER,
				stopAfter: 1,
				rest: "bottomRandom",
			};
		case "medida":
			return {
				mode: { type: "untilMatch" },
				filter: {
					...EMPTY_FILTER,
					nonLand: custom.nonLand,
					supertype: custom.legendary ? "Legendary" : null,
					kind: kind.trim() || null,
					cmc: n > 0 ? ["lessOrEqual", n] : null,
				},
				stopAfter: stopAfter,
				rest: rest,
			};
	}
}

type RevealDestination = "resto" | "lanzar" | "mano" | "campo";

/**
 * **Reveal and cast**: a single dialog with the presets (discover, cascade,
 * reveal until, reveal N, Jodah, Sunbird's) and the custom dig. First it is
 * revealed (everyone sees it); then you choose what each card does and where the
 * rest goes.
 */
export function RevealDialog({ initialPreset }: { initialPreset?: Preset }) {
	const { t } = useLang();
	const me = useTable((s) => s.me ?? 0);
	const library = useTable((s) => s.zones[`${me}:library`]);
	const cards = useTable((s) => s.cards);
	const [preset, setPreset] = useState<Preset>(initialPreset ?? "descubrir");
	const [n, setN] = useState(3);
	const [kind, setKind] = useState("Creature");
	const [stopAfter, setStopAfter] = useState(1);
	const [rest, setRest] = useState<DigRest>("bottomRandom");
	const [custom, setCustom] = useState({ nonLand: true, legendary: false });
	// The number of repetitions (Apex Devastator: cascade four times) and which one it is on.
	const [times, setTimes] = useState(1);
	const [iteration, setIteration] = useState(1);
	const [revealedCards, setRevealedCards] = useState<CardId[] | null>(null);
	const [destinations, setDestinations] = useState<Record<CardId, RevealDestination>>({});
	const plan = digPlan(preset, n, kind, stopAfter, rest, custom);
	const repeatable = preset === "descubrir" || preset === "cascada" || preset === "jodah";
	const total = repeatable ? times : 1;

	// What was revealed: the top of the library that everyone sees.
	const now = useMemo(
		() =>
			(library?.visible ?? [])
				.filter(([, id]) => cards[id]?.revealed)
				.sort(([a], [b]) => a - b)
				.map(([, id]) => id),
		[library, cards],
	);
	const close = () => useScreen.getState().open(null);

	const dig = () =>
		perform({
			type: "dig",
			mode: plan.mode,
			filter: plan.filter,
			stopAfter: plan.stopAfter,
		});
	const reveal = async () => {
		setIteration(1);
		if (await dig()) setRevealedCards([]);
	};
	const list = revealedCards !== null ? now : [];
	// The matching one (the last revealed in "until"), chosen to cast.
	const defaultChosen = plan.mode.type === "untilMatch" ? list[list.length - 1] : undefined;
	const destinationOf = (id: CardId): RevealDestination =>
		destinations[id] ?? (id === defaultChosen ? "lanzar" : "resto");
	const finish = async () => {
		const picked: [CardId, Destination][] = [];
		const remaining: CardId[] = [];
		for (const id of list) {
			const d = destinationOf(id);
			if (d === "resto") remaining.push(id);
			else
				picked.push([
					id,
					d === "lanzar"
						? sharedDestination("stack")
						: d === "mano"
							? destination("hand")
							: destination("battlefield", { type: "top" }, me),
				]);
		}
		const ok = await perform({
			type: "resolveDig",
			chosen: picked,
			rest: remaining,
			to: plan.rest,
		});
		if (!ok) return;
		// Again, with the same value: the previous ones are already at the bottom or on the stack.
		if (iteration < total) {
			setIteration(iteration + 1);
			setDestinations({});
			if (!(await dig())) close();
			return;
		}
		close();
	};

	const PRESETS: { value: Preset; label: string }[] = [
		{ value: "descubrir", label: t("Discover N") },
		{ value: "cascada", label: t("Cascade (cost less than N)") },
		{ value: "hasta", label: t("Reveal until a type") },
		{ value: "revelarN", label: t("Reveal N") },
		{ value: "jodah", label: t("Jodah (legendary, cost less than N)") },
		{ value: "sunbird", label: t("Sunbird's Invocation (reveal N)") },
		{ value: "medida", label: t("Custom##size") },
	];

	return (
		<Dialog open onOpenChange={(o) => !o && revealedCards === null && close()}>
			<AdaptiveDialog className="sm:max-w-3xl" unsavedChanges={false}>
				<DialogHeader>
					<DialogTitle>{t("Reveal and cast")}</DialogTitle>
					<DialogDescription>
						{revealedCards === null
							? t("Choose how to reveal. Everyone will see what's revealed.")
							: total > 1
								? t(
										"Reveal {time} of {times}. Choose what to do with each card; the rest goes to the bottom.",
										{
											time: iteration,
											times: total,
										},
									)
								: t("Choose what to do with each revealed card; the rest goes where it belongs.")}
					</DialogDescription>
				</DialogHeader>
				{revealedCards === null ? (
					<div className="flex flex-col gap-2.5">
						<Row label={t("Effect")}>
							<SelectField<Preset>
								value={preset}
								onChange={setPreset}
								options={PRESETS}
								width="w-72"
							/>
						</Row>
						{preset !== "hasta" && (
							<Row
								label={
									preset === "cascada" || preset === "jodah" ? t("Mana value of the card (N)") : "N"
								}
							>
								<NumberField value={n} onChange={(v) => setN(v ?? 1)} min={0} max={30} step={1} />
							</Row>
						)}
						{repeatable && (
							<Row label={t("Times")}>
								<NumberField
									value={times}
									onChange={(v) => setTimes(v ?? 1)}
									min={1}
									max={20}
									step={1}
								/>
							</Row>
						)}
						{(preset === "hasta" || preset === "medida") && (
							<>
								<Row label={t("Type or subtype (in English)")}>
									<Input
										value={kind}
										onChange={(e) => setKind(e.target.value)}
										className="h-7 w-48 text-xs"
									/>
								</Row>
								<Row label={t("Stop after how many")}>
									<NumberField
										value={stopAfter}
										onChange={(v) => setStopAfter(v ?? 1)}
										min={1}
										max={10}
										step={1}
									/>
								</Row>
							</>
						)}
						{preset === "medida" && (
							<>
								<Row label={t("Nonland")}>
									<Switch
										checked={custom.nonLand}
										onCheckedChange={(v) => setCustom({ ...custom, nonLand: v })}
									/>
								</Row>
								<Row label={t("Legendary")}>
									<Switch
										checked={custom.legendary}
										onCheckedChange={(v) => setCustom({ ...custom, legendary: v })}
									/>
								</Row>
							</>
						)}
						{(preset === "hasta" || preset === "revelarN" || preset === "medida") && (
							<Row label={t("The rest goes")}>
								<SelectField<DigRest>
									value={rest}
									onChange={setRest}
									options={[
										{ value: "bottomRandom", label: t("Bottom, in random order") },
										{ value: "bottom", label: t("Bottom, in this order") },
										{ value: "graveyard", label: t("To graveyard") },
										{ value: "exile", label: t("To exile") },
										{ value: "top", label: t("Stays on top") },
									]}
								/>
							</Row>
						)}
					</div>
				) : (
					<ScrollArea viewportClassName="max-h-[55vh]">
						<div className="flex flex-wrap gap-2.5 p-1">
							{list.map((id) => {
								const c = cards[id];
								if (!c) return null;
								return (
									<div key={id} className="flex w-32 flex-col gap-1">
										<div
											className="h-[178px] overflow-hidden rounded-carta"
											{...enlargeHandlers(id)}
										>
											<CardImage image={visibleFace(c)} width={244} name={c.origin?.name} />
										</div>
										<div className="grid grid-cols-2 gap-0.5">
											{(
												[
													["lanzar", t("Flip")],
													["mano", t("Hand")],
													["campo", t("Battlefield")],
													["resto", t("Decline")],
												] as [RevealDestination, string][]
											).map(([d, name]) => (
												<Button
													key={d}
													size="sm"
													variant={destinationOf(id) === d ? "default" : "outline"}
													className="h-6 px-1 text-[10px]"
													onClick={() => setDestinations({ ...destinations, [id]: d })}
												>
													{name}
												</Button>
											))}
										</div>
									</div>
								);
							})}
							{list.length === 0 && (
								<p className="p-4 text-xs text-muted-foreground">
									{t("Nothing has been revealed.")}
								</p>
							)}
						</div>
					</ScrollArea>
				)}
				<DialogFooter>
					{revealedCards === null ? (
						<>
							<Button variant="outline" onClick={close}>
								{t("Cancel")}
							</Button>
							<Button onClick={() => void reveal()}>{t("Reveal")}</Button>
						</>
					) : (
						<Button onClick={() => void finish()}>
							{iteration < total ? t("Next reveal") : t("Done")}
						</Button>
					)}
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}
