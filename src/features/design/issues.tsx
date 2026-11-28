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

/** What changes from one level to another: icon, color and texts. */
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
		titulo: markForTranslation("Errors"),
		vacio: markForTranslation("There are no errors to show."),
	},
	{
		nivel: "aviso",
		icono: "lucide:triangle-alert",
		color: "text-amber-700 dark:text-amber-400",
		titulo: markForTranslation("Warnings"),
		vacio: markForTranslation("There are no warnings to show."),
	},
	{
		nivel: "info",
		icono: "lucide:info",
		color: "text-muted-foreground",
		titulo: markForTranslation("Information"),
		vacio: markForTranslation("There is no information to show."),
	},
];

/** How long it takes to close when the mouse leaves (so you can move into the balloon). */
const CLOSE_MS = 150;

/** With a finger or a pen there is no “hover”: the balloon opens and closes with a tap. */
const withMouse = (e: { pointerType?: string }) => e.pointerType === "mouse";

/**
 * The card's issue strip, always in its place: one counter per level (errors, warnings,
 * information), even if it is 0, so that the preview does not jump when one appears or disappears.
 * Hovering over a counter brings up the balloon with what there is (or that there is nothing); with
 * a finger, one tap opens it and another (or tapping outside) closes it.
 *
 * `compacta` (next to the card, on mobile): in a column and only the levels that have something,
 * with no strip, so that the card gets that height.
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
	// How it is really being touched (not what the platform says): a laptop with a touchscreen has
	// both things.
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
					// touch: with a finger there is no “hover”: a tap (`onClick`) opens and closes the
					// balloon, and tapping outside closes it; entering and leaving only work with the mouse.
					onPointerEnter={(e) => withMouse(e) && show()}
					onPointerLeave={(e) => withMouse(e) && close()}
					onClick={() => {
						if (byTouch.current) setIsOpen((a) => !a);
					}}
					onFocus={(e) => {
						// The focus a tap leaves behind opens nothing: only keyboard focus does.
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
				// touch: same as the button: the balloon stays open while being read and closes on tapping
				// outside (except on the button itself, which already toggles it).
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
											{t("Download the fonts")}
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
