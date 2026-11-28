import { type ReactNode, useState } from "react";
import type { Tag } from "@/bindings/Tag";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { MenuSheet } from "@/components/menu-sheet";
import { Button } from "@/components/ui/button";
import {
	DropdownMenu,
	DropdownMenuContent,
	DropdownMenuItem,
	DropdownMenuSeparator,
	DropdownMenuSub,
	DropdownMenuSubContent,
	DropdownMenuSubTrigger,
	DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { ScrollArea } from "@/components/ui/scroll-area";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { useFormFactor } from "@/lib/form-factor";
import { cn } from "@/lib/utils";
import { useMobileSidebar } from "./mobile-sidebar";
import { countDecks } from "./organize";
import { TAG_COLOR_IDS, TAG_COLORS, TagDot } from "./parts";
import { useAnchor, useFilters } from "./preferences";
import { useLibrary } from "./store";

type Actions = {
	onNuevaEtiqueta: () => void;
	onEditarEtiqueta: (t: Tag) => void;
	onBorrarEtiqueta: (t: Tag) => void;
};

/**
 * La columna de la izquierda: todos, favoritos y cada etiqueta con cuántos
 * decks tiene. Pulsar filtra; con Ctrl se eligen varias etiquetas.
 *
 * En el móvil no ocupa un lado: es una hoja que sale de abajo con el botón
 * «Etiquetas» de la barra de herramientas (`lateral-movil.ts`).
 */
export function Sidebar(actions: Actions) {
	const { tamano: size } = useFormFactor();
	const anchor = useAnchor("lateral");
	if (size === "movil") return <SidebarSheet {...actions} />;
	return (
		<aside
			className="flex h-full w-56 shrink-0 flex-col border-r bg-sidebar/40"
			data-tutorial={anchor}
		>
			<SidebarContent {...actions} />
		</aside>
	);
}

function SidebarSheet(actions: Actions) {
	const { t } = useLang();
	const isOpen = useMobileSidebar((s) => s.abierto);
	const update = useMobileSidebar((s) => s.poner);
	return (
		<MenuSheet abierta={isOpen} onCerrar={() => update(false)} titulo={t("Etiquetas")} sinRelleno>
			<SidebarContent {...actions} alElegir={() => update(false)} />
		</MenuSheet>
	);
}

/** Lo que va dentro de la columna (o de la hoja). `alElegir`: cierra la hoja al pulsar una entrada suelta. */
function SidebarContent({
	onNuevaEtiqueta: onNewTag,
	onEditarEtiqueta: onEditTag,
	onBorrarEtiqueta: onDeleteTag,
	alElegir: onPick,
}: Actions & { alElegir?: () => void }) {
	const { t } = useLang();
	const { tactil: touch } = useFormFactor();
	const decks = useLibrary((s) => s.decks) ?? [];
	const tags = useLibrary((s) => s.etiquetas);
	const { filtros: f, ponerFiltros: updateFilters } = useFilters();
	const n = countDecks(decks);
	const none = !f.favoritos && !f.sinEtiqueta && f.etiquetas.length === 0;
	const pickTag = (id: string, e: React.MouseEvent) => {
		// Con el dedo no hay Ctrl: tocar suma o quita, y la hoja sigue abierta.
		const multiple = e.ctrlKey || e.metaKey || touch;
		const already = f.etiquetas.includes(id);
		updateFilters({
			sinEtiqueta: false,
			etiquetas: multiple
				? already
					? f.etiquetas.filter((x) => x !== id)
					: [...f.etiquetas, id]
				: already && f.etiquetas.length === 1
					? []
					: [id],
		});
	};
	const body = (
		<div className="flex flex-col gap-0.5 p-2">
			<SidebarEntry
				activa={none}
				icono={<Icon icon="lucide:layers" className="size-3.5" />}
				texto={t("Todos los decks")}
				cuenta={decks.length}
				onClick={() => {
					updateFilters({ favoritos: false, sinEtiqueta: false, etiquetas: [] });
					onPick?.();
				}}
			/>
			<SidebarEntry
				activa={f.favoritos}
				icono={<Icon icon="lucide:star" className="size-3.5" />}
				texto={t("Favoritos")}
				cuenta={n.favoritos}
				onClick={() => {
					updateFilters({ favoritos: !f.favoritos });
					onPick?.();
				}}
			/>

			<div className="mt-3 flex items-center gap-1 px-2 pb-1">
				<span className="flex-1 text-[10px] font-semibold tracking-widest text-muted-foreground uppercase">
					{t("Etiquetas")}
				</span>
				<WithTooltip content={t("Nueva etiqueta")}>
					<Button
						size="icon-xs"
						variant="ghost"
						onClick={onNewTag}
						aria-label={t("Nueva etiqueta")}
					>
						<Icon icon="lucide:plus" />
					</Button>
				</WithTooltip>
			</div>
			{tags.length === 0 ? (
				<button
					type="button"
					onClick={onNewTag}
					className="mx-1 flex flex-col items-center gap-1.5 rounded-lg border border-dashed p-3 text-center text-[11px] text-muted-foreground hover:bg-accent/50"
				>
					<Icon icon="lucide:tags" className="size-4" />
					{t("Crea etiquetas para ordenar tus decks por formato, idioma, estado…")}
				</button>
			) : (
				tags.map((tag) => (
					<TagRow
						key={tag.id}
						tag={tag}
						activa={f.etiquetas.includes(tag.id)}
						cuenta={n.porEtiqueta.get(tag.id) ?? 0}
						onClick={(e) => pickTag(tag.id, e)}
						onEditar={() => onEditTag(tag)}
						onBorrar={() => onDeleteTag(tag)}
					/>
				))
			)}
			{tags.length > 0 && (
				<SidebarEntry
					activa={f.sinEtiqueta}
					icono={<Icon icon="lucide:tag" className="size-3.5 opacity-50" />}
					texto={t("Sin etiqueta")}
					cuenta={n.sinEtiqueta}
					onClick={() => {
						updateFilters({ sinEtiqueta: !f.sinEtiqueta, etiquetas: [] });
						onPick?.();
					}}
				/>
			)}
			{f.etiquetas.length > 1 && (
				<div className="mt-2 flex flex-col gap-1.5 rounded-lg border bg-card p-2">
					<span className="text-[10px] text-muted-foreground">
						{t("Con {n} etiquetas elegidas, enseñar los que tengan:", {
							n: f.etiquetas.length,
						})}
					</span>
					<ToggleGroup
						type="single"
						size="sm"
						variant="outline"
						value={f.todasLasEtiquetas ? "todas" : "alguna"}
						onValueChange={(v) => v && updateFilters({ todasLasEtiquetas: v === "todas" })}
						className="w-full"
					>
						<ToggleGroupItem value="alguna" className="flex-1 text-[11px]">
							{t("Alguna")}
						</ToggleGroupItem>
						<ToggleGroupItem value="todas" className="flex-1 text-[11px]">
							{t("Todas")}
						</ToggleGroupItem>
					</ToggleGroup>
				</div>
			)}
			{tags.length > 0 && f.etiquetas.length <= 1 && (
				<p className="px-2 pt-2 text-[10px] leading-snug text-muted-foreground">
					{touch ? t("Toca varias para combinarlas.") : t("Ctrl + clic para elegir varias.")}
				</p>
			)}
		</div>
	);
	// En la hoja del móvil el scroll ya es el de la hoja (`HojaMenu`).
	return onPick ? body : <ScrollArea className="min-h-0 flex-1">{body}</ScrollArea>;
}

function SidebarEntry({
	activa: active,
	icono: icon,
	texto: text,
	cuenta: count,
	onClick,
}: {
	activa: boolean;
	icono: ReactNode;
	texto: string;
	cuenta: number;
	onClick: () => void;
}) {
	return (
		<button
			type="button"
			onClick={onClick}
			className={cn(
				"flex items-center gap-2 rounded-md px-2 py-1.5 text-left text-xs hover:bg-accent [[data-tactil]_&]:min-h-11",
				active && "bg-accent font-medium text-accent-foreground",
			)}
		>
			<span className="text-muted-foreground">{icon}</span>
			<span className="min-w-0 flex-1 truncate">{text}</span>
			<span className="font-mono text-[10px] text-muted-foreground tabular-nums">{count}</span>
		</button>
	);
}

function TagRow({
	tag,
	activa: active,
	cuenta: count,
	onClick,
	onEditar: onEdit,
	onBorrar: onRemove,
}: {
	tag: Tag;
	activa: boolean;
	cuenta: number;
	onClick: (e: React.MouseEvent) => void;
	onEditar: () => void;
	onBorrar: () => void;
}) {
	const { t } = useLang();
	const edit = useLibrary((s) => s.editarEtiqueta);
	const [menu, setMenu] = useState(false);
	return (
		<div
			className={cn(
				"group flex items-center rounded-md text-xs hover:bg-accent",
				active && "bg-accent font-medium text-accent-foreground",
			)}
		>
			<button
				type="button"
				onClick={onClick}
				className="flex min-w-0 flex-1 items-center gap-2 py-1.5 pl-2 text-left [[data-tactil]_&]:min-h-11"
			>
				<TagDot color={tag.color} icono={tag.icon} className="mx-[3px]" />
				<span className="min-w-0 flex-1 truncate">{tag.name}</span>
			</button>
			<span
				className={cn(
					"px-1 font-mono text-[10px] text-muted-foreground tabular-nums group-hover:hidden [[data-tactil]_&]:block",
					menu && "hidden",
				)}
			>
				{count}
			</span>
			<DropdownMenu onOpenChange={setMenu}>
				<DropdownMenuTrigger asChild>
					<Button
						size="icon-xs"
						variant="ghost"
						className="mr-0.5 hidden group-hover:inline-flex data-[state=open]:inline-flex [[data-tactil]_&]:inline-flex"
						aria-label={t("Más acciones")}
					>
						<Icon icon="lucide:more-horizontal" />
					</Button>
				</DropdownMenuTrigger>
				<DropdownMenuContent align="start" className="text-xs">
					<DropdownMenuItem onSelect={onEdit}>
						<Icon icon="lucide:pencil" />
						{t("Renombrar")}
					</DropdownMenuItem>
					<DropdownMenuSub>
						<DropdownMenuSubTrigger>
							<Icon icon="lucide:palette" />
							{t("Color")}
						</DropdownMenuSubTrigger>
						<DropdownMenuSubContent className="text-xs">
							{TAG_COLOR_IDS.map((c) => (
								<DropdownMenuItem key={c} onSelect={() => void edit(tag.id, tag.name, c)}>
									<TagDot color={c} className="mx-1" />
									{t(TAG_COLORS[c].nombre)}
								</DropdownMenuItem>
							))}
						</DropdownMenuSubContent>
					</DropdownMenuSub>
					<DropdownMenuSeparator />
					<DropdownMenuItem variant="destructive" onSelect={onRemove}>
						<Icon icon="lucide:trash-2" />
						{t("Eliminar etiqueta")}
					</DropdownMenuItem>
				</DropdownMenuContent>
			</DropdownMenu>
		</div>
	);
}
