import { useMemo, useState } from "react";
import type { DesignLang } from "@/bindings/DesignLang";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { TouchHelp } from "@/components/touch-help";
import { Input } from "@/components/ui/input";
import { ScrollArea } from "@/components/ui/scroll-area";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { textsFor } from "@/lib/by-language";
import { useFormFactor } from "@/lib/form-factor";
import { encodeParams, thumbnailUrl } from "@/lib/image-url";
import { cn } from "@/lib/utils";
import { useDeck } from "@/stores/deck-store";
import { type CardGroup, type DesignState, stateOf } from "./groups";

const STATES: Record<DesignState, { clase: string }> = {
	sinVincular: { clase: "bg-muted text-muted-foreground" },
	sinDiseno: { clase: "bg-muted text-foreground/70" },
	borrador: { clase: "bg-amber-500/15 text-amber-700 dark:text-amber-300" },
	listo: { clase: "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300" },
};

/** El nombre con que se enseña una carta: el del diseño en el idioma del deck
 *  y, sin él, el español o el original. */
export function nameOf(g: CardGroup, lang: DesignLang, unnamed: string): string {
	const c = g.cartas[0];
	const texts = c?.design?.faces[0]?.texts;
	return (texts && textsFor(texts, lang).name) || texts?.es.name || c?.meta.name || unnamed;
}

/** Las cartas del deck, una fila por carta (con sus copias), y su estado. */
export function CardList({
	grupos: groups,
	elegido: picked,
	onElegir: onPick,
}: {
	grupos: CardGroup[];
	elegido: string | null;
	onElegir: (g: CardGroup) => void;
}) {
	const { t } = useLang();
	const { tactil: isTouch } = useFormFactor();
	const settings = useDeck((s) => s.deck?.settings);
	const lang = settings?.designLang ?? "es";
	const [filter, setFilter] = useState("");
	const label: Record<DesignState, string> = {
		sinVincular: t("Sin vincular"),
		sinDiseno: t("Sin diseño"),
		borrador: t("Borrador"),
		listo: t("Listo"),
	};
	const visibleItems = useMemo(() => {
		const f = filter.trim().toLowerCase();
		if (!f) return groups;
		return groups.filter((g) => {
			const c = g.cartas[0];
			const texts = c?.design?.faces[0]?.texts;
			// El nombre en cualquier idioma del diseño.
			const names = [c?.meta.name, ...Object.values(texts ?? {}).map((x) => x?.name)];
			return names.some((n) => n?.toLowerCase().includes(f));
		});
	}, [groups, filter]);
	const completed = groups.filter((g) => stateOf(g) === "listo").length;

	return (
		<div className="flex h-full flex-col gap-2.5 p-2.5" data-tutorial="disenar-lista">
			<div className="relative">
				<Icon
					icon="lucide:search"
					className="pointer-events-none absolute top-1/2 left-2 size-3.5 -translate-y-1/2 text-muted-foreground"
				/>
				<Input
					value={filter}
					onChange={(e) => setFilter(e.target.value)}
					placeholder={t("Buscar carta…")}
					className="h-8 pl-7 text-xs"
				/>
			</div>
			<p className="text-[11px] text-muted-foreground">
				{t("{hechas} de {total} listas", { hechas: completed, total: groups.length })}
			</p>
			<ScrollArea className="min-h-0 flex-1">
				<ul className="flex flex-col gap-1 p-1 pr-2.5">
					{visibleItems.map((g) => {
						const c = g.cartas[0];
						if (!c) return null;
						const state = stateOf(g);
						const name = nameOf(g, lang, t("Carta sin nombre"));
						const row = (
							<button
								type="button"
								onClick={() => state !== "sinVincular" && onPick(g)}
								disabled={state === "sinVincular"}
								className={cn(
									"flex w-full items-center gap-2.5 rounded-md p-1.5 text-left hover:bg-muted disabled:cursor-not-allowed disabled:opacity-55",
									picked === g.clave && "bg-muted ring-1 ring-primary/50",
								)}
							>
								<div className="aspect-[63/88] w-9 shrink-0 overflow-hidden rounded-[3px] bg-muted">
									{c.front && settings && (
										<img
											src={thumbnailUrl(
												c.front.blob,
												encodeParams(settings, c.edits, false, 0),
												146,
											)}
											alt=""
											loading="lazy"
											className="size-full object-cover"
										/>
									)}
								</div>
								<div className="min-w-0 flex-1">
									<div className="truncate text-xs font-medium">{name}</div>
									{c.design && c.meta.name && c.meta.name !== name && (
										<div className="truncate text-[10px] text-muted-foreground">{c.meta.name}</div>
									)}
									<div className="mt-0.5 flex items-center gap-1.5">
										<span
											className={cn(
												"rounded px-1.5 py-px text-[10px] font-medium",
												STATES[state].clase,
											)}
										>
											{label[state]}
										</span>
										{g.cartas.length > 1 && (
											<span className="text-[10px] text-muted-foreground">×{g.cartas.length}</span>
										)}
									</div>
								</div>
								{state === "sinVincular" && (
									<Icon icon="lucide:link-2-off" className="size-3.5 text-muted-foreground" />
								)}
							</button>
						);
						const unlinked = isTouch
							? t(
									"Vincúlala primero con su carta de Scryfall (mantén pulsada la carta en el deck → «Vincular con una carta…»).",
								)
							: t(
									"Vincúlala primero con su carta de Scryfall (clic derecho en el deck → «Vincular con una carta…»).",
								);
						return (
							<li key={g.clave}>
								{state === "sinVincular" ? (
									<div className="flex items-center gap-1">
										<WithTooltip content={unlinked}>
											<span className="block min-w-0 flex-1">{row}</span>
										</WithTooltip>
										{/* Con el dedo no hay tooltip: el «ⓘ» de al lado dice lo mismo. */}
										<TouchHelp>{unlinked}</TouchHelp>
									</div>
								) : (
									row
								)}
							</li>
						);
					})}
				</ul>
			</ScrollArea>
		</div>
	);
}
