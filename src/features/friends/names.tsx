import { useEffect, useState } from "react";
import type { FriendView } from "@/bindings/FriendView";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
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
import { call } from "@/lib/ipc";
import { useFriends } from "@/stores/friends-store";

/** The longest a name can be (Rust cuts the same: `MAX_ALIAS`, `MAX_NICKNAME`). */
const MAX_NAME = 32;

/** The longest a note can be (Rust cuts the same: `MAX_NOTE_LENGTH`). */
const MAX_NOTE = 500;

/**
 * **A friend's name and note**, only for me (`friends_personal`): the name I see them with and a
 * note, like the ones for LoL friends. They do not see them and the server does not know them.
 * Empty removes each one (without a name, theirs shows again).
 */
export function NameAndNote({
	amigo: friend,
	abierto: isOpen,
	onCerrar: onClose,
	onError,
}: {
	amigo: FriendView;
	abierto: boolean;
	onCerrar: () => void;
	onError: (e: unknown) => void;
}) {
	const { t } = useLang();
	const [name, setName] = useState("");
	const [note, setNote] = useState("");
	useEffect(() => {
		if (!isOpen) return;
		setName(friend.alias ?? "");
		setNote(friend.nota ?? "");
	}, [isOpen, friend.alias, friend.nota]);
	const save = async () => {
		try {
			useFriends
				.getState()
				.poner(await call("friends_personal", { key: friend.clave, alias: name, note: note }));
			onClose();
		} catch (e) {
			onError(e);
		}
	};
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && onClose()}>
			<AdaptiveDialog compacto className="sm:max-w-sm">
				<DialogHeader>
					<DialogTitle>{t("Name and note")}</DialogTitle>
					<DialogDescription>
						{t("Only you see this, on this device. {apodo} still sees their own name.", {
							apodo: friend.apodo,
						})}
					</DialogDescription>
				</DialogHeader>
				<div className="flex flex-col gap-2.5 text-xs">
					<label className="flex flex-col gap-1">
						<span className="font-medium">{t("Name")}</span>
						<Input
							value={name}
							maxLength={MAX_NAME}
							placeholder={friend.apodo}
							autoComplete="off"
							onChange={(e) => setName(e.target.value)}
						/>
					</label>
					<label className="flex flex-col gap-1">
						<span className="font-medium">{t("Note")}</span>
						<textarea
							value={note}
							maxLength={MAX_NOTE}
							placeholder={t(
								"Anything you want to remember: how you know them, what decks they play…",
							)}
							onChange={(e) => setNote(e.target.value)}
							className="min-h-20 rounded-md border bg-transparent p-2 text-xs select-text"
						/>
					</label>
				</div>
				<DialogFooter>
					<Button size="sm" variant="outline" onClick={onClose}>
						{t("Cancel")}
					</Button>
					<Button size="sm" onClick={() => void save()}>
						{t("Save")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

/**
 * **My name**: what my friends and nearby devices see me as when transferring decks (the same one,
 * `transfer_name`). Empty goes back to the system one. When it changes, the server tells my friends
 * at once.
 */
export function YourName({ onError }: { onError: (e: unknown) => void }) {
	const { t } = useLang();
	const [name, setName] = useState<string | null>(null);
	const [editing, setEditing] = useState<string | null>(null);
	useEffect(() => {
		void call("transfer_name")
			.then(setName)
			.catch(() => {});
	}, []);
	const save = async () => {
		if (editing === null) return;
		try {
			setName(await call("transfer_name_set", { name: editing.trim() }));
			setEditing(null);
		} catch (e) {
			onError(e);
		}
	};
	return (
		<section className="flex flex-col gap-1.5 rounded-lg border p-2.5">
			<span className="font-medium">{t("Your name")}</span>
			{editing === null ? (
				<div className="flex items-center gap-1.5">
					<span className="min-w-0 flex-1 truncate text-sm">{name ?? "…"}</span>
					<WithTooltip content={t("Change your name")}>
						<Button
							size="icon-sm"
							variant="outline"
							aria-label={t("Change your name")}
							disabled={name === null}
							onClick={() => setEditing(name ?? "")}
						>
							<Icon icon="lucide:pencil" className="size-4" />
						</Button>
					</WithTooltip>
				</div>
			) : (
				<div className="flex gap-1.5">
					<Input
						value={editing}
						maxLength={MAX_NAME}
						aria-label={t("Your name")}
						autoComplete="off"
						autoFocus
						onChange={(e) => setEditing(e.target.value)}
						onKeyDown={(e) => {
							if (e.key === "Enter") void save();
							if (e.key === "Escape") {
								e.stopPropagation();
								setEditing(null);
							}
						}}
					/>
					<Button size="sm" onClick={() => void save()}>
						{t("Save")}
					</Button>
					<Button size="sm" variant="outline" onClick={() => setEditing(null)}>
						{t("Cancel")}
					</Button>
				</div>
			)}
			<span className="text-muted-foreground">
				{t(
					"This is how your friends and nearby devices see you when passing decks. Empty: the device's name.",
				)}
			</span>
		</section>
	);
}
