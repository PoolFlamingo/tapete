import { useEffect, useState } from "react";
import { toast } from "sonner";
import type { Tag } from "@/bindings/Tag";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { IconPicker } from "@/components/icon-picker";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { cn } from "@/lib/utils";
import { normalize } from "./organize";
import { TAG_COLOR_IDS, TAG_COLORS, TagChip } from "./parts";
import { useLibrary } from "./store";

/** Which tag is being created or edited (and which decks get it on creation). */
export type TagEditing = { kind: "nueva"; to: string[] } | { kind: "editar"; tag: Tag };

/** The order in which colors are handed out to new tags (so they can be told apart). */
const COLOR_ROTATION = ["blue", "green", "red", "violet", "amber", "pink", "teal", "orange", "sky"];

/** The next unused color (so that new ones do not all come out the same). */
function freeColor(tags: Tag[]): string {
	const usedColors = new Set(tags.map((t) => t.color));
	return (
		COLOR_ROTATION.find((c) => !usedColors.has(c)) ??
		COLOR_ROTATION[tags.length % COLOR_ROTATION.length]
	);
}

export function TagDialog({
	editing,
	onClose,
}: {
	editing: TagEditing | null;
	onClose: () => void;
}) {
	const { t, message } = useLang();
	const tags = useLibrary((s) => s.tags);
	const [name, setName] = useState("");
	const [color, setColor] = useState("gray");
	const [icon, setIcon] = useState<string | null>(null);
	useEffect(() => {
		if (!editing) return;
		if (editing.kind === "editar") {
			setName(editing.tag.name);
			setColor(editing.tag.color);
			setIcon(editing.tag.icon);
		} else {
			setName("");
			setColor(freeColor(useLibrary.getState().tags));
			setIcon(null);
		}
	}, [editing]);
	const clean = name.trim();
	const duplicate = tags.find(
		(x) =>
			normalize(x.name) === normalize(clean) &&
			(editing?.kind !== "editar" || x.id !== editing.tag.id),
	);
	// Creating one that already exists means giving it to the decks: that is fine. Renaming to
	// another one is not.
	const blocked = !clean || (editing?.kind === "editar" && !!duplicate);
	const done = async () => {
		if (!editing || blocked) return;
		const b = useLibrary.getState();
		try {
			if (editing.kind === "editar") {
				await b.editTag(editing.tag.id, clean, color, icon);
			} else {
				const tag = await b.createTag(clean, color, icon);
				if (editing.to.length > 0) await b.tag(editing.to, [tag.id], []);
			}
			onClose();
		} catch (e) {
			toast.error(message(e));
		}
	};
	const view: Tag = { id: "", name: clean || t("Tag"), color, icon: icon };
	return (
		<Dialog open={editing !== null} onOpenChange={(o) => !o && onClose()}>
			<AdaptiveDialog className="sm:max-w-sm" unsavedChanges={false}>
				<DialogHeader>
					<DialogTitle>{editing?.kind === "editar" ? t("Edit tag") : t("New tag")}</DialogTitle>
					{editing?.kind === "nueva" && editing.to.length > 0 && (
						<DialogDescription>
							{editing.to.length === 1
								? t("It will be added to the selected deck.")
								: t("It will be added to the {n} selected decks.", { n: editing.to.length })}
						</DialogDescription>
					)}
				</DialogHeader>
				<div className="flex flex-col gap-2.5">
					<div className="flex gap-2.5">
						<IconPicker value={icon} onChange={setIcon} removable />
						<Input
							autoFocus
							value={name}
							maxLength={40}
							onChange={(e) => setName(e.target.value)}
							onKeyDown={(e) => e.key === "Enter" && void done()}
							placeholder={t("Commander, Spanish, To print…")}
							className="text-sm"
						/>
					</div>
					<div className="flex flex-wrap gap-1.5">
						{TAG_COLOR_IDS.map((c) => (
							<WithTooltip key={c} content={t(TAG_COLORS[c].name)}>
								<button
									type="button"
									onClick={() => setColor(c)}
									className={cn(
										"flex size-6 items-center justify-center rounded-full ring-offset-2 ring-offset-background [[data-tactil]_&]:size-9",
										TAG_COLORS[c].dot,
										color === c && "ring-2 ring-foreground/60",
									)}
									aria-label={t(TAG_COLORS[c].name)}
								>
									{color === c && (
										<Icon icon="lucide:check" className="size-3.5 text-white drop-shadow" />
									)}
								</button>
							</WithTooltip>
						))}
					</div>
					<div className="flex items-center gap-2 text-[11px] text-muted-foreground">
						{t("Preview:")} <TagChip tag={view} />
					</div>
					{duplicate && (
						<p className="text-[11px] text-amber-700 dark:text-amber-400">
							{editing?.kind === "editar"
								? t("There's already a tag “{n}”.", { n: duplicate.name })
								: t("“{n}” already exists: that one will be used.", { n: duplicate.name })}
						</p>
					)}
				</div>
				<DialogFooter>
					<Button size="sm" variant="outline" onClick={onClose}>
						{t("Cancel")}
					</Button>
					<Button size="sm" onClick={() => void done()} disabled={blocked}>
						{editing?.kind === "editar" ? t("Save") : t("Create")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}
