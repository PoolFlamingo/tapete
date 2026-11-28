import { useCallback, useEffect, useState } from "react";
import { toast } from "sonner";
import type { Offset } from "@/bindings/Offset";
import type { Preset } from "@/bindings/Preset";
import type { PresetKind } from "@/bindings/PresetKind";
import type { PrintSettings } from "@/bindings/PrintSettings";
import { ConfirmDialog } from "@/components/confirm";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import {
	Select,
	SelectContent,
	SelectItem,
	SelectTrigger,
	SelectValue,
} from "@/components/ui/select";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { call } from "@/lib/ipc";
import { useDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";

/**
 * Guardar y cargar presets con nombre (Fase 7): los desplazamientos de fila
 * de cada impresora (frente y reverso) o los ajustes de impresión enteros.
 * Viven en la biblioteca local, no en el deck: sirven para todos.
 */
function Presets({
	kind,
	actual: current,
	aplicar: apply,
}: {
	kind: PresetKind;
	actual: () => string;
	aplicar: (json: string) => void;
}) {
	const { t, mensaje: message } = useLang();
	const [list, setList] = useState<Preset[]>([]);
	const [picked, setPicked] = useState<string>("");
	const [name, setName] = useState("");
	const [confirmDelete, setConfirmDelete] = useState(false);
	const [isOpen, setIsOpen] = useState(false);

	const refresh = useCallback(() => {
		call("preset_list", { kind })
			.then(setList)
			.catch((e) => toast.error(message(e)));
	}, [kind, message]);
	useEffect(refresh, []);

	const load = (id: string) => {
		const p = list.find((x) => x.id === id);
		if (!p) return;
		setPicked(id);
		try {
			apply(p.json);
			useUi.getState().anunciar(t("Preset «{n}» cargado", { n: p.name }));
		} catch {
			toast.error(t("Ese preset está dañado"));
		}
	};

	const save = async () => {
		try {
			const p = await call("preset_save", { kind, name: name.trim(), json: current() });
			setPicked(p.id);
			setName("");
			setIsOpen(false);
			refresh();
			useUi.getState().anunciar(t("Preset «{n}» guardado", { n: p.name }));
		} catch (e) {
			toast.error(message(e));
		}
	};

	const deletion = async () => {
		try {
			await call("preset_delete", { id: picked });
			setPicked("");
			refresh();
		} catch (e) {
			toast.error(message(e));
		}
	};

	return (
		<div className="flex items-center gap-1.5">
			<Select value={picked} onValueChange={load}>
				<SelectTrigger
					size="sm"
					className="h-7 min-w-0 flex-1 text-xs [[data-tactil]_&]:h-11"
					disabled={list.length === 0}
				>
					<SelectValue placeholder={list.length ? t("Cargar preset…") : t("Sin presets")} />
				</SelectTrigger>
				<SelectContent>
					{list.map((p) => (
						<SelectItem key={p.id} value={p.id} className="text-xs">
							{p.name}
						</SelectItem>
					))}
				</SelectContent>
			</Select>
			<Popover open={isOpen} onOpenChange={setIsOpen}>
				<WithTooltip content={t("Guardar como preset")}>
					<PopoverTrigger asChild>
						<Button
							size="icon-sm"
							variant="outline"
							className="size-7"
							aria-label={t("Guardar como preset")}
						>
							<Icon icon="lucide:save" />
						</Button>
					</PopoverTrigger>
				</WithTooltip>
				<PopoverContent className="flex w-64 flex-col gap-2 p-2.5">
					<span className="text-xs font-medium">{t("Nombre del preset")}</span>
					<Input
						autoFocus
						value={name}
						onChange={(e) => setName(e.target.value)}
						onKeyDown={(e) => e.key === "Enter" && name.trim() && void save()}
						placeholder={t("p. ej. Brother HL-L2350")}
						className="h-7 text-xs [[data-tactil]_&]:h-11"
					/>
					<Button size="sm" disabled={!name.trim()} onClick={save}>
						{t("Guardar")}
					</Button>
				</PopoverContent>
			</Popover>
			<WithTooltip content={t("Borrar el preset elegido")}>
				<Button
					size="icon-sm"
					variant="ghost"
					className="size-7"
					disabled={!picked}
					onClick={() => setConfirmDelete(true)}
					aria-label={t("Borrar el preset elegido")}
				>
					<Icon icon="lucide:trash-2" />
				</Button>
			</WithTooltip>
			<ConfirmDialog
				abierto={confirmDelete}
				onCerrar={() => setConfirmDelete(false)}
				titulo={t("¿Borrar el preset «{n}»?", {
					n: list.find((x) => x.id === picked)?.name ?? "",
				})}
				accion={t("Borrar")}
				destructiva
				onConfirmar={() => void deletion()}
			/>
		</div>
	);
}

export function OffsetPresets({ kind }: { kind: "frontOffsets" | "backOffsets" }) {
	const face = kind === "frontOffsets" ? "front" : "back";
	return (
		<Presets
			kind={kind}
			actual={() => JSON.stringify(useDeck.getState().deck?.settings.rowOffsets[face] ?? [])}
			aplicar={(json) => {
				const rows = JSON.parse(json) as Offset[];
				if (!Array.isArray(rows)) throw new Error("preset");
				useDeck
					.getState()
					.setAjustes((s) => ({ ...s, rowOffsets: { ...s.rowOffsets, [face]: rows } }));
			}}
		/>
	);
}

export function PrintPresets() {
	return (
		<Presets
			kind="print"
			actual={() => JSON.stringify(useDeck.getState().deck?.settings ?? {})}
			aplicar={(json) => {
				const s = JSON.parse(json) as PrintSettings;
				if (typeof s !== "object" || !s || !("paper" in s)) throw new Error("preset");
				// El idioma de las cartas diseñadas es del deck, no de la impresión.
				const { designLang: _, ...rest } = s;
				useDeck.getState().setAjustes((current) => ({ ...current, ...rest }));
			}}
		/>
	);
}
