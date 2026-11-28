import type { ReactNode } from "react";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";

export interface SectionEntry {
	id: string;
	titulo: string;
	/** An Iconify id. */
	icono: string;
	detalle?: ReactNode;
}

/**
 * The list that replaces a dialog's tabs (or stacked sections) on a phone: one big row per
 * section, which enters it. To leave the section, `SectionBar`; Android's “back” is handled
 * by the dialog with `backOnEscape` (`lib/mobile-section.ts`).
 */
export function SectionList({
	secciones: sections,
	onElegir: onPick,
}: {
	secciones: SectionEntry[];
	onElegir: (id: string) => void;
}) {
	return (
		<ul className="flex flex-col gap-2.5 p-1 landscape:grid landscape:grid-cols-2">
			{sections.map((s) => (
				<li key={s.id}>
					<button
						type="button"
						onClick={() => onPick(s.id)}
						className="flex min-h-12 w-full items-center gap-2.5 rounded-lg border bg-card/40 px-3 py-2 text-left outline-none transition-colors hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring"
					>
						<Icon icon={s.icono} className="size-4 shrink-0 text-muted-foreground" />
						<span className="flex min-w-0 flex-1 flex-col">
							<span className="truncate text-xs font-medium">{s.titulo}</span>
							{s.detalle && (
								<span className="truncate text-[11px] text-muted-foreground">{s.detalle}</span>
							)}
						</span>
						<Icon icon="lucide:chevron-right" className="size-4 shrink-0 text-muted-foreground" />
					</button>
				</li>
			))}
		</ul>
	);
}

/** The top row of an open section: back to the list and its title. */
export function SectionBar({
	titulo: title,
	onVolver: onBack,
}: {
	titulo: string;
	onVolver: () => void;
}) {
	const { t } = useLang();
	return (
		<div className="flex items-center gap-1">
			<Button
				type="button"
				size="icon"
				variant="ghost"
				onClick={onBack}
				aria-label={t("Back to the list")}
			>
				<Icon icon="lucide:chevron-left" />
			</Button>
			<span className="min-w-0 flex-1 truncate text-sm font-semibold">{title}</span>
		</div>
	);
}
