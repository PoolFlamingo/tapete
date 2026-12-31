import { type ReactNode, useEffect, useId, useState } from "react";
import { Icon } from "@/components/icon";
import { Input } from "@/components/ui/input";
import {
	Select,
	SelectContent,
	SelectGroup,
	SelectItem,
	SelectLabel,
	SelectTrigger,
	SelectValue,
} from "@/components/ui/select";
import { Slider } from "@/components/ui/slider";
import { Switch } from "@/components/ui/switch";
import { WithHelp } from "@/components/with-help";
import { cn } from "@/lib/utils";

/**
 * The small controls of the panels (export settings, list options): a row with its label on
 * the left and the control on the right, in the house density (`text-xs`, `gap-2.5`).
 */

/** A collapsible section; it remembers whether it was open. */
export function FieldSection({
	id,
	title,
	icon,
	children,
	openAtStart = true,
	extra,
	fixed = false,
}: {
	id: string;
	title: string;
	icon?: ReactNode;
	children: ReactNode;
	openAtStart?: boolean;
	extra?: ReactNode;
	/** Always open and without a collapse button (it is already inside its own screen: the
	 *  Settings section on a phone). */
	fixed?: boolean;
}) {
	const key = `tapete.seccion.${id}`;
	const [isOpen, setIsOpen] = useState(() => {
		try {
			const v = localStorage.getItem(key);
			return v === null ? openAtStart : v === "1";
		} catch {
			return openAtStart;
		}
	});
	const change = () => {
		setIsOpen(!isOpen);
		try {
			localStorage.setItem(key, isOpen ? "0" : "1");
		} catch {
			/* no storage */
		}
	};
	return (
		<section className="rounded-lg border bg-card/40">
			<div className="flex items-center gap-1.5 px-2.5 py-2">
				{fixed ? (
					<span className="flex flex-1 items-center gap-1.5 text-left text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
						{icon}
						{title}
					</span>
				) : (
					<button
						type="button"
						onClick={change}
						aria-expanded={isOpen}
						className="flex flex-1 items-center gap-1.5 text-left text-[11px] font-semibold uppercase tracking-wider text-muted-foreground hover:text-foreground"
					>
						<Icon
							icon="lucide:chevron-right"
							className={cn("size-3.5 transition-transform", isOpen && "rotate-90")}
						/>
						{icon}
						{title}
					</button>
				)}
				{extra}
			</div>
			{(isOpen || fixed) && <div className="flex flex-col gap-2.5 px-2.5 pb-2.5">{children}</div>}
		</section>
	);
}

/**
 * A label with its control on the right. `help` goes in a tooltip (on touch, in the “ⓘ”
 * next to it: `WithHelp`). `stackOnMobile`: on a phone the label goes above the control (at
 * 411 px the two do not fit on one line). With a finger, in all of them, a long label wraps
 * instead of being cut off with “…”; on desktop, only inside something with `data-wrap-labels`
 * (a narrow column, like the settings of «Play»).
 */
export function Row({
	label,
	help,
	children,
	htmlFor,
	className,
	stackOnMobile = false,
}: {
	label: string;
	help?: string;
	children: ReactNode;
	htmlFor?: string;
	className?: string;
	stackOnMobile?: boolean;
}) {
	const text = (
		<label
			htmlFor={htmlFor}
			className={cn(
				"min-w-0 flex-1 truncate text-xs text-foreground/90 [[data-touch]_&]:whitespace-normal [[data-wrap-labels]_&]:whitespace-normal",
			)}
		>
			{label}
		</label>
	);
	return (
		<div
			className={cn(
				"flex min-h-7 items-center gap-2.5",
				stackOnMobile &&
					"[[data-form-factor=phone]_&]:flex-col [[data-form-factor=phone]_&]:items-stretch [[data-form-factor=phone]_&]:gap-1.5",
				className,
			)}
		>
			{help ? (
				<WithHelp content={help} className="[[data-touch]_&]:min-w-0 [[data-touch]_&]:flex-1">
					{text}
				</WithHelp>
			) : (
				text
			)}
			<div className="flex shrink-0 items-center gap-1.5">{children}</div>
		</div>
	);
}

/**
 * A number with a suffix (“mm”, “%”). It is typed freely and committed on blur or with
 * Enter; anything that is not a number or is out of range reverts to what was there.
 */
export function NumberField({
	value,
	onChange,
	min,
	max,
	step = 0.1,
	suffix,
	width = "w-20",
	id,
	emptyIsNull,
	live = false,
	placeholder,
	ariaLabel,
}: {
	value: number | null;
	onChange: (v: number | null) => void;
	min?: number;
	max?: number;
	step?: number;
	suffix?: string;
	width?: string;
	id?: string;
	/** Leaving it empty means `null` (e.g. “Split every N sheets”). */
	emptyIsNull?: boolean;
	/** Whole numbers count while they are being typed, for what is worked out beside the field. */
	live?: boolean;
	placeholder?: string;
	ariaLabel?: string;
}) {
	const [text, setText] = useState(value === null ? "" : String(value));
	useEffect(() => setText(value === null ? "" : String(value)), [value]);

	const commit = () => {
		const clean = text.trim().replace(",", ".");
		if (clean === "" && emptyIsNull) {
			if (value !== null) onChange(null);
			return;
		}
		const n = Number(clean);
		if (!Number.isFinite(n) || clean === "") return setText(value === null ? "" : String(value));
		const clamped = Math.min(max ?? n, Math.max(min ?? n, n));
		const rounded = Math.round(clamped / step) * step;
		const final = Number(rounded.toFixed(4));
		setText(String(final));
		if (final !== value) onChange(final);
	};

	const type = (s: string) => {
		setText(s);
		if (!live) return;
		const n = Number(s);
		if (s.trim() === "") {
			if (emptyIsNull && value !== null) onChange(null);
		} else if (/^-?\d+$/.test(s) && n >= (min ?? n) && n <= (max ?? n) && n !== value) onChange(n);
	};

	return (
		<div className="relative">
			<Input
				id={id}
				inputMode="decimal"
				value={text}
				placeholder={placeholder}
				aria-label={ariaLabel}
				onChange={(e) => type(e.target.value)}
				onBlur={commit}
				onKeyDown={(e) => {
					if (e.key === "Enter") commit();
					if (e.key === "ArrowUp" || e.key === "ArrowDown") {
						e.preventDefault();
						// An empty field starts from 0, not from the lowest it admits.
						const base = value ?? Math.min(max ?? 0, Math.max(min ?? 0, 0));
						const n = base + (e.key === "ArrowUp" ? step : -step) * (e.shiftKey ? 10 : 1);
						const clamped = Math.min(max ?? n, Math.max(min ?? n, n));
						onChange(Number(clamped.toFixed(4)));
					}
				}}
				className={cn("h-7 px-2 text-right font-mono text-xs", width)}
				// Room for the suffix, sized to its text.
				style={suffix ? { paddingRight: `${1 + suffix.length * 0.45}rem` } : undefined}
			/>
			{suffix && (
				<span className="pointer-events-none absolute inset-y-0 right-2 flex items-center text-[10px] text-muted-foreground">
					{suffix}
				</span>
			)}
		</div>
	);
}

export function SwitchRow({
	label,
	help,
	value,
	onChange,
	disabled: isDisabled,
}: {
	label: string;
	help?: string;
	value: boolean;
	onChange: (v: boolean) => void;
	disabled?: boolean;
}) {
	const id = useId();
	return (
		<Row label={label} help={help} htmlFor={id}>
			<Switch id={id} checked={value} onCheckedChange={onChange} disabled={isDisabled} />
		</Row>
	);
}

export type SelectOption<V extends string> = { value: V; label: string; group?: string };

export function SelectField<V extends string>({
	value,
	options,
	onChange,
	width = "w-36",
	ariaLabel,
}: {
	value: V;
	options: SelectOption<V>[];
	onChange: (v: V) => void;
	width?: string;
	ariaLabel?: string;
}) {
	const groups = new Map<string, SelectOption<V>[]>();
	for (const o of options) {
		const g = o.group ?? "";
		groups.set(g, [...(groups.get(g) ?? []), o]);
	}
	return (
		<Select value={value} onValueChange={(v) => onChange(v as V)}>
			<SelectTrigger size="sm" className={cn("h-7 text-xs", width)} aria-label={ariaLabel}>
				<SelectValue />
			</SelectTrigger>
			<SelectContent>
				{[...groups].map(([g, ops]) => (
					<SelectGroup key={g || "_"}>
						{g && <SelectLabel className="text-[10px] uppercase">{g}</SelectLabel>}
						{ops.map((o) => (
							<SelectItem key={o.value} value={o.value} className="text-xs">
								{o.label}
							</SelectItem>
						))}
					</SelectGroup>
				))}
			</SelectContent>
		</Select>
	);
}

/** A slider with its number beside it. */
export function SliderRow({
	label,
	value,
	onChange,
	onDrop: onRelease,
	min,
	max,
	step = 1,
	suffix = "",
}: {
	label: string;
	value: number;
	onChange: (v: number) => void;
	/** When the slider is released (for the expensive stuff: requesting a render). */
	onDrop?: (v: number) => void;
	min: number;
	max: number;
	step?: number;
	suffix?: string;
}) {
	return (
		<div className="flex flex-col gap-1.5">
			<div className="flex items-center justify-between text-xs">
				<span className="text-foreground/90">{label}</span>
				<span className="font-mono text-[11px] text-muted-foreground">
					{Number(value.toFixed(2))}
					{suffix}
				</span>
			</div>
			<Slider
				value={[value]}
				min={min}
				max={max}
				step={step}
				onValueChange={([v]) => onChange(v)}
				onValueCommit={([v]) => onRelease?.(v)}
				aria-label={label}
			/>
		</div>
	);
}
