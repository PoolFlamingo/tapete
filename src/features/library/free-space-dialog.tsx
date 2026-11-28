import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import type { OptimizableDeck } from "@/bindings/OptimizableDeck";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { ConfirmDialog } from "@/components/confirm";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
	Dialog,
	DialogCuerpo,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { Progress } from "@/components/ui/progress";
import { ScrollArea } from "@/components/ui/scroll-area";
import { megabytes } from "@/features/export/actions";
import { call } from "@/lib/ipc";
import { runJob } from "@/lib/jobs";
import { useCloseGuardState } from "@/lib/open-dialogs";
import { lendDeck, type ReturnDeck, useDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";
import { useLibrary } from "./store";

/**
 * **Liberar espacio**: borrar las imágenes que no usa nadie y optimizar las de
 * los decks (Rust: `optimizar.rs`), que sustituye los originales de este equipo
 * y no se puede deshacer: se eligen los decks y se confirma.
 */
export function FreeSpaceDialog({
	abierto: isOpen,
	onCerrar: onClose,
}: {
	abierto: boolean;
	onCerrar: () => void;
}) {
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && onClose()}>
			{isOpen && <Content onCerrar={onClose} />}
		</Dialog>
	);
}

function Content({ onCerrar: onClose }: { onCerrar: () => void }) {
	const { t, mensaje: message } = useLang();
	const inDesign = useUi((s) => s.vista === "disenar");
	const [decks, setDecks] = useState<OptimizableDeck[] | null>(null);
	const [ids, setIds] = useState<string[]>([]);
	const [freeable, setFreeable] = useState(0);
	const [deleting, setDeleting] = useState(false);
	const [confirm, setConfirm] = useState(false);
	const [progressValue, setProgressValue] = useState<number | null>(null);
	const job = useRef<number | null>(null);
	const isRunning = progressValue !== null;
	useCloseGuardState({ enCurso: isRunning, sinGuardar: false });

	const reload = () =>
		call("optimize_decks", {})
			.then((l) => {
				setDecks(l);
				setIds(l.map((d) => d.id));
			})
			.catch((e) => {
				setDecks([]);
				toast.error(message(e));
			});
	// Solo al abrir.
	useEffect(() => {
		void reload();
	}, []);

	useEffect(() => {
		let alive = true;
		if (ids.length === 0) {
			setFreeable(0);
			return;
		}
		call("optimize_estimate", { ids })
			.then((e) => alive && setFreeable(e.libera))
			.catch(() => {});
		return () => {
			alive = false;
		};
	}, [ids]);

	const deleteUnused = async () => {
		setDeleting(true);
		try {
			const r = await call("blob_gc", {});
			toast.success(
				r.removed > 0
					? t("{n} imágenes sin usar borradas ({mb})", {
							n: r.removed,
							mb: megabytes(r.freedBytes),
						})
					: t("No había imágenes sin usar (se guardan 24 h por si acaso)."),
			);
		} catch (e) {
			toast.error(message(e));
		} finally {
			setDeleting(false);
		}
	};

	const optimize = async () => {
		setProgressValue(0);
		// Si está el deck abierto, Rust lo reescribe: lo pendiente se guarda antes
		// y se vuelve a cargar sin historial (deshacer apuntaría a los originales).
		const isOpen = useDeck.getState().deck?.id;
		let giveBack: ReturnDeck | null = null;
		try {
			if (isOpen && ids.includes(isOpen)) {
				giveBack = await lendDeck(isOpen, { conservar: false });
			}
			const j = await runJob(
				"optimizar://progress",
				"optimizar://done",
				() => call("optimize_start", { ids }),
				(p) => setProgressValue(p.total > 0 ? Math.round((p.hechas / p.total) * 100) : 0),
			);
			job.current = j.jobId;
			const finished = await j.fin;
			if (finished.error) toast.error(message(finished.error));
			else if (finished.cancelado) toast.info(t("Optimización cancelada: no ha cambiado nada."));
			else
				toast.success(
					t("Imágenes optimizadas: {mb} liberados", { mb: megabytes(finished.libera) }),
				);
		} catch (e) {
			toast.error(message(e));
		} finally {
			job.current = null;
			await giveBack?.();
			setProgressValue(null);
			void useLibrary.getState().refrescar();
			void reload();
		}
	};

	const toggle = (id: string) =>
		setIds((v) => (v.includes(id) ? v.filter((x) => x !== id) : [...v, id]));

	return (
		<AdaptiveDialog className="text-xs sm:max-w-lg" cambiosSinGuardar={false} ocupado={isRunning}>
			<DialogHeader>
				<DialogTitle>{t("Liberar espacio")}</DialogTitle>
				<DialogDescription className="text-xs">
					{t("Lo que ocupan las imágenes de tu biblioteca en este equipo.")}
				</DialogDescription>
			</DialogHeader>
			<DialogCuerpo>
				<div className="flex flex-col gap-3 p-1">
					<div className="flex flex-wrap items-center justify-between gap-2.5 rounded-lg border p-2.5">
						<span className="text-muted-foreground">
							{t("Imágenes que ya no usa ningún deck.")}
						</span>
						<Button
							size="xs"
							variant="outline"
							disabled={deleting || isRunning}
							onClick={() => void deleteUnused()}
						>
							<Icon icon="lucide:trash-2" />
							{t("Borrar")}
						</Button>
					</div>

					<div className="flex flex-col gap-2 rounded-lg border p-2.5">
						<span className="font-medium">{t("Optimizar las imágenes de los decks")}</span>
						<p className="text-muted-foreground">
							{t(
								"Pasa los PNG sin transparencia a JPEG con las mismas medidas: ocupan mucho menos y al imprimir no se nota.",
							)}
						</p>
						{decks === null ? (
							<Icon icon="lucide:loader-2" className="size-4 animate-spin text-muted-foreground" />
						) : decks.length === 0 ? (
							<p className="text-muted-foreground">
								{t("Las imágenes de tus decks ya están optimizadas.")}
							</p>
						) : (
							<>
								<ScrollArea className="rounded-lg border" viewportClassName="max-h-44">
									<ul className="flex flex-col gap-0.5 p-1">
										{decks.map((d) => (
											<li key={d.id}>
												<label className="flex min-h-7 cursor-pointer items-center gap-2 rounded-md px-1.5 py-1 hover:bg-accent">
													<Checkbox
														checked={ids.includes(d.id)}
														disabled={isRunning}
														onCheckedChange={() => toggle(d.id)}
													/>
													<span className="min-w-0 flex-1 truncate">{d.nombre}</span>
													<span className="shrink-0 text-muted-foreground">
														{t("≈ {mb} menos", { mb: megabytes(d.ahorro) })}
													</span>
												</label>
											</li>
										))}
									</ul>
								</ScrollArea>
								<div className="flex items-start gap-1.5 rounded-lg border border-amber-500/40 bg-amber-500/10 p-2">
									<Icon
										icon="lucide:triangle-alert"
										className="mt-0.5 size-3.5 shrink-0 text-amber-500"
									/>
									<span>
										{t(
											"No se puede deshacer: las imágenes originales se borran de este equipo. Si quieres conservarlas, guarda antes el deck en «Calidad original» desde «Compartir».",
										)}
									</span>
								</div>
								{inDesign && (
									<p className="text-amber-500">
										{t("Sal de «Diseñar» para optimizar las imágenes.")}
									</p>
								)}
								{isRunning ? (
									<div className="flex items-center gap-2">
										<Progress value={progressValue} className="min-w-0 flex-1" />
										<Button
											size="xs"
											variant="outline"
											disabled={job.current === null}
											onClick={() => {
												if (job.current !== null) void call("job_cancel", { jobId: job.current });
											}}
										>
											{t("Cancelar")}
										</Button>
									</div>
								) : (
									<div className="flex flex-wrap items-center justify-between gap-2.5">
										<span className="text-muted-foreground">
											{t("Se liberarán unos {mb}", { mb: megabytes(freeable) })}
										</span>
										<Button
											size="xs"
											disabled={ids.length === 0 || inDesign}
											onClick={() => setConfirm(true)}
										>
											<Icon icon="lucide:minimize-2" />
											{t("Optimizar")}
										</Button>
									</div>
								)}
							</>
						)}
					</div>
				</div>
			</DialogCuerpo>
			<DialogFooter>
				<Button size="sm" variant="outline" onClick={onClose} disabled={isRunning}>
					{t("Cerrar")}
				</Button>
			</DialogFooter>
			<ConfirmDialog
				abierto={confirm}
				onCerrar={() => setConfirm(false)}
				titulo={t("¿Optimizar las imágenes?")}
				descripcion={t(
					"Se comprimirán las imágenes de los decks elegidos y se borrarán las originales de este equipo. No se puede deshacer.",
				)}
				accion={t("Optimizar y borrar los originales")}
				destructiva
				onConfirmar={() => void optimize()}
			/>
		</AdaptiveDialog>
	);
}
