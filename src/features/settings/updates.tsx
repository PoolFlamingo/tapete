import { useEffect, useId } from "react";
import { toast } from "sonner";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Progress } from "@/components/ui/progress";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Switch } from "@/components/ui/switch";
import { call } from "@/lib/ipc";
import { useUi } from "@/stores/ui-store";
import { useUpdate } from "@/stores/update-store";

/**
 * **Actualizaciones**: buscar a mano, bajar, ver las notas e instalar, y el
 * interruptor de hacerlo solo (`useActualizacionAutomatica`).
 */
export function Updates() {
	const { t, mensaje: message } = useLang();
	const id = useId();
	const automatic = useUi((s) => s.actualizarSola);
	const {
		soportada: supported,
		actual: current,
		paso: step,
		info,
		progreso: progress,
		error,
		instalaElSistema: systemInstalls,
	} = useUpdate();

	useEffect(() => {
		void useUpdate.getState().iniciar();
	}, []);

	const searchRef = async () => {
		const a = useUpdate.getState();
		const next = await a.buscar();
		// Con «solo» encendido se baja ya, como al arrancar.
		if (next && useUi.getState().actualizarSola) await a.bajar();
	};
	const install = () => {
		toast.dismiss("actualizacion");
		useUpdate
			.getState()
			.instalar()
			.catch((e) => toast.error(message(e)));
	};

	const busy = step === "buscando" || step === "bajando" || step === "instalando";
	return (
		<div className="flex flex-col gap-2 rounded-lg border p-2.5">
			<div className="flex items-center justify-between gap-2.5">
				<span className="flex items-center gap-2 text-xs font-medium">
					<Icon icon="lucide:refresh-cw" className="size-3.5" />
					{t("Updates")}
				</span>
				{supported && (
					<Button size="xs" variant="outline" onClick={searchRef} disabled={busy}>
						{step === "buscando" ? (
							<Icon icon="lucide:loader-2" className="animate-spin" />
						) : (
							<Icon icon="lucide:refresh-cw" />
						)}
						{t("Check now")}
					</Button>
				)}
			</div>
			{supported === false ? (
				<p className="text-xs text-muted-foreground">
					{t(
						"Only in the installed app: this copy doesn't come from an installer (for example, in development).",
					)}
				</p>
			) : (
				<>
					<div className="flex items-center justify-between gap-2.5">
						<label htmlFor={id} className="text-xs text-muted-foreground">
							{systemInstalls
								? t(
										"Check for new versions when the app opens and download them quietly. Android will ask you to confirm each installation.",
									)
								: t(
										"Check for new versions when the app opens and download them quietly. They install when you restart.",
									)}
						</label>
						<Switch
							id={id}
							checked={automatic}
							onCheckedChange={(v) => useUi.getState().setPreferencia("actualizarSola", v)}
						/>
					</div>
					<UpdateStatus />
					{step === "disponible" && info && (
						<Button
							size="xs"
							variant="outline"
							className="self-start"
							onClick={() => void useUpdate.getState().bajar()}
						>
							<Icon icon="lucide:download" />
							{t("Download {version}", { version: info.version })}
						</Button>
					)}
					{(step === "lista" || step === "instalando") && info && (
						<Button
							size="xs"
							className="self-start"
							onClick={install}
							disabled={step === "instalando"}
						>
							{step === "instalando" ? (
								<Icon icon="lucide:loader-2" className="animate-spin" />
							) : (
								<Icon icon="lucide:arrow-up-circle" />
							)}
							{systemInstalls ? t("Install") : t("Restart and update")}
						</Button>
					)}
					{progress !== null && step === "bajando" && (
						<div className="flex items-center gap-2 text-[11px] text-muted-foreground">
							<Progress value={progress} className="h-1.5 flex-1" />
							<span>{`${progress} %`}</span>
						</div>
					)}
					{error !== null && <p className="text-[11px] text-destructive">{message(error)}</p>}
					{error !== null && !isInstallPermission(error) && (
						<Button
							size="xs"
							variant="outline"
							className="self-start"
							onClick={() => void call("update_open_release", {})}
						>
							<Icon icon="lucide:external-link" />
							{t("Download from GitHub")}
						</Button>
					)}
					{info?.notas && step !== "al-dia" && (
						<ScrollArea className="rounded-md border" viewportClassName="max-h-40">
							<p className="p-2.5 font-mono text-[11px] break-words whitespace-pre-wrap text-muted-foreground">
								{info.notas}
							</p>
						</ScrollArea>
					)}
				</>
			)}
			{current && step === "al-dia" && (
				<p className="text-[11px] text-muted-foreground">
					{t("You have the latest version ({version}).", { version: current })}
				</p>
			)}
		</div>
	);
}

/** Android ha mandado a la persona a su ajuste de «instalar apps desconocidas»: no es un fallo. */
function isInstallPermission(e: unknown): boolean {
	const x = e as { code?: string; params?: { motivo?: string } } | null;
	return x?.code === "Unsupported" && x.params?.motivo === "instalar_permiso";
}

/** Una línea con lo que está pasando. */
function UpdateStatus() {
	const { t } = useLang();
	const step = useUpdate((s) => s.paso);
	const info = useUpdate((s) => s.info);
	const bySystem = useUpdate((s) => s.instalaElSistema);
	if (!info) return null;
	const text =
		step === "disponible"
			? t("A new version is available: {version}.", { version: info.version })
			: step === "bajando"
				? t("Downloading {version}…", { version: info.version })
				: step === "lista"
					? bySystem
						? t("{version} is ready. Android will ask you to confirm the installation.", {
								version: info.version,
							})
						: info.pidePermiso
							? t("{version} is ready. When you restart, your system will ask for your password.", {
									version: info.version,
								})
							: t("{version} is ready. It installs when you restart.", { version: info.version })
					: step === "instalando"
						? t("Installing {version}…", { version: info.version })
						: null;
	return text && <p className="text-xs font-medium">{text}</p>;
}

/**
 * En la cabecera de Ajustes, a mano, mientras haya una versión bajada:
 * reiniciar la app con ella.
 */
export function RestartToUpdate() {
	const { t, mensaje: message } = useLang();
	const step = useUpdate((s) => s.paso);
	const info = useUpdate((s) => s.info);
	const bySystem = useUpdate((s) => s.instalaElSistema);
	if ((step !== "lista" && step !== "instalando") || !info) return null;
	return (
		<Button
			size="xs"
			onClick={() => {
				toast.dismiss("actualizacion");
				useUpdate
					.getState()
					.instalar()
					.catch((e) => toast.error(message(e)));
			}}
			disabled={step === "instalando"}
		>
			{step === "instalando" ? (
				<Icon icon="lucide:loader-2" className="animate-spin" />
			) : (
				<Icon icon="lucide:arrow-up-circle" />
			)}
			{bySystem
				? t("Install {version}", { version: info.version })
				: t("Restart and update to {version}", { version: info.version })}
		</Button>
	);
}
