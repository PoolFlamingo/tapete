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
		["title", t("Título")],
		["cost", t("Coste de maná")],
		["typeLine", t("Línea de tipo")],
		["emblem", t("Emblema")],
		["rules", t("Texto de reglas")],
		["pt", t("Fuerza/resistencia")],
		["footer", t("Pie")],
	];
	const sizes: [Exclude<TextSizeKey, "rulesLineSpacing" | "footerLineSpacing">, string][] = [
		["titleSize", t("Título")],
		["costSize", t("Símbolos de maná")],
		["typeSize", t("Línea de tipo")],
		["rulesSize", t("Texto de reglas")],
		["ptSize", t("Fuerza/resistencia")],
		["footerSize", t("Pie")],
	];
	return (
		<div className="flex flex-col gap-2.5">
			<p className="text-xs font-semibold">{t("Tamaño del texto e interlineado")}</p>
			<p className="text-[11px] text-muted-foreground">
				{t(
					"Cada texto en proporción al del marco (100 % = como viene). Más pequeñas, las reglas dejan más sitio al arte en los marcos con la caja que crece.",
				)}
			</p>
			<SwitchRow
				etiqueta={t("Reglas: tamaño automático")}
				ayuda={t(
					"La letra baja lo justo para que quepa y, en los marcos con la caja que crece, un poco antes de comerse el arte. Apagado, las reglas van al tamaño que elijas y la caja crece lo que haga falta.",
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
				etiqueta={t("Interlineado de las reglas")}
				valor={Math.round((value.rulesLineSpacing ?? 1) * 100)}
				min={70}
				max={160}
				paso={5}
				sufijo="%"
				onChange={(v) => put({ rulesLineSpacing: v === 100 ? undefined : v / 100 })}
			/>
			<SliderRow
				etiqueta={t("Interlineado del pie")}
				valor={Math.round((value.footerLineSpacing ?? 1) * 100)}
				min={70}
				max={160}
				paso={5}
				sufijo="%"
				onChange={(v) => put({ footerLineSpacing: v === 100 ? undefined : v / 100 })}
			/>
			<p className="pt-1 text-xs font-semibold">{t("Posición")}</p>
			<p className="text-[11px] text-muted-foreground">
				{t("Altura de cada cosa, en milímetros: en positivo baja y en negativo sube.")}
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
			<p className="pt-1 text-xs font-semibold">{t("Caja de reglas")}</p>
			<p className="text-[11px] text-muted-foreground">
				{t(
					"Cuánto más alta (en positivo, crece hacia arriba y la ilustración se acorta) o más baja (en negativo, la letra baja si hace falta). A 0, como viene. En el marco Balatro no cambia.",
				)}
			</p>
			<Row
				apilarEnMovil
				etiqueta={t("Altura según el texto")}
				ayuda={t(
					"Dinámica: la caja crece o se encoge según el texto y las fichas con poco texto quedan despejadas. Fija: siempre del alto máximo del marco. Según el marco: lo que decida cada marco (en Clásico y Extendido de la casa es fija).",
				)}
			>
				<SelectField
					valor={heightModeOf(value)}
					opciones={[
						{ valor: "marco", etiqueta: t("Según el marco") },
						{ valor: "dinamica", etiqueta: t("Dinámica") },
						{ valor: "fija", etiqueta: t("Fija") },
					]}
					onChange={(v) => put({ rulesBoxDynamic: v === "marco" ? undefined : v === "dinamica" })}
					ancho="w-36"
				/>
			</Row>
			<SliderRow
				etiqueta={t("Altura de la caja de reglas")}
				valor={value.rulesBoxHeight ?? 0}
				min={-10}
				max={10}
				paso={0.5}
				sufijo=" mm"
				onChange={(v) => put({ rulesBoxHeight: v === 0 ? undefined : v })}
			/>
			<SwitchRow
				etiqueta={t("Radio propio de la ilustración")}
				ayuda={t(
					"Las esquinas de abajo de la ventana de la ilustración, en el estilo despejado (también con los marcos Original). A 0 mm, rectas.",
				)}
				valor={value.artRadius !== undefined}
				onChange={(v) => put({ artRadius: v ? 6 : undefined })}
			/>
			{value.artRadius !== undefined && (
				<SliderRow
					etiqueta={t("Radio de la ilustración")}
					valor={value.artRadius}
					min={0}
					max={20}
					paso={0.5}
					sufijo=" mm"
					onChange={(artRadius) => put({ artRadius })}
				/>
			)}
			<SwitchRow
				etiqueta={t("Difuminado de la ilustración a medida")}
				ayuda={t(
					"Funde con negro el borde de abajo de la ilustración. Sin tocarlo, el del marco (en el extendido, 12 mm con 7 de extensión). A 0 mm, sin difuminado. La extensión hace que la ilustración siga por debajo de su ventana, perdiéndose: se ve donde el marco no la tapa (en el extendido, a los lados de la caja y debajo).",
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
						etiqueta={t("Difuminado de la ilustración")}
						valor={value.artFade}
						min={0}
						max={25}
						paso={0.5}
						sufijo=" mm"
						onChange={(artFade) => put({ artFade })}
					/>
					<SliderRow
						etiqueta={t("Extensión del difuminado")}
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
				etiqueta={t("Esquinas de la carta a medida")}
				ayuda={t(
					"Sin tocarlo, la carta se ve redondeada y se imprime en ángulo recto. A medida, se ve y se imprime igual: a 0 mm, con esquinas rectas (para fundas).",
				)}
				valor={value.cardRadius !== undefined}
				onChange={(v) => put({ cardRadius: v ? 0 : undefined })}
			/>
			{value.cardRadius !== undefined && (
				<SliderRow
					etiqueta={t("Radio de las esquinas de la carta")}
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
				{t("Todo como viene en el marco")}
			</Button>
		</div>
	);
}
