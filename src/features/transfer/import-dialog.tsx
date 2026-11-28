import { useEffect, useState } from "react";
import { toast } from "sonner";
import type { ReadPackage } from "@/bindings/ReadPackage";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogCuerpo,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { useLibrary } from "@/features/library/store";
import { call } from "@/lib/ipc";
import { lendDeck, openDeck, type ReturnDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";
import { useImageDownload } from "./images";
import {
	anythingLeft,
	type Choice,
	canRespond,
	errorText,
	initialChoices,
	replacedDecks,
	toDecisions,
} from "./logic";
import { DeckOffer } from "./offer";
import { ImagesProgressBar } from "./parts";
import { useTransferUi } from "./store";

/**
 * **Importar un `.pbdeck`** (el selector o «Abrir con…» desde otra app): enseña lo que trae y pregunta lo mismo que al
 * recibir de otro equipo —con proxies o solo las cartas originales, y si ya
 * tienes ese deck, reemplazarlo o guardar los dos—. Rust lo lee sin importar
 * (`package_read`) y lo importa con lo elegido (`package_import`).
 */
export function ImportDialog() {
	const d = useTransferUi((s) => (s.dialogo?.tipo === "importar" ? s.dialogo : null));
	const close = useTransferUi((s) => s.cerrar);
	return (
		<Dialog open={d !== null} onOpenChange={(o) => !o && close()}>
			{d && <Content key={d.ruta} ruta={d.ruta} onCerrar={close} />}
		</Dialog>
	);
}

function Content({ ruta: path, onCerrar: onClose }: { ruta: string; onCerrar: () => void }) {
	const { t, mensaje: message } = useLang();
	const [loadedPackage, setLoadedPackage] = useState<ReadPackage | null>(null);
	const [failure, setFailure] = useState<string | null>(null);
	const [chosen, setChosen] = useState<Choice[]>([]);
	const [importing, setImporting] = useState(false);
	const [done, setDone] = useState<{ id: string; nombre: string } | null>(null);
	const { avance: progressValue, fallidas: failedCount, pedir: fetchNow } = useImageDownload();

	useEffect(() => {
		let alive = true;
		call("package_read", { path: path })
			.then((p) => {
				if (!alive) return;
				setLoadedPackage(p);
				setChosen(initialChoices([{ deck: p.deck, conflicto: p.conflicto }]));
			})
			.catch((e) => alive && setFailure(errorText(e, t, message)));
		return () => {
			alive = false;
		};
	}, [path, t, message]);

	const offer = loadedPackage
		? [{ deck: loadedPackage.deck, conflicto: loadedPackage.conflicto }]
		: [];
	const ready = loadedPackage !== null && canRespond(offer, chosen) && anythingLeft(chosen);

	const importDeck = async () => {
		if (!loadedPackage) return;
		const [dec] = toDecisions(offer, chosen);
		if (!dec || dec.eleccion === "no") return;
		setImporting(true);
		// Si reemplaza el deck abierto: lo pendiente se guarda antes y, al
		// acabar, la pantalla lo vuelve a leer de Rust (sin pisarlo).
		const [replacedId] = replacedDecks(offer, chosen);
		let giveBack: ReturnDeck | null = null;
		try {
			if (replacedId) giveBack = await lendDeck(replacedId, { conservar: false });
			const r = await call("package_import", {
				path: path,
				choice: dec.eleccion,
				resolution: dec.resolucion,
			});
			await useLibrary.getState().refrescar();
			setDone({ id: r.deckId, nombre: r.nombre });
			if (r.faltanImagenes > 0) fetchNow([r.deckId]);
			else
				toast.success(t("«{nombre}» importado", { nombre: r.nombre }), {
					action: { label: t("Abrir"), onClick: () => void open(r.deckId) },
				});
		} catch (e) {
			toast.error(errorText(e, t, message));
		} finally {
			await giveBack?.();
			setImporting(false);
		}
	};
	const open = async (id: string) => {
		try {
			await openDeck(id);
			useUi.getState().setVista("deck");
			onClose();
		} catch (e) {
			toast.error(message(e));
		}
	};

	return (
		<AdaptiveDialog className="text-xs sm:max-w-lg" cambiosSinGuardar={false}>
			<DialogHeader>
				<DialogTitle>{t("Importar un deck")}</DialogTitle>
				<DialogDescription className="text-xs">
					{t("Elige qué quieres guardar de este fichero.")}
				</DialogDescription>
			</DialogHeader>
			<DialogCuerpo>
				{failure ? (
					<p className="p-1 text-destructive">{failure}</p>
				) : !loadedPackage ? (
					<div className="flex items-center justify-center gap-2 p-6 text-muted-foreground">
						<Icon icon="lucide:loader-2" className="size-4 animate-spin" />
						{t("Leyendo el fichero…")}
					</div>
				) : done ? (
					<div className="flex flex-col gap-2 p-1">
						<p className="font-medium">{t("«{nombre}» importado", { nombre: done.nombre })}</p>
						<ImagesProgressBar avance={progressValue} fallidas={failedCount} />
					</div>
				) : (
					<DeckOffer
						oferta={offer}
						elegidos={chosen}
						onCambio={(i, e) => setChosen((v) => v.map((x, j) => (j === i ? e : x)))}
					/>
				)}
			</DialogCuerpo>
			<DialogFooter>
				<Button size="sm" variant="outline" onClick={onClose}>
					{done || failure ? t("Cerrar") : t("Cancelar")}
				</Button>
				{done ? (
					<Button size="sm" onClick={() => void open(done.id)} disabled={progressValue !== null}>
						{t("Abrir")}
					</Button>
				) : (
					<Button size="sm" onClick={() => void importDeck()} disabled={!ready || importing}>
						{importing && <Icon icon="lucide:loader-2" className="animate-spin" />}
						{t("Importar")}
					</Button>
				)}
			</DialogFooter>
		</AdaptiveDialog>
	);
}
