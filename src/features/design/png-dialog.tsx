import { useMemo, useRef, useState } from "react";
import { toast } from "sonner";
import type { DesignLang } from "@/bindings/DesignLang";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Flag } from "@/components/emoji";
import { Row } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
	Dialog,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { Progress } from "@/components/ui/progress";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { safeName } from "@/features/export/actions";
import { chooseImagesDestination } from "@/lib/dialogs";
import { call } from "@/lib/ipc";
import { runJob } from "@/lib/jobs";
import { LANGUAGES } from "@/lib/languages";
import { useCloseGuardState } from "@/lib/open-dialogs";
import { useIsMobile } from "@/lib/platform";
import { useDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";
import { completeLanguage, rebuildThumbnails } from "./renumber";

/**
 * **Exportar imágenes**: las cartas diseñadas como PNG, a la medida exacta
 * del corte y a 300, 600 o 900 PPP, cada idioma elegido en su carpeta
 * (`es/`, `fr/`…) de la carpeta elegida. Las copias de una carta salen una
 * vez. A un idioma que les falte a las cartas, antes se completa.
 */
export function PngDialog() {
	const isOpen = useUi((s) => s.dialogo?.tipo === "exportarPng");
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && useUi.getState().abrir(null)}>
			{isOpen && <Content />}
		</Dialog>
	);
}

function Content() {
	const { t, mensaje: message } = useLang();
	// En Android no hay carpetas que elegir: sale un ZIP.
	const mobile = useIsMobile();
	const cards = useDeck((s) => s.deck?.cards ?? []);
	const deckLang = useDeck((s) => s.deck?.settings.designLang ?? "es");
	const selection = useUi((s) => s.seleccion);
	const [scope, setScope] = useState<"todo" | "seleccion">(
		selection.length > 1 ? "seleccion" : "todo",
	);
	const [ppi, setPpi] = useState("600");
	const [languages, setLanguages] = useState<DesignLang[]>([deckLang]);
	const [progress, setProgress] = useState<{ hechas: number; total: number } | null>(null);
	const jobId = useRef<number | null>(null);

	const chosenCards = useMemo(() => {
		const sel = new Set(selection);
		return cards.filter((c) => c.design && (scope === "todo" || sel.has(c.id)));
	}, [cards, selection, scope]);

	const runExport = async () => {
		// En Android no hay selector de carpetas: sale un ZIP con las mismas
		// carpetas por idioma, que se guarda o se comparte.
		const folder = await chooseImagesDestination({
			titulo: t("Exportar imágenes"),
			nombre: safeName(useDeck.getState().deck?.name ?? "deck", "zip"),
		});
		if (!folder) return;
		// En el orden de la tabla, no en el de los clics.
		const langs = LANGUAGES.map((i) => i.codigo).filter((l) => languages.includes(l));
		setProgress({ hechas: 0, total: 0 });
		try {
			// Los idiomas que no son el español ni el inglés, antes completos.
			const ids = new Set(chosenCards.map((c) => c.id));
			const others = langs.filter((l) => l !== "es" && l !== "en");
			for (const l of others) await completeLanguage(l, t, message, ids);
			if (others.length > 0) await rebuildThumbnails();
			const readyCards = (useDeck.getState().deck?.cards ?? []).filter((c) => ids.has(c.id));
			const { jobId: id, fin: end } = await runJob(
				"designpng://progress",
				"designpng://done",
				() =>
					call("design_export_png", {
						cards: readyCards,
						folder: folder,
						cardSize: useDeck.getState().deck?.settings.cardSize ?? { widthMm: 63, heightMm: 88 },
						dpi: Number(ppi),
						langs,
					}),
				(p) => setProgress({ hechas: p.done, total: p.total }),
			);
			jobId.current = id;
			const final = await end;
			jobId.current = null;
			if (final.error) {
				if (final.error.code !== "Cancelled") toast.error(message(final.error));
				setProgress(null);
				return;
			}
			useUi.getState().anunciar(t("{n} imágenes exportadas", { n: final.files }));
			if (folder.startsWith("content://")) {
				toast.success(t("{n} imágenes exportadas", { n: final.files }), {
					action: {
						label: t("Compartir"),
						onClick: () => void call("file_share", { path: folder }),
					},
				});
			}
			if (useUi.getState().dialogo?.tipo === "exportarPng") useUi.getState().abrir(null);
		} catch (e) {
			toast.error(message(e));
			setProgress(null);
		}
	};

	const cancel = () => {
		if (jobId.current !== null) void call("job_cancel", { jobId: jobId.current });
	};

	const running = progress !== null;
	useCloseGuardState({ enCurso: running, sinGuardar: false });
	return (
		<AdaptiveDialog className="sm:max-w-md" ocupado={running} alInterrumpir={cancel}>
			<DialogHeader>
				<DialogTitle>{t("Exportar imágenes")}</DialogTitle>
				<DialogDescription className="text-xs">
					{t(
						"Cada carta diseñada como PNG, a la medida exacta del corte. Cada idioma va a su carpeta («es», «fr»…) dentro de la que elijas, con el nombre «número - nombre».",
					)}
				</DialogDescription>
			</DialogHeader>
			<div className="flex flex-col gap-2.5">
				{selection.length > 1 && (
					<ToggleGroup
						type="single"
						size="sm"
						value={scope}
						onValueChange={(v) => (v === "todo" || v === "seleccion") && setScope(v)}
						disabled={running}
					>
						<ToggleGroupItem value="todo" className="px-3 text-xs">
							{t("Todo el deck")}
						</ToggleGroupItem>
						<ToggleGroupItem value="seleccion" className="px-3 text-xs">
							{t("Solo las seleccionadas")}
						</ToggleGroupItem>
					</ToggleGroup>
				)}
				<Row etiqueta={t("Calidad")}>
					<ToggleGroup type="single" size="sm" value={ppi} onValueChange={(v) => v && setPpi(v)}>
						{["300", "600", "900"].map((v) => (
							<ToggleGroupItem key={v} value={v} className="px-2.5 text-xs">
								{v}
							</ToggleGroupItem>
						))}
					</ToggleGroup>
				</Row>
				<div className="flex flex-col gap-1.5">
					<span className="text-xs font-medium">{t("Idiomas")}</span>
					<div className="grid grid-cols-3 gap-1 p-1">
						{LANGUAGES.map((i) => (
							<label
								key={i.codigo}
								className="flex min-w-0 items-center gap-1.5 text-xs"
								lang={i.locale}
							>
								<Checkbox
									checked={languages.includes(i.codigo)}
									disabled={running}
									onCheckedChange={(v) =>
										setLanguages((ls) =>
											v === true ? [...ls, i.codigo] : ls.filter((l) => l !== i.codigo),
										)
									}
								/>
								<Flag pais={i.pais} alt="" />
								<span className="truncate">{i.nativo}</span>
							</label>
						))}
					</div>
				</div>
				<p className="text-xs text-muted-foreground">
					{chosenCards.length === 0
						? t("No hay cartas diseñadas.")
						: t("{n} cartas diseñadas", { n: chosenCards.length })}
				</p>
				{progress && <Progress value={(progress.hechas * 100) / Math.max(1, progress.total)} />}
			</div>
			<DialogFooter>
				{running ? (
					<Button size="sm" variant="outline" onClick={cancel}>
						{t("Cancelar")}
					</Button>
				) : (
					<Button
						size="sm"
						onClick={runExport}
						disabled={chosenCards.length === 0 || languages.length === 0}
					>
						<Icon icon="lucide:folder-open" />
						{mobile ? t("Elegir dónde guardar el ZIP y exportar") : t("Elegir carpeta y exportar")}
					</Button>
				)}
			</DialogFooter>
		</AdaptiveDialog>
	);
}
