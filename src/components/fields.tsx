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
 * Los controles pequeños de los paneles (ajustes de exportación, opciones de
 * la lista): una fila con su etiqueta a la izquierda y el control a la
 * derecha, en la densidad de la casa (`text-xs`, `gap-2.5`).
 */

/** Una sección plegable; recuerda si estaba abierta. */
export function FieldSection({
	id,
	titulo: title,
	icono: icon,
	children,
	abiertaAlPrincipio: openAtStart = true,
	extra,
	fija: fixed = false,
}: {
	id: string;
	titulo: string;
	icono?: ReactNode;
	children: ReactNode;
	abiertaAlPrincipio?: boolean;
	extra?: ReactNode;
	/** Siempre abierta y sin botón de plegar (ya está dentro de su propia
	 *  pantalla: la sección de Ajustes en móvil). */
	fija?: boolean;
}) {
	const key = `proxybuilder.seccion.${id}`;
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
			/* sin almacenamiento */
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
 * Una etiqueta con su control a la derecha. `ayuda` va en un tooltip (en
 * táctil, en el «ⓘ» de al lado: `ConAyuda`). `apilarEnMovil`: en el móvil la
 * etiqueta va encima del control (en 411 px no caben los dos en una línea).
 * Con el dedo, en todas, la etiqueta larga baja de línea en vez de cortarse
 * con «…». En escritorio no cambia nada.
 */
export function Row({
	etiqueta: label,
	ayuda: help,
	children,
	htmlFor,
	className,
	apilarEnMovil: stackOnMobile = false,
}: {
	etiqueta: string;
	ayuda?: string;
	children: ReactNode;
	htmlFor?: string;
	className?: string;
	apilarEnMovil?: boolean;
}) {
	const text = (
		<label
			htmlFor={htmlFor}
			className={cn(
				"min-w-0 flex-1 truncate text-xs text-foreground/90 [[data-tactil]_&]:whitespace-normal",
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
					"[[data-formato=movil]_&]:flex-col [[data-formato=movil]_&]:items-stretch [[data-formato=movil]_&]:gap-1.5",
				className,
			)}
		>
			{help ? (
				<WithHelp content={help} className="[[data-tactil]_&]:min-w-0 [[data-tactil]_&]:flex-1">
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
 * Un número con sufijo («mm», «%»). Se escribe libre y se confirma al salir
 * o con Enter; lo que no es número o se sale del rango vuelve a lo que había.
 */
export function NumberField({
	valor: value,
	onChange,
	min,
	max,
	paso: step = 0.1,
	sufijo: suffix,
	ancho: width = "w-20",
	id,
	vacioEsNulo: emptyIsNull,
	placeholder,
	ariaLabel,
}: {
	valor: number | null;
	onChange: (v: number | null) => void;
	min?: number;
	max?: number;
	paso?: number;
	sufijo?: string;
	ancho?: string;
	id?: string;
	/** Dejarlo vacío vale `null` (p. ej. «Partir cada N hojas»). */
	vacioEsNulo?: boolean;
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

	return (
		<div className="relative">
			<Input
				id={id}
				inputMode="decimal"
				value={text}
				placeholder={placeholder}
				aria-label={ariaLabel}
				onChange={(e) => setText(e.target.value)}
				onBlur={commit}
				onKeyDown={(e) => {
					if (e.key === "Enter") commit();
					if (e.key === "ArrowUp" || e.key === "ArrowDown") {
						e.preventDefault();
						const base = value ?? min ?? 0;
						const n = base + (e.key === "ArrowUp" ? step : -step) * (e.shiftKey ? 10 : 1);
						const clamped = Math.min(max ?? n, Math.max(min ?? n, n));
						onChange(Number(clamped.toFixed(4)));
					}
				}}
				className={cn("h-7 px-2 text-right font-mono text-xs", width)}
				// Hueco para el sufijo, a la medida de su texto.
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
	etiqueta: label,
	ayuda: help,
	valor: value,
	onChange,
	deshabilitado: isDisabled,
}: {
	etiqueta: string;
	ayuda?: string;
	valor: boolean;
	onChange: (v: boolean) => void;
	deshabilitado?: boolean;
}) {
	const id = useId();
	return (
		<Row etiqueta={label} ayuda={help} htmlFor={id}>
			<Switch id={id} checked={value} onCheckedChange={onChange} disabled={isDisabled} />
		</Row>
	);
}

export type SelectOption<V extends string> = { valor: V; etiqueta: string; grupo?: string };

export function SelectField<V extends string>({
	valor: value,
	opciones: options,
	onChange,
	ancho: width = "w-36",
	ariaLabel,
}: {
	valor: V;
	opciones: SelectOption<V>[];
	onChange: (v: V) => void;
	ancho?: string;
	ariaLabel?: string;
}) {
	const groups = new Map<string, SelectOption<V>[]>();
	for (const o of options) {
		const g = o.grupo ?? "";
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
							<SelectItem key={o.valor} value={o.valor} className="text-xs">
								{o.etiqueta}
							</SelectItem>
						))}
					</SelectGroup>
				))}
			</SelectContent>
		</Select>
	);
}

/** Un deslizador con su número al lado. */
export function SliderRow({
	etiqueta: label,
	valor: value,
	onChange,
	onSoltar: onRelease,
	min,
	max,
	paso: step = 1,
	sufijo: suffix = "",
}: {
	etiqueta: string;
	valor: number;
	onChange: (v: number) => void;
	/** Al soltar el deslizador (para lo caro: pedir un render). */
	onSoltar?: (v: number) => void;
	min: number;
	max: number;
	paso?: number;
	sufijo?: string;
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
