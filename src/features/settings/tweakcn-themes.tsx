import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import type { CatalogTheme } from "@/bindings/CatalogTheme";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { useTheme } from "@/components/theme-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogCuerpo,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { isAppError } from "@/lib/errors";
import { DEFAULT_THEME } from "@/lib/initial-theme";
import { isInstalledTheme, useInstalledThemes } from "@/lib/installed-themes";
import { call } from "@/lib/ipc";
import { THEMES, type ThemeName } from "@/lib/themes";
import { cn } from "@/lib/utils";

/** La galería de la comunidad, dentro del diálogo (CSP: `frame-src` en `tauri.conf.json`). */
const GALLERY = "https://tweakcn.com/community";

/** Solo un texto que nombre tweakcn: una palabra suelta copiada sin querer no se busca. */
const isTweakcnLink = (text: string) => /tweakcn\.com\/\S/i.test(text);

/** El tema de fábrica cuando el elegido ya no está instalado (el verde de Tapete). */
const FACTORY_THEME: ThemeName = DEFAULT_THEME;

/**
 * Pide a Rust los temas instalados al arrancar y, si el elegido ya no está
 * (quitado o borrado a mano), vuelve al de fábrica. Va montado en `App`.
 */
export function SyncThemes() {
	const { theme, setTheme } = useTheme();
	const themes = useInstalledThemes((s) => s.temas);
	const load = useInstalledThemes((s) => s.cargar);
	useEffect(() => {
		void load();
	}, [load]);
	useEffect(() => {
		if (themes && isInstalledTheme(theme) && !themes.some((t) => t.id === theme)) {
			setTheme(FACTORY_THEME);
		}
	}, [themes, theme, setTheme]);
	return null;
}

/** Una muestra del tema con sus propias variables (sin aplicarlo a la app). */
function ThemeSwatch({ tema: themeEntry }: { tema: CatalogTheme }) {
	const { t } = useLang();
	const { resolvedMode } = useTheme();
	return (
		<>
			{/* Solo variables comprobadas por Rust (`temas.rs`), con su propio selector. */}
			<style>{themeEntry.css}</style>
			<div
				data-theme={`tw-${themeEntry.id}`}
				className={cn(
					"flex flex-col gap-2.5 rounded-xl border bg-background p-2.5 font-sans text-foreground",
					resolvedMode === "dark" && "dark",
				)}
			>
				<div className="flex flex-col gap-1 rounded-lg border bg-card p-2.5 text-card-foreground">
					<span className="text-sm font-semibold">{themeEntry.nombre}</span>
					<span className="text-xs text-muted-foreground">
						{themeEntry.letra
							? t("Letra: {letra}", { letra: themeEntry.letra })
							: t("Con las letras de la app")}
					</span>
				</div>
				<div className="flex flex-wrap items-center gap-2">
					<span className="rounded-md bg-primary px-2.5 py-1 text-xs text-primary-foreground">
						{t("Primario")}
					</span>
					<span className="rounded-md bg-secondary px-2.5 py-1 text-xs text-secondary-foreground">
						{t("Secundario")}
					</span>
					<span className="rounded-md bg-accent px-2.5 py-1 text-xs text-accent-foreground">
						{t("Acento")}
					</span>
					<span className="rounded-md bg-destructive px-2.5 py-1 text-xs text-white">
						{t("Peligro")}
					</span>
					<span className="rounded-md bg-muted px-2.5 py-1 text-xs text-muted-foreground">
						{t("Apagado")}
					</span>
				</div>
			</div>
		</>
	);
}

/**
 * **Más temas de tweakcn**: los del catálogo oficial que la app aún no trae y
 * cualquiera de la comunidad por su enlace. tweakcn no tiene un listado público
 * de la comunidad, así que su galería va dentro del diálogo, en un iframe: su
 * botón de compartir copia el enlace del tema (el iframe lleva
 * `clipboard-write`) y pegarlo en cualquier parte del diálogo lo muestra (el
 * iframe no dice qué tema está abierto: es de otro origen). Rust lo baja con
 * sus letras; aquí se ve, se instala y se usa.
 */
export function TweakcnThemes({
	abierto: isOpen,
	onCerrar: onClose,
}: {
	abierto: boolean;
	onCerrar: () => void;
}) {
	const { t, mensaje: message } = useLang();
	const { theme, setTheme } = useTheme();
	const installed = useInstalledThemes((s) => s.temas) ?? [];
	const install = useInstalledThemes((s) => s.instalar);
	const remove = useInstalledThemes((s) => s.quitar);
	const [link, setLink] = useState("");
	const [viewing, setViewing] = useState<CatalogTheme | null>(null);
	const [catalog, setCatalog] = useState<CatalogTheme[] | null>(null);
	const [busy, setBusy] = useState<"ver" | "instalar" | null>(null);

	useEffect(() => {
		if (!isOpen) return;
		setCatalog(null);
		call("themes_catalog", {})
			// Solo los que la app no trae de serie.
			.then((c) => setCatalog(c.filter((x) => !THEMES.some((s) => s.name === x.id))))
			.catch(() => setCatalog([]));
	}, [isOpen]);

	const showTheme = async (text: string = link) => {
		if (!text.trim()) return;
		setBusy("ver");
		try {
			setViewing(await call("theme_fetch", { id: text }));
		} catch (e) {
			if (isAppError(e) && e.params.motivo === "tema_enlace") {
				toast.error(t("Eso no es un enlace ni un id de un tema de tweakcn."));
			} else if (isAppError(e) && e.code === "NotFound") {
				toast.error(t("tweakcn no tiene ningún tema con ese enlace."));
			} else toast.error(message(e));
		} finally {
			setBusy(null);
		}
	};

	// Pegar un enlace de tweakcn en cualquier parte del diálogo (fuera del campo,
	// que lo hace en su `onPaste`) lo pone en el campo y lo enseña.
	const showThemeRef = useRef(showTheme);
	useEffect(() => {
		showThemeRef.current = showTheme;
	});
	useEffect(() => {
		if (!isOpen) return;
		const onPaste = (e: ClipboardEvent) => {
			if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return;
			const text = e.clipboardData?.getData("text").trim() ?? "";
			if (!isTweakcnLink(text)) return;
			e.preventDefault();
			setLink(text);
			void showThemeRef.current(text);
		};
		document.addEventListener("paste", onPaste);
		return () => document.removeEventListener("paste", onPaste);
	}, [isOpen]);

	const installAndUse = async (themeEntry: CatalogTheme) => {
		setBusy("instalar");
		try {
			const i = await install(themeEntry.id);
			setTheme(i.id as ThemeName);
			toast.success(t("Tema «{nombre}» instalado", { nombre: i.nombre }));
		} catch (e) {
			toast.error(message(e));
		} finally {
			setBusy(null);
		}
	};

	const removeTheme = async (id: string) => {
		try {
			if (theme === id) setTheme(FACTORY_THEME);
			await remove(id);
		} catch (e) {
			toast.error(message(e));
		}
	};

	const isInstalled = (themeEntry: CatalogTheme) =>
		installed.some((i) => i.id === `tw-${themeEntry.id}`);

	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && !busy && onClose()}>
			<AdaptiveDialog className="flex h-[88vh] flex-col sm:max-w-6xl" cambiosSinGuardar={false}>
				<DialogHeader>
					<DialogTitle>{t("Más temas de tweakcn")}</DialogTitle>
					<DialogDescription>
						{t(
							"Abre un tema en la galería de tweakcn, pulsa su botón de compartir y pega aquí el enlace: vale Ctrl+V en cualquier parte del diálogo. Se descarga con sus letras y queda en la lista de temas.",
						)}
					</DialogDescription>
				</DialogHeader>
				<div className="flex min-h-0 flex-1 flex-col gap-2.5 lg:flex-row">
					<iframe
						src={GALLERY}
						title={t("Galería de la comunidad de tweakcn")}
						allow="clipboard-write"
						referrerPolicy="no-referrer"
						className="h-[40dvh] w-full shrink-0 rounded-lg border bg-background lg:h-auto lg:min-h-0 lg:flex-1"
					/>
					<DialogCuerpo className="min-h-64 lg:w-[26rem] lg:flex-none">
						<div className="flex flex-col gap-2.5 p-1">
							<div className="flex flex-col gap-2 sm:flex-row">
								<Input
									value={link}
									onChange={(e) => setLink(e.target.value)}
									onPaste={(e) => {
										const text = e.clipboardData.getData("text").trim();
										if (!isTweakcnLink(text)) return;
										e.preventDefault();
										setLink(text);
										void showTheme(text);
									}}
									onKeyDown={(e) => e.key === "Enter" && void showTheme()}
									placeholder={t("Enlace o id del tema en tweakcn")}
									className="h-8 text-xs"
								/>
								<div className="flex gap-2">
									<Button
										size="sm"
										onClick={() => void showTheme()}
										disabled={!link.trim() || busy !== null}
									>
										{busy === "ver" ? (
											<Icon icon="lucide:loader-2" className="animate-spin" />
										) : (
											<Icon icon="lucide:eye" />
										)}
										{t("Ver")}
									</Button>
									<Button
										size="sm"
										variant="outline"
										onClick={() =>
											call("themes_open_community", {}).catch((e) => toast.error(message(e)))
										}
									>
										<Icon icon="lucide:external-link" />
										{t("Abrir la galería")}
									</Button>
								</div>
							</div>

							{viewing && (
								<div className="flex flex-col gap-2">
									<ThemeSwatch tema={viewing} />
									<div className="flex justify-end">
										<Button
											size="sm"
											onClick={() => installAndUse(viewing)}
											disabled={busy !== null}
										>
											{busy === "instalar" ? (
												<Icon icon="lucide:loader-2" className="animate-spin" />
											) : (
												<Icon icon="lucide:download" />
											)}
											{isInstalled(viewing) ? t("Volver a descargar y usar") : t("Instalar y usar")}
										</Button>
									</div>
								</div>
							)}

							{catalog && catalog.length > 0 && (
								<section className="flex flex-col gap-1.5">
									<h3 className="text-xs font-semibold">{t("Nuevos en el catálogo de tweakcn")}</h3>
									<div className="grid grid-cols-2 gap-2 p-1 sm:grid-cols-3">
										{catalog.map((c) => (
											<button
												key={c.id}
												type="button"
												onClick={() => setViewing(c)}
												className={cn(
													"soft-hover flex items-center gap-2 rounded-md border px-2.5 py-2 text-left",
													viewing?.id === c.id && "border-primary ring-1 ring-primary",
												)}
											>
												<span className="flex shrink-0">
													{c.oscuro.slice(0, 3).map((color) => (
														<span
															key={color}
															className="-ml-1 size-3.5 rounded-full border first:ml-0"
															style={{ background: color }}
														/>
													))}
												</span>
												<span className="truncate text-xs font-medium">{c.nombre}</span>
											</button>
										))}
									</div>
								</section>
							)}

							<section className="flex flex-col gap-1.5">
								<h3 className="text-xs font-semibold">{t("Instalados")}</h3>
								{installed.length === 0 ? (
									<p className="text-xs text-muted-foreground">{t("Aún no hay ninguno.")}</p>
								) : (
									<ul className="flex flex-col gap-1 p-1">
										{installed.map((i) => (
											<li
												key={i.id}
												className="flex items-center gap-2 rounded-md border px-2.5 py-1.5"
											>
												<span
													className="size-3.5 shrink-0 rounded-full border"
													style={{ background: i.muestra }}
												/>
												<span className="truncate text-xs font-medium">{i.nombre}</span>
												<span className="ml-auto flex items-center gap-1">
													{theme === i.id ? (
														<Icon icon="lucide:check" className="size-3.5 text-primary" />
													) : (
														<Button
															size="sm"
															variant="ghost"
															onClick={() => setTheme(i.id as ThemeName)}
														>
															{t("Usar")}
														</Button>
													)}
													<WithTooltip content={t("Quitar")}>
														<Button
															size="icon"
															variant="ghost"
															className="size-7"
															onClick={() => removeTheme(i.id)}
															aria-label={t("Quitar")}
														>
															<Icon icon="lucide:trash-2" />
														</Button>
													</WithTooltip>
												</span>
											</li>
										))}
									</ul>
								)}
							</section>
						</div>
					</DialogCuerpo>
				</div>
				<DialogFooter>
					<Button size="sm" variant="outline" onClick={onClose} disabled={busy !== null}>
						{t("Cerrar")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}
