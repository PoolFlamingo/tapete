import type { FineTuning } from "@/bindings/FineTuning";
import { Row, SelectField, SliderRow, SwitchRow } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";

/** No tweaks: everything as it comes in the frame. */
export const NO_FINE_TUNING: FineTuning = {
	title: 0,
	cost: 0,
	typeLine: 0,
	emblem: 0,
	rules: 0,
	pt: 0,
	footer: 0,
	rulesBoxOpacity: 0,
};

/** Has anything been touched? */
export function hasFineTuning(f: FineTuning | undefined): boolean {
	if (!f) return false;
	return (
		Object.entries(NO_FINE_TUNING).some(([k, v]) => f[k as keyof FineTuning] !== v) ||
		f.artRadius !== undefined ||
		f.artFade !== undefined ||
		f.artFadeExtension !== undefined ||
		f.rulesBoxHeight !== undefined ||
		f.rulesBoxDynamic !== undefined ||
		f.cardRadius !== undefined ||
		SIZES.some((k) => f[k] !== undefined)
	);
}

/** The size of each text (as a proportion of the frame's; without it, the frame's). */
const SIZES = [
	"titleSize",
	"costSize",
	"typeSize",
	"rulesSize",
	"ptSize",
	"footerSize",
	"rulesLineSpacing",
	"footerLineSpacing",
] as const;
type TextSizeKey = (typeof SIZES)[number];

/** The height of the rules box: the frame's, dynamic or fixed. */
type BoxHeight = "marco" | "dinamica" | "fija";

const heightModeOf = (f: FineTuning): BoxHeight =>
	f.rulesBoxDynamic === undefined ? "marco" : f.rulesBoxDynamic ? "dinamica" : "fija";

type OffsetField = "title" | "cost" | "typeLine" | "emblem" | "rules" | "pt" | "footer";

/**
 * The fine tuning of a card or a collection: the size and height of each text, the opacity of the
 * rules box background, the radius of the corners of the art and of the card, and the fade at the
 * bottom of the art.
 */
export function FineTuningFields({
	value,
	onChange,
}: {
	value: FineTuning;
	onChange: (f: FineTuning) => void;
}) {
	const { t } = useLang();
	const put = (c: Partial<FineTuning>) => onChange({ ...value, ...c });
	const positions: [OffsetField, string][] = [
		["title", t("Title")],
		["cost", t("Mana cost")],
		["typeLine", t("Type line")],
		["emblem", t("Emblem")],
		["rules", t("Rules text")],
		["pt", t("Power/toughness")],
		["footer", t("Footer")],
	];
	const sizes: [Exclude<TextSizeKey, "rulesLineSpacing" | "footerLineSpacing">, string][] = [
		["titleSize", t("Title")],
		["costSize", t("Mana symbols")],
		["typeSize", t("Type line")],
		["rulesSize", t("Rules text")],
		["ptSize", t("Power/toughness")],
		["footerSize", t("Footer")],
	];
	return (
		<div className="flex flex-col gap-2.5">
			<p className="text-xs font-semibold">{t("Text size and line spacing")}</p>
			<p className="text-[11px] text-muted-foreground">
				{t(
					"Each text relative to the frame's (100 % = as it comes). Smaller rules text leaves more room for the art in frames whose box grows.",
				)}
			</p>
			<SwitchRow
				label={t("Rules: automatic size")}
				help={t(
					"The text shrinks just enough to fit and, in frames whose box grows, a little before it eats the art. Off, rules text uses the size you choose and the box grows as needed.",
				)}
				value={value.rulesSize === undefined}
				onChange={(v) => put({ rulesSize: v ? undefined : 1 })}
			/>
			{sizes
				.filter(([k]) => k !== "rulesSize" || value.rulesSize !== undefined)
				.map(([k, label]) => (
					<SliderRow
						key={k}
						label={label}
						value={Math.round((value[k] ?? 1) * 100)}
						min={50}
						max={160}
						step={5}
						suffix="%"
						// 100 % is the frame's: it is not stored (except for the rules, where no value means
						// “automatic”).
						onChange={(v) => put({ [k]: v === 100 && k !== "rulesSize" ? undefined : v / 100 })}
					/>
				))}
			<SliderRow
				label={t("Rules line spacing")}
				value={Math.round((value.rulesLineSpacing ?? 1) * 100)}
				min={70}
				max={160}
				step={5}
				suffix="%"
				onChange={(v) => put({ rulesLineSpacing: v === 100 ? undefined : v / 100 })}
			/>
			<SliderRow
				label={t("Footer line spacing")}
				value={Math.round((value.footerLineSpacing ?? 1) * 100)}
				min={70}
				max={160}
				step={5}
				suffix="%"
				onChange={(v) => put({ footerLineSpacing: v === 100 ? undefined : v / 100 })}
			/>
			<p className="pt-1 text-xs font-semibold">{t("Position")}</p>
			<p className="text-[11px] text-muted-foreground">
				{t("Height of each element, in millimetres: positive moves it down, negative moves it up.")}
			</p>
			{positions.map(([k, label]) => (
				<SliderRow
					key={k}
					label={label}
					value={value[k]}
					min={-3}
					max={3}
					step={0.05}
					suffix=" mm"
					onChange={(v) => put({ [k]: v })}
				/>
			))}
			<p className="pt-1 text-xs font-semibold">{t("Rules box")}</p>
			<p className="text-[11px] text-muted-foreground">
				{t(
					"How much taller (positive: it grows upwards and the art gets shorter) or shorter (negative: the text shrinks if needed). At 0, as the frame comes. The Balatro frame doesn't change.",
				)}
			</p>
			<Row
				stackOnMobile
				label={t("Height follows the text")}
				help={t(
					"Dynamic: the box grows or shrinks with the text, so cards with little text stay uncluttered. Fixed: always the frame's maximum height. By frame: whatever each frame decides (built-in Classic and Extended are fixed).",
				)}
			>
				<SelectField
					value={heightModeOf(value)}
					options={[
						{ value: "marco", label: t("By frame") },
						{ value: "dinamica", label: t("Dynamic") },
						{ value: "fija", label: t("Fixed") },
					]}
					onChange={(v) => put({ rulesBoxDynamic: v === "marco" ? undefined : v === "dinamica" })}
					width="w-36"
				/>
			</Row>
			<SliderRow
				label={t("Rules box height")}
				value={value.rulesBoxHeight ?? 0}
				min={-10}
				max={10}
				step={0.5}
				suffix=" mm"
				onChange={(v) => put({ rulesBoxHeight: v === 0 ? undefined : v })}
			/>
			<SwitchRow
				label={t("Custom art corner radius")}
				help={t(
					"The bottom corners of the art window, in the borderless style (Original frames included). At 0 mm, square.",
				)}
				value={value.artRadius !== undefined}
				onChange={(v) => put({ artRadius: v ? 6 : undefined })}
			/>
			{value.artRadius !== undefined && (
				<SliderRow
					label={t("Art corner radius")}
					value={value.artRadius}
					min={0}
					max={20}
					step={0.5}
					suffix=" mm"
					onChange={(artRadius) => put({ artRadius })}
				/>
			)}
			<SwitchRow
				label={t("Custom art fade")}
				help={t(
					"Fades the bottom edge of the art into black. Untouched, the frame's (12 mm with a 7 mm extension on extended). At 0 mm, no fade. The extension lets the art continue below its window as it fades out: it shows wherever the frame doesn't cover it (on extended, beside and below the box).",
				)}
				value={value.artFade !== undefined}
				onChange={(v) =>
					put(
						v
							? { artFade: 12, artFadeExtension: 7 }
							: { artFade: undefined, artFadeExtension: undefined },
					)
				}
			/>
			{value.artFade !== undefined && (
				<>
					<SliderRow
						label={t("Art fade")}
						value={value.artFade}
						min={0}
						max={25}
						step={0.5}
						suffix=" mm"
						onChange={(artFade) => put({ artFade })}
					/>
					<SliderRow
						label={t("Fade extension")}
						value={value.artFadeExtension ?? 0}
						min={0}
						max={35}
						step={0.5}
						suffix=" mm"
						onChange={(v) => put({ artFadeExtension: v === 0 ? undefined : v })}
					/>
				</>
			)}
			<SwitchRow
				label={t("Custom card corners")}
				help={t(
					"Left alone, the card shows rounded and prints with square corners. Custom, it shows and prints the same: at 0 mm, square corners (for sleeves).",
				)}
				value={value.cardRadius !== undefined}
				onChange={(v) => put({ cardRadius: v ? 0 : undefined })}
			/>
			{value.cardRadius !== undefined && (
				<SliderRow
					label={t("Card corner radius")}
					value={value.cardRadius}
					min={0}
					max={6}
					step={0.25}
					suffix=" mm"
					onChange={(cardRadius) => put({ cardRadius })}
				/>
			)}
			<Button
				size="sm"
				variant="ghost"
				className="self-start"
				disabled={!hasFineTuning(value)}
				onClick={() => onChange(NO_FINE_TUNING)}
			>
				<Icon icon="lucide:rotate-ccw" />
				{t("Reset to the frame's defaults")}
			</Button>
		</div>
	);
}
