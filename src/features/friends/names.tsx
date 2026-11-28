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

/** Lo más largo de un nombre (Rust corta igual: `MAX_ALIAS`, `MAX_APODO`). */
const MAX_NAME = 32;

/** Lo más larga que puede ser una nota (Rust corta igual: `MAX_NOTA`). */
const MAX_NOTE = 500;

/**
 * **Nombre y nota de un amigo**, solo para mí (`friends_personal`): el nombre con el que lo veo y
 * una nota, como la de los amigos del LoL. Él no los ve y el servidor no los sabe. Vacío quita
 * cada uno (sin nombre vuelve a salir el suyo).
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
					<DialogTitle>{t("Nombre y nota")}</DialogTitle>
					<DialogDescription>
						{t("Solo lo ves tú, en este equipo. {apodo} sigue viendo el suyo.", {
							apodo: friend.apodo,
						})}
					</DialogDescription>
				</DialogHeader>
				<div className="flex flex-col gap-2.5 text-xs">
					<label className="flex flex-col gap-1">
						<span className="font-medium">{t("Nombre")}</span>
						<Input
							value={name}
							maxLength={MAX_NAME}
							placeholder={friend.apodo}
							autoComplete="off"
							onChange={(e) => setName(e.target.value)}
						/>
					</label>
					<label className="flex flex-col gap-1">
						<span className="font-medium">{t("Nota")}</span>
						<textarea
							value={note}
							maxLength={MAX_NOTE}
							placeholder={t("Lo que quieras recordar: de qué le conoces, qué decks juega…")}
							onChange={(e) => setNote(e.target.value)}
							className="min-h-20 rounded-md border bg-transparent p-2 text-xs select-text"
						/>
					</label>
				</div>
				<DialogFooter>
					<Button size="sm" variant="outline" onClick={onClose}>
						{t("Cancelar")}
					</Button>
					<Button size="sm" onClick={() => void save()}>
						{t("Guardar")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

/**
 * **Mi nombre**: con el que me ven mis amigos y los equipos cerca al pasar decks (el mismo,
 * `transfer_name`). Vacío vuelve al del sistema. Al cambiarlo, el servidor se lo cuenta a mis
 * amigos al momento.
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
			<span className="font-medium">{t("Tu nombre")}</span>
			{editing === null ? (
				<div className="flex items-center gap-1.5">
					<span className="min-w-0 flex-1 truncate text-sm">{name ?? "…"}</span>
					<WithTooltip content={t("Cambiar tu nombre")}>
						<Button
							size="icon-sm"
							variant="outline"
							aria-label={t("Cambiar tu nombre")}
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
						aria-label={t("Tu nombre")}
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
						{t("Guardar")}
					</Button>
					<Button size="sm" variant="outline" onClick={() => setEditing(null)}>
						{t("Cancelar")}
					</Button>
				</div>
			)}
			<span className="text-muted-foreground">
				{t("Así te ven tus amigos y los equipos cerca al pasar decks. Vacío: el del dispositivo.")}
			</span>
		</section>
	);
}
