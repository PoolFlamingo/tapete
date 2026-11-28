import type { FineTuning } from "@/bindings/FineTuning";
import { Row, SelectField, SliderRow, SwitchRow } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";

/** Sin ajustes: todo como viene en el marco. */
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

/** ¿Hay algo tocado? */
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

/** El tamaño de cada texto (en proporción al del marco; sin él, el del marco). */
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

/** La altura de la caja de reglas: la del marco, dinámica o fija. */
type BoxHeight = "marco" | "dinamica" | "fija";

const heightModeOf = (f: FineTuning): BoxHeight =>
	f.rulesBoxDynamic === undefined ? "marco" : f.rulesBoxDynamic ? "dinamica" : "fija";

type OffsetField = "title" | "cost" | "typeLine" | "emblem" | "rules" | "pt" | "footer";

/**
 * Los ajustes finos de una carta o de una colección: el tamaño y la altura
 * de cada texto, lo opaco del fondo de la caja de reglas y el radio de las
 * esquinas de la ilustración y de la carta y el difuminado de abajo de la
 * ilustración.
 */
export function FineTuningFields({
	valor: value,
	onChange,
}: {
	valor: FineTuning;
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
				etiqueta={t("Rules: automatic size")}
				ayuda={t(
					"The text shrinks just enough to fit and, in frames whose box grows, a little before it eats the art. Off, rules text uses the size you choose and the box grows as needed.",
				)}
				valor={value.rulesSize === undefined}
				onChange={(v) => put({ rulesSize: v ? undefined : 1 })}
			/>
			{sizes
				.filter(([k]) => k !== "rulesSize" || value.rulesSize !== undefined)
				.map(([k, label]) => (
					<SliderRow
						key={k}
						etiqueta={label}
						valor={Math.round((value[k] ?? 1) * 100)}
						min={50}
						max={160}
						paso={5}
						sufijo="%"
						// 100 % es el del marco: no se guarda (salvo en las reglas,
						// donde sin valor es «automático»).
						onChange={(v) => put({ [k]: v === 100 && k !== "rulesSize" ? undefined : v / 100 })}
					/>
				))}
			<SliderRow
				etiqueta={t("Rules line spacing")}
				valor={Math.round((value.rulesLineSpacing ?? 1) * 100)}
				min={70}
				max={160}
				paso={5}
				sufijo="%"
				onChange={(v) => put({ rulesLineSpacing: v === 100 ? undefined : v / 100 })}
			/>
			<SliderRow
				etiqueta={t("Footer line spacing")}
				valor={Math.round((value.footerLineSpacing ?? 1) * 100)}
				min={70}
				max={160}
				paso={5}
				sufijo="%"
				onChange={(v) => put({ footerLineSpacing: v === 100 ? undefined : v / 100 })}
			/>
			<p className="pt-1 text-xs font-semibold">{t("Position")}</p>
			<p className="text-[11px] text-muted-foreground">
				{t("Height of each element, in millimetres: positive moves it down, negative moves it up.")}
			</p>
			{positions.map(([k, label]) => (
				<SliderRow
					key={k}
					etiqueta={label}
					valor={value[k]}
					min={-3}
					max={3}
					paso={0.05}
					sufijo=" mm"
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
				apilarEnMovil
				etiqueta={t("Height follows the text")}
				ayuda={t(
					"Dynamic: the box grows or shrinks with the text, so cards with little text stay uncluttered. Fixed: always the frame's maximum height. By frame: whatever each frame decides (built-in Classic and Extended are fixed).",
				)}
			>
				<SelectField
					valor={heightModeOf(value)}
					opciones={[
						{ valor: "marco", etiqueta: t("By frame") },
						{ valor: "dinamica", etiqueta: t("Dynamic") },
						{ valor: "fija", etiqueta: t("Fixed") },
					]}
					onChange={(v) => put({ rulesBoxDynamic: v === "marco" ? undefined : v === "dinamica" })}
					ancho="w-36"
				/>
			</Row>
			<SliderRow
				etiqueta={t("Rules box height")}
				valor={value.rulesBoxHeight ?? 0}
				min={-10}
				max={10}
				paso={0.5}
				sufijo=" mm"
				onChange={(v) => put({ rulesBoxHeight: v === 0 ? undefined : v })}
			/>
			<SwitchRow
				etiqueta={t("Custom art corner radius")}
				ayuda={t(
					"The bottom corners of the art window, in the borderless style (Original frames included). At 0 mm, square.",
				)}
				valor={value.artRadius !== undefined}
				onChange={(v) => put({ artRadius: v ? 6 : undefined })}
			/>
			{value.artRadius !== undefined && (
				<SliderRow
					etiqueta={t("Art corner radius")}
					valor={value.artRadius}
					min={0}
					max={20}
					paso={0.5}
					sufijo=" mm"
					onChange={(artRadius) => put({ artRadius })}
				/>
			)}
			<SwitchRow
				etiqueta={t("Custom art fade")}
				ayuda={t(
					"Fades the bottom edge of the art into black. Untouched, the frame's (12 mm with a 7 mm extension on extended). At 0 mm, no fade. The extension lets the art continue below its window as it fades out: it shows wherever the frame doesn't cover it (on extended, beside and below the box).",
				)}
				valor={value.artFade !== undefined}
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
						etiqueta={t("Art fade")}
						valor={value.artFade}
						min={0}
						max={25}
						paso={0.5}
						sufijo=" mm"
						onChange={(artFade) => put({ artFade })}
					/>
					<SliderRow
						etiqueta={t("Fade extension")}
						valor={value.artFadeExtension ?? 0}
						min={0}
						max={35}
						paso={0.5}
						sufijo=" mm"
						onChange={(v) => put({ artFadeExtension: v === 0 ? undefined : v })}
					/>
				</>
			)}
			<SwitchRow
				etiqueta={t("Custom card corners")}
				ayuda={t(
					"Left alone, the card shows rounded and prints with square corners. Custom, it shows and prints the same: at 0 mm, square corners (for sleeves).",
				)}
				valor={value.cardRadius !== undefined}
				onChange={(v) => put({ cardRadius: v ? 0 : undefined })}
			/>
			{value.cardRadius !== undefined && (
				<SliderRow
					etiqueta={t("Card corner radius")}
					valor={value.cardRadius}
					min={0}
					max={6}
					paso={0.25}
					sufijo=" mm"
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
