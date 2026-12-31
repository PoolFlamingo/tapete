import { useMemo, useState } from "react";
import type { Gives } from "@/bindings/Gives";
import { NumberField } from "@/components/fields";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { ScrollArea } from "@/components/ui/scroll-area";
import { CARD_COUNTERS, KEYWORDS, OTHER_COUNTERS, OTHER_KEYWORDS } from "../colors";
import { COMBAT_MARKS, LANDWALKS, NUMBERED_KEYWORDS, PROTECTIONS } from "../combat-names";
import { counterName } from "../counters";
import { Chip, Chosen } from "./filter-fields";

/** What the cards give the most: first, so that nobody has to look for it. */
const USUAL = new Set([
	"Flying",
	"First strike",
	"Double strike",
	"Deathtouch",
	"Haste",
	"Hexproof",
	"Indestructible",
	"Lifelink",
	"Menace",
	"Trample",
	"Vigilance",
	"Can't be blocked",
]);

/** The most a name can take in the engine (`linked::is_sound`). */
const MAX_NAME = 29;

type What = { group: string; id: string; name: string } & (
	| { trait: string }
	| { counter: string }
	| { flag: "losesAbilities" | "noUntap" }
);

const plain = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

const PT = /^[+-]\d+\/[+-]\d+$/;

/**
 * **What it gives besides power and toughness**: the abilities, marks and named counters, all in
 * one searchable list that opens under what is already chosen. What is not in the list can be
 * written: it goes as an ability or as a counter.
 */
export function AbilityPicker({
	gives,
	open,
	onOpen,
	onTrait,
	onChange,
}: {
	gives: Gives;
	open: boolean;
	onOpen: (open: boolean) => void;
	onTrait: (kind: string, on: boolean) => void;
	onChange: (g: Gives) => void;
}) {
	const { t } = useLang();
	const [text, setText] = useState("");
	const [n, setN] = useState(1);
	const count = Math.max(1, Math.round(n));

	const all = useMemo((): What[] => {
		const trait = (group: string, kind: string, name: string): What => ({
			group,
			id: `t:${kind}`,
			name,
			trait: kind,
		});
		const counters = (list: { kind: string; name: string }[], group: string) =>
			list
				.filter((k) => !PT.test(k.kind))
				.map((k): What => ({ group, id: `c:${k.kind}`, name: t(k.name), counter: k.kind }));
		const keywords = markForTranslation("Abilities");
		const others = markForTranslation("Combat");
		const known = [
			...[...KEYWORDS, ...OTHER_KEYWORDS].map((k) => ({ ...k, group: keywords })),
			...COMBAT_MARKS.map((k) => ({ ...k, group: others })),
		];
		const usual = markForTranslation("The usual ones##abilities");
		return [
			...known.filter((k) => USUAL.has(k.kind)).map((k) => trait(usual, k.kind, t(k.name))),
			...known.filter((k) => !USUAL.has(k.kind)).map((k) => trait(k.group, k.kind, t(k.name))),
			{
				group: others,
				id: "noUntap",
				name: t("Doesn't untap"),
				flag: "noUntap",
			},
			{
				group: others,
				id: "losesAbilities",
				name: t("Loses its abilities"),
				flag: "losesAbilities",
			},
			...NUMBERED_KEYWORDS.map((k) =>
				trait(markForTranslation("With a number"), `${k.kind} ${count}`, t(k.name, { n: count })),
			),
			...PROTECTIONS.map((k) =>
				trait(markForTranslation("Protection"), `Protection from ${k.kind}`, t(k.name)),
			),
			...LANDWALKS.map((k) => trait(markForTranslation("Landwalk"), `${k.kind}walk`, t(k.name))),
			...counters([...CARD_COUNTERS, ...OTHER_COUNTERS], markForTranslation("Counters")),
		];
	}, [count, t]);

	const isOn = (x: What) =>
		"trait" in x
			? gives.traits.includes(x.trait)
			: "counter" in x
				? x.counter in gives.counters
				: gives[x.flag];
	const setCounter = (kind: string, value: number | null) => {
		const { [kind]: _, ...rest } = gives.counters;
		onChange({ ...gives, counters: value === null ? rest : { ...rest, [kind]: value } });
	};
	const toggle = (x: What) => {
		if ("trait" in x) onTrait(x.trait, !isOn(x));
		else if ("counter" in x) setCounter(x.counter, isOn(x) ? null : count);
		else onChange({ ...gives, [x.flag]: !gives[x.flag] });
	};

	const typed = text.trim();
	const wanted = plain(typed);
	// Without searching, the counters that are hardly used do not make the list endless.
	const usual = new Set(CARD_COUNTERS.map((k) => k.kind));
	const shown = all.filter((x) =>
		wanted === ""
			? !("counter" in x) || usual.has(x.counter)
			: plain(x.name).includes(wanted) || plain(x.id.slice(2)).includes(wanted),
	);
	const groups = [...new Set(shown.map((x) => x.group))];
	const canWrite =
		typed !== "" &&
		typed.length <= MAX_NAME &&
		!PT.test(typed) &&
		!all.some((x) => plain(x.name) === wanted);
	const write = (run: () => void) => {
		run();
		setText("");
	};

	return (
		<div className="flex flex-col gap-1.5">
			<div className="flex flex-wrap items-center gap-1">
				{gives.traits.map((k) => (
					<Chosen key={k} onRemove={() => onTrait(k, false)}>
						{counterName(k, t)}
					</Chosen>
				))}
				{gives.noUntap && (
					<Chosen onRemove={() => onChange({ ...gives, noUntap: false })}>
						{t("Doesn't untap")}
					</Chosen>
				)}
				{gives.losesAbilities && (
					<Chosen onRemove={() => onChange({ ...gives, losesAbilities: false })}>
						{t("Loses its abilities")}
					</Chosen>
				)}
				{Object.entries(gives.counters).map(([k, v]) => (
					<Chosen key={k} onRemove={() => setCounter(k, null)}>
						{`${counterName(k, t)} ×${v}`}
					</Chosen>
				))}
				<Button size="xs" variant="outline" aria-expanded={open} onClick={() => onOpen(!open)}>
					<Icon icon={open ? "lucide:chevron-up" : "lucide:plus"} />
					{t("Add an ability or a counter")}
				</Button>
			</div>
			{open && (
				<div className="flex flex-col gap-1.5 rounded-lg border bg-muted/30 p-2">
					<div className="flex items-center gap-1.5">
						<Input
							value={text}
							maxLength={MAX_NAME}
							onChange={(e) => setText(e.target.value)}
							placeholder={t("Search or write one…")}
							className="h-7 min-w-0 flex-1 text-xs"
						/>
						<span className="text-xs text-muted-foreground">N</span>
						<NumberField
							value={n}
							onChange={(v) => setN(v ?? 1)}
							min={1}
							max={99}
							step={1}
							width="w-12"
							ariaLabel={t("Number")}
						/>
					</div>
					<ScrollArea viewportClassName="max-h-44 landscape:[[data-form-factor=phone]_&]:max-h-28">
						<div className="flex flex-col gap-1.5 p-0.5">
							{canWrite && (
								<div className="flex flex-wrap gap-1">
									<Chip on={false} onClick={() => write(() => onTrait(typed, true))}>
										<Icon icon="lucide:plus" />
										{t("Ability «{name}»", { name: typed })}
									</Chip>
									<Chip on={false} onClick={() => write(() => setCounter(typed, count))}>
										<Icon icon="lucide:plus" />
										{t("Counter «{name}»", { name: typed })}
									</Chip>
								</div>
							)}
							{groups.map((g) => (
								<div key={g} className="flex flex-col gap-1">
									<h5 className="text-[10px] font-semibold tracking-wide text-muted-foreground uppercase">
										{t(g)}
									</h5>
									<div className="flex flex-wrap gap-1">
										{shown
											.filter((x) => x.group === g)
											.map((x) => (
												<Chip key={x.id} on={isOn(x)} onClick={() => toggle(x)}>
													<span className="truncate">{x.name}</span>
												</Chip>
											))}
									</div>
								</div>
							))}
						</div>
					</ScrollArea>
				</div>
			)}
		</div>
	);
}
