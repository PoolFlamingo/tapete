import { useEffect, useRef, useState } from "react";
import type { DesignLang } from "@/bindings/DesignLang";
import type { DesignWarning } from "@/bindings/DesignWarning";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Popover, PopoverAnchor, PopoverContent } from "@/components/ui/popover";
import { ScrollArea } from "@/components/ui/scroll-area";
import { cn } from "@/lib/utils";
import { type WarningLevel, warningLevel, warningText } from "./texts";

/** Lo que cambia de un nivel a otro: icono, color y textos. */
const LEVELS: {
	nivel: WarningLevel;
	icono: string;
	color: string;
	titulo: string;
	vacio: string;
}[] = [
	{
		nivel: "error",
		icono: "lucide:octagon-alert",
		color: "text-destructive",
		titulo: markForTranslation("Errores"),
		vacio: markForTranslation("No hay ningún error que mostrar."),
	},
	{
		nivel: "aviso",
		icono: "lucide:triangle-alert",
		color: "text-amber-700 dark:text-amber-400",
		titulo: markForTranslation("Avisos"),
		vacio: markForTranslation("No hay ningún aviso que mostrar."),
	},
	{
		nivel: "info",
		icono: "lucide:info",
		color: "text-muted-foreground",
		titulo: markForTranslation("Información"),
		vacio: markForTranslation("No hay ninguna información que mostrar."),
	},
];

/** Lo que tarda en cerrarse al salir el ratón (para poder pasar al globo). */
const CLOSE_MS = 150;

/** Con el dedo o el lápiz no hay «encima»: el globo se abre y se cierra con un toque. */
const withMouse = (e: { pointerType?: string }) => e.pointerType === "mouse";

/**
 * La franja de incidencias de la carta, siempre en su sitio: un contador por
 * nivel (errores, avisos, información), aunque sea 0, para que la vista
 * previa no salte cuando aparece o desaparece uno. Al pasar el ratón sobre un
 * contador sale el globo con lo que hay (o que no hay nada); con el dedo, un
 * toque lo abre y otro (o tocar fuera) lo cierra.
 *
 * `compacta` (junto a la carta, en el móvil): en columna y solo los niveles con
 * algo, sin franja, para que la carta se quede con ese alto.
 */
export function Issues({
	avisos: notices,
	setLang,
	compacta: compact = false,
}: {
	avisos: DesignWarning[];
	setLang: (l: DesignLang) => void;
	compacta?: boolean;
}) {
	if (compact)
		return (
			<div className="flex flex-col items-end" data-tutorial="disenar-incidencias">
				{LEVELS.map((n) => {
					const ofThisLevel = notices.filter((a) => warningLevel(a) === n.nivel);
					if (ofThisLevel.length === 0) return null;
					return (
						<CountBadge key={n.nivel} {...n} avisos={ofThisLevel} setLang={setLang} lado="bottom" />
					);
				})}
			</div>
		);
	return (
		<div
			className="flex h-8 shrink-0 items-center gap-1 border-t px-2 [[data-tactil]_&]:h-11"
			data-tutorial="disenar-incidencias"
		>
			{LEVELS.map((n) => (
				<CountBadge
					key={n.nivel}
					{...n}
					avisos={notices.filter((a) => warningLevel(a) === n.nivel)}
					setLang={setLang}
				/>
			))}
		</div>
	);
}

function CountBadge({
	icono: icon,
	color,
	titulo: title,
	vacio: empty,
	avisos: notices,
	setLang,
	lado: side = "top",
}: (typeof LEVELS)[number] & {
	avisos: DesignWarning[];
	setLang: (l: DesignLang) => void;
	lado?: "top" | "bottom";
}) {
	const { t } = useLang();
	const [isOpen, setIsOpen] = useState(false);
	const closeTimer = useRef<number | undefined>(undefined);
	const button = useRef<HTMLButtonElement>(null);
	// Cómo se toca de verdad (no lo que diga la plataforma): un portátil con
	// pantalla táctil tiene las dos cosas.
	const byTouch = useRef(false);
	const show = () => {
		window.clearTimeout(closeTimer.current);
		setIsOpen(true);
	};
	const close = () => {
		window.clearTimeout(closeTimer.current);
		closeTimer.current = window.setTimeout(() => setIsOpen(false), CLOSE_MS);
	};
	useEffect(() => () => window.clearTimeout(closeTimer.current), []);

	return (
		<Popover open={isOpen} onOpenChange={setIsOpen}>
			<PopoverAnchor asChild>
				<button
					ref={button}
					type="button"
					className={cn(
						"flex h-6 items-center gap-1 rounded-md px-1.5 text-[11px] font-medium tabular-nums outline-none hover:bg-accent focus-visible:ring-[3px] focus-visible:ring-ring/50 [[data-tactil]_&]:h-11 [[data-tactil]_&]:min-w-11 [[data-tactil]_&]:justify-center",
						notices.length > 0 ? color : "text-muted-foreground/60",
					)}
					aria-label={`${t(title)}: ${notices.length}`}
					onPointerDown={(e) => {
						byTouch.current = !withMouse(e);
					}}
					onKeyDown={() => {
						byTouch.current = false;
					}}
					// táctil: con el dedo no hay «encima»: un toque (`onClick`) abre y cierra el
					// globo, y tocar fuera lo cierra; el entrar y salir solo valen con el ratón.
					onPointerEnter={(e) => withMouse(e) && show()}
					onPointerLeave={(e) => withMouse(e) && close()}
					onClick={() => {
						if (byTouch.current) setIsOpen((a) => !a);
					}}
					onFocus={(e) => {
						// El foco que deja un toque no abre nada: solo el del teclado.
						if (!byTouch.current && e.currentTarget.matches(":focus-visible")) show();
					}}
					onBlur={() => {
						if (!byTouch.current) close();
					}}
				>
					<Icon icon={icon} className="size-3.5" />
					{notices.length}
				</button>
			</PopoverAnchor>
			<PopoverContent
				side={side}
				align={side === "top" ? "start" : "end"}
				className="w-[min(20rem,calc(100vw-1rem))] p-0"
				// táctil: lo mismo que el botón: el globo se queda abierto mientras se lee y
				// se cierra tocando fuera (salvo en el propio botón, que ya lo alterna).
				onPointerEnter={(e) => withMouse(e) && show()}
				onPointerLeave={(e) => withMouse(e) && close()}
				onInteractOutside={(e) => {
					if (e.target instanceof Node && button.current?.contains(e.target)) e.preventDefault();
				}}
				onOpenAutoFocus={(e) => e.preventDefault()}
				onCloseAutoFocus={(e) => e.preventDefault()}
			>
				<p className="border-b px-2.5 py-1.5 text-xs font-semibold">{t(title)}</p>
				{notices.length === 0 ? (
					<p className="px-2.5 py-2 text-[11px] text-muted-foreground">{t(empty)}</p>
				) : (
					<ScrollArea viewportClassName="max-h-64">
						<ul className="flex flex-col gap-2 p-2.5">
							{notices.map((a) => (
								<li
									key={JSON.stringify(a)}
									className="flex items-start gap-1.5 text-[11px] text-popover-foreground"
								>
									<Icon icon={icon} className={cn("mt-px size-3.5 shrink-0", color)} />
									<span className="min-w-0 flex-1">{warningText(a, t)}</span>
									{a.kind === "faltanLetras" && (
										<Button size="xs" variant="outline" onClick={() => setLang(a.lang)}>
											<Icon icon="lucide:download" />
											{t("Bajar las letras")}
										</Button>
									)}
								</li>
							))}
						</ul>
					</ScrollArea>
				)}
			</PopoverContent>
		</Popover>
	);
}
