import { type ReactNode, useState } from "react";
import { NumberField } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { useTheme } from "@/components/theme-provider";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { THEMES } from "@/lib/themes";
import { cn } from "@/lib/utils";
import { TweakcnThemes } from "./tweakcn-themes";

/** Interface size, in %: in steps of 5 between these limits. */
const MIN_SCALE = 70;
const MAX_SCALE = 150;

function SettingCard({
	title,
	desc,
	span,
	headerRight,
	children,
}: {
	title: string;
	desc?: string;
	span?: boolean;
	headerRight?: ReactNode;
	children: ReactNode;
}) {
	return (
		<Card className={cn("gap-3 py-4", span && "md:col-span-2")}>
			<CardHeader className="px-4">
				<CardTitle className="text-sm">{title}</CardTitle>
				{(desc || headerRight) && (
					<div className="entra flex flex-wrap items-center justify-between gap-2">
						<CardDescription className="text-xs">{desc}</CardDescription>
						{headerRight}
					</div>
				)}
			</CardHeader>
			<CardContent className="px-4">{children}</CardContent>
		</Card>
	);
}

function MiniCheck({
	checked,
	onChange,
	label,
}: {
	checked: boolean;
	onChange: (b: boolean) => void;
	label: string;
}) {
	return (
		<button
			type="button"
			onClick={() => onChange(!checked)}
			className="flex shrink-0 items-center gap-1.5 text-[11px] text-muted-foreground"
		>
			<span
				className={cn(
					"flex size-3.5 items-center justify-center rounded-[3px] border transition-colors",
					checked ? "border-primary bg-primary text-primary-foreground" : "border-input",
				)}
			>
				{checked && <Icon icon="lucide:check" className="size-2.5" />}
			</span>
			{label}
		</button>
	);
}

function LabeledRange({
	label,
	value,
	display,
	min,
	max,
	step,
	onChange,
	disabled,
}: {
	label: string;
	value: number;
	display: string;
	min: number;
	max: number;
	step: number;
	onChange: (n: number) => void;
	disabled?: boolean;
}) {
	return (
		<div className={cn("flex flex-col gap-1.5", disabled && "opacity-40")}>
			<div className="flex items-center justify-between gap-2 text-[11px] uppercase tracking-wide text-muted-foreground">
				<span>{label}</span>
				<span className="tabular-nums">{display}</span>
			</div>
			<input
				type="range"
				min={min}
				max={max}
				step={step}
				value={value}
				disabled={disabled}
				onChange={(e) => onChange(Number(e.target.value))}
				className="macup-range w-full cursor-pointer disabled:cursor-not-allowed"
			/>
		</div>
	);
}

export function Appearance() {
	const {
		theme,
		setTheme,
		mode,
		setMode,
		scale,
		setScale,
		skin,
		setSkin,
		bg,
		setBg,
		material,
		setMaterial,
		blur,
		setBlur,
		noise,
		setNoise,
		shadow,
		setShadow,
		fxSidebar,
		setFxSidebar,
		heraFiligree,
		setHeraFiligree,
		smoothScroll,
		setSmoothScroll,
	} = useTheme();
	const { t } = useLang();
	const [moreThemes, setMoreThemes] = useState(false);

	const shadowNames = [t("None##feminine"), t("Soft"), t("Normal"), t("Strong"), t("Very strong")];

	return (
		<div className="flex w-full flex-col gap-4">
			<div className="grid grid-cols-1 gap-2.5 md:grid-cols-2">
				<SettingCard title={t("Appearance")} desc={t("Light, dark or the system setting.")}>
					<ToggleGroup
						type="single"
						variant="outline"
						size="sm"
						value={mode}
						onValueChange={(v) => v && setMode(v as typeof mode)}
					>
						<ToggleGroupItem value="light" className="gap-1.5 px-3 text-xs">
							<Icon icon="lucide:sun" className="size-3.5" />
							{t("Light")}
						</ToggleGroupItem>
						<ToggleGroupItem value="dark" className="gap-1.5 px-3 text-xs">
							<Icon icon="lucide:moon" className="size-3.5" />
							{t("Dark")}
						</ToggleGroupItem>
						<ToggleGroupItem value="system" className="gap-1.5 px-3 text-xs">
							<Icon icon="lucide:monitor" className="size-3.5" />
							{t("System")}
						</ToggleGroupItem>
					</ToggleGroup>
				</SettingCard>

				<SettingCard
					title={t("Interface size")}
					desc={t("Scales the whole app.")}
					headerRight={
						<MiniCheck
							checked={smoothScroll}
							onChange={setSmoothScroll}
							label={t("Smooth scrolling")}
						/>
					}
				>
					<div className="flex items-center gap-1.5">
						<Button
							size="icon-sm"
							variant="outline"
							className="size-7"
							disabled={Math.round(scale * 100) <= MIN_SCALE}
							onClick={() => setScale(Math.max(MIN_SCALE, Math.round(scale * 100) - 5) / 100)}
							aria-label={t("Decrease")}
						>
							<Icon icon="lucide:minus" />
						</Button>
						<NumberField
							valor={Math.round(scale * 100)}
							onChange={(v) => setScale((v ?? 100) / 100)}
							min={MIN_SCALE}
							max={MAX_SCALE}
							paso={5}
							sufijo="%"
							ancho="w-20"
							ariaLabel={t("Interface size")}
						/>
						<Button
							size="icon-sm"
							variant="outline"
							className="size-7"
							disabled={Math.round(scale * 100) >= MAX_SCALE}
							onClick={() => setScale(Math.min(MAX_SCALE, Math.round(scale * 100) + 5) / 100)}
							aria-label={t("Increase")}
						>
							<Icon icon="lucide:plus" />
						</Button>
						<Button size="sm" variant="ghost" className="h-7 text-xs" onClick={() => setScale(1)}>
							100 %
						</Button>
					</div>
				</SettingCard>

				<SettingCard
					title={t("Surface style")}
					desc={t("Zeus: 3D relief. Hera: floating glass design.")}
				>
					{/* With the Base theme the effects are off on purpose (see `ThemeProvider`). If it
              were not said here, whoever pressed Hera would see that nothing happens and think
              it is broken. */}
					{theme === "base" && (
						<p className="entra mb-2 rounded-lg border border-amber-500/40 bg-amber-500/10 px-2.5 py-1.5 text-[11px] leading-snug text-muted-foreground">
							{t("With the")} <strong className="text-foreground">Base</strong>{" "}
							{t(
								"theme this doesn't apply: Base is drawn exactly as shadcn ships it — no glass, no background and no shadows — so you can compare against it. Whatever you choose here is saved and comes back as soon as you switch theme.",
							)}
						</p>
					)}
					<div className="flex flex-wrap items-center gap-3">
						<ToggleGroup
							type="single"
							variant="outline"
							size="sm"
							value={skin}
							onValueChange={(v) => v && setSkin(v as typeof skin)}
						>
							<ToggleGroupItem value="none" className="px-3 text-xs">
								{t("Flat")}
							</ToggleGroupItem>
							<ToggleGroupItem value="zeus" className="px-3 text-xs">
								Zeus
							</ToggleGroupItem>
							<ToggleGroupItem value="hera" className="px-3 text-xs">
								Hera
							</ToggleGroupItem>
						</ToggleGroup>
						{skin === "hera" && (
							<MiniCheck checked={heraFiligree} onChange={setHeraFiligree} label={t("Filigree")} />
						)}
					</div>
				</SettingCard>

				<SettingCard title={t("Background")} desc={t("For the Flat style.")}>
					<ToggleGroup
						type="single"
						variant="outline"
						size="sm"
						value={bg}
						onValueChange={(v) => v && setBg(v as typeof bg)}
					>
						<ToggleGroupItem value="none" className="px-3 text-xs">
							{t("Plain")}
						</ToggleGroupItem>
						<ToggleGroupItem value="gradient" className="px-3 text-xs">
							{t("Gradient")}
						</ToggleGroupItem>
						<ToggleGroupItem value="aurora" className="px-3 text-xs">
							Aurora
						</ToggleGroupItem>
					</ToggleGroup>
				</SettingCard>

				<SettingCard
					title={t("Card material")}
					desc={t("Solid, glass, or matte glass with grain.")}
				>
					<ToggleGroup
						type="single"
						variant="outline"
						size="sm"
						value={material}
						onValueChange={(v) => v && setMaterial(v as typeof material)}
					>
						<ToggleGroupItem value="solid" className="px-3 text-xs">
							{t("Solid")}
						</ToggleGroupItem>
						<ToggleGroupItem value="glass" className="px-3 text-xs">
							{t("Glass")}
						</ToggleGroupItem>
						<ToggleGroupItem value="matte" className="px-3 text-xs">
							{t("Matte")}
						</ToggleGroupItem>
					</ToggleGroup>
				</SettingCard>

				<SettingCard
					title={t("Effects")}
					desc={t("Blur, grain and shadow.")}
					headerRight={
						<MiniCheck
							checked={fxSidebar}
							onChange={setFxSidebar}
							label={t("Include the side panels")}
						/>
					}
				>
					<div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
						<LabeledRange
							label={t("Blur")}
							value={blur}
							display={`${blur}`}
							min={0}
							max={40}
							step={1}
							onChange={setBlur}
							disabled={material === "solid"}
						/>
						<LabeledRange
							label={t("Grain")}
							value={noise}
							display={`${Math.round(noise * 100)}`}
							min={0}
							max={0.5}
							step={0.01}
							onChange={setNoise}
							disabled={material !== "matte"}
						/>
						<LabeledRange
							label={t("Shadow")}
							value={shadow}
							display={shadowNames[shadow] ?? t("Normal")}
							min={0}
							max={4}
							step={1}
							onChange={setShadow}
						/>
					</div>
				</SettingCard>

				<SettingCard
					title={t("Colour theme")}
					span
					headerRight={
						<Button size="sm" variant="outline" onClick={() => setMoreThemes(true)}>
							<Icon icon="lucide:palette" />
							{t("More themes…")}
						</Button>
					}
				>
					<div className="grid grid-cols-2 gap-2 sm:grid-cols-3 lg:grid-cols-4">
						{/* `themeEntry` and not `t`: `t` is already this screen's translation function, and
                calling the theme that again shadowed it inside the loop. */}
						{THEMES.map((themeEntry) => (
							<button
								key={themeEntry.name}
								onClick={() => setTheme(themeEntry.name)}
								className={cn(
									"soft-hover relative flex items-center gap-2 rounded-md border px-2.5 py-2 text-left transition-colors",
									theme === themeEntry.name && "border-primary ring-1 ring-primary",
								)}
							>
								<span
									className="size-4 shrink-0 rounded-full border"
									style={{ background: themeEntry.swatch }}
								/>
								<span className="truncate text-xs font-medium">{themeEntry.label}</span>
								{theme === themeEntry.name && (
									<Icon icon="lucide:check" className="ml-auto size-3.5 shrink-0 text-primary" />
								)}
							</button>
						))}
					</div>
				</SettingCard>
			</div>
			<TweakcnThemes abierto={moreThemes} onCerrar={() => setMoreThemes(false)} />
		</div>
	);
}
