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
	onNewTag: () => void;
	onEditTag: (t: Tag) => void;
	onRemoveTag: (t: Tag) => void;
};

/**
 * The left column: all, favorites and each tag with how many decks it has. Pressing filters; with
 * Ctrl several tags are selected.
 *
 * On mobile it does not take up a side: it is a sheet that slides up from the bottom with the
 * “Tags” button in the toolbar (`mobile-sidebar.ts`).
 */
export function Sidebar(actions: Actions) {
	const { size } = useFormFactor();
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
	const isOpen = useMobileSidebar((s) => s.isOpen);
	const update = useMobileSidebar((s) => s.set);
	return (
		<MenuSheet isOpen={isOpen} onClose={() => update(false)} title={t("Tags")} noFill>
			<SidebarContent {...actions} onPick={() => update(false)} />
		</MenuSheet>
	);
}

/**
 * What goes inside the column (or the sheet). `alElegir`: closes the sheet on pressing a standalone
 * entry.
 */
function SidebarContent({
	onNewTag,
	onEditTag,
	onRemoveTag: onDeleteTag,
	onPick,
}: Actions & { onPick?: () => void }) {
	const { t } = useLang();
	const { touch } = useFormFactor();
	const decks = useLibrary((s) => s.decks) ?? [];
	const tags = useLibrary((s) => s.tags);
	const { filters: f, setFilters: updateFilters } = useFilters();
	const n = countDecks(decks);
	const none = !f.favorites && !f.untagged && f.tags.length === 0;
	const pickTag = (id: string, e: React.MouseEvent) => {
		// With a finger there is no Ctrl: tapping adds or removes, and the sheet stays open.
		const multiple = e.ctrlKey || e.metaKey || touch;
		const already = f.tags.includes(id);
		updateFilters({
			untagged: false,
			tags: multiple
				? already
					? f.tags.filter((x) => x !== id)
					: [...f.tags, id]
				: already && f.tags.length === 1
					? []
					: [id],
		});
	};
	const body = (
		<div className="flex flex-col gap-0.5 p-2">
			<SidebarEntry
				isActive={none}
				icon={<Icon icon="lucide:layers" className="size-3.5" />}
				text={t("All decks")}
				count={decks.length}
				onClick={() => {
					updateFilters({ favorites: false, untagged: false, tags: [] });
					onPick?.();
				}}
			/>
			<SidebarEntry
				isActive={f.favorites}
				icon={<Icon icon="lucide:star" className="size-3.5" />}
				text={t("Favourites")}
				count={n.favorites}
				onClick={() => {
					updateFilters({ favorites: !f.favorites });
					onPick?.();
				}}
			/>

			<div className="mt-3 flex items-center gap-1 px-2 pb-1">
				<span className="flex-1 text-[10px] font-semibold tracking-widest text-muted-foreground uppercase">
					{t("Tags")}
				</span>
				<WithTooltip content={t("New tag")}>
					<Button size="icon-xs" variant="ghost" onClick={onNewTag} aria-label={t("New tag")}>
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
					{t("Create tags to sort your decks by format, language, status…")}
				</button>
			) : (
				tags.map((tag) => (
					<TagRow
						key={tag.id}
						tag={tag}
						isActive={f.tags.includes(tag.id)}
						count={n.byTag.get(tag.id) ?? 0}
						onClick={(e) => pickTag(tag.id, e)}
						onEdit={() => onEditTag(tag)}
						onRemove={() => onDeleteTag(tag)}
					/>
				))
			)}
			{tags.length > 0 && (
				<SidebarEntry
					isActive={f.untagged}
					icon={<Icon icon="lucide:tag" className="size-3.5 opacity-50" />}
					text={t("Untagged")}
					count={n.untagged}
					onClick={() => {
						updateFilters({ untagged: !f.untagged, tags: [] });
						onPick?.();
					}}
				/>
			)}
			{f.tags.length > 1 && (
				<div className="mt-2 flex flex-col gap-1.5 rounded-lg border bg-card p-2">
					<span className="text-[10px] text-muted-foreground">
						{t("With {n} tags selected, show decks that have:", {
							n: f.tags.length,
						})}
					</span>
					<ToggleGroup
						type="single"
						size="sm"
						variant="outline"
						value={f.allTags ? "todas" : "alguna"}
						onValueChange={(v) => v && updateFilters({ allTags: v === "todas" })}
						className="w-full"
					>
						<ToggleGroupItem value="alguna" className="flex-1 text-[11px]">
							{t("Any")}
						</ToggleGroupItem>
						<ToggleGroupItem value="todas" className="flex-1 text-[11px]">
							{t("All")}
						</ToggleGroupItem>
					</ToggleGroup>
				</div>
			)}
			{tags.length > 0 && f.tags.length <= 1 && (
				<p className="px-2 pt-2 text-[10px] leading-snug text-muted-foreground">
					{touch ? t("Tap several to combine them.") : t("Ctrl + click to pick several.")}
				</p>
			)}
		</div>
	);
	// In the mobile sheet the scrolling is already the sheet's (`MenuSheet`).
	return onPick ? body : <ScrollArea className="min-h-0 flex-1">{body}</ScrollArea>;
}

function SidebarEntry({
	isActive: active,
	icon,
	text,
	count,
	onClick,
}: {
	isActive: boolean;
	icon: ReactNode;
	text: string;
	count: number;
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
	isActive: active,
	count,
	onClick,
	onEdit,
	onRemove,
}: {
	tag: Tag;
	isActive: boolean;
	count: number;
	onClick: (e: React.MouseEvent) => void;
	onEdit: () => void;
	onRemove: () => void;
}) {
	const { t } = useLang();
	const edit = useLibrary((s) => s.editTag);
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
				<TagDot color={tag.color} icon={tag.icon} className="mx-[3px]" />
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
						aria-label={t("More actions")}
					>
						<Icon icon="lucide:more-horizontal" />
					</Button>
				</DropdownMenuTrigger>
				<DropdownMenuContent align="start" className="text-xs">
					<DropdownMenuItem onSelect={onEdit}>
						<Icon icon="lucide:pencil" />
						{t("Rename")}
					</DropdownMenuItem>
					<DropdownMenuSub>
						<DropdownMenuSubTrigger>
							<Icon icon="lucide:palette" />
							{t("Colour")}
						</DropdownMenuSubTrigger>
						<DropdownMenuSubContent className="text-xs">
							{TAG_COLOR_IDS.map((c) => (
								<DropdownMenuItem key={c} onSelect={() => void edit(tag.id, tag.name, c)}>
									<TagDot color={c} className="mx-1" />
									{t(TAG_COLORS[c].name)}
								</DropdownMenuItem>
							))}
						</DropdownMenuSubContent>
					</DropdownMenuSub>
					<DropdownMenuSeparator />
					<DropdownMenuItem variant="destructive" onSelect={onRemove}>
						<Icon icon="lucide:trash-2" />
						{t("Delete tag")}
					</DropdownMenuItem>
				</DropdownMenuContent>
			</DropdownMenu>
		</div>
	);
}
