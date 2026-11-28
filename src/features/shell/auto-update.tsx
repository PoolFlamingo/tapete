import { useEffect, useRef } from "react";
import { toast } from "sonner";
import type { UpdateInfo } from "@/bindings/UpdateInfo";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { call } from "@/lib/ipc";
import { cn } from "@/lib/utils";
import { useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { useUpdate } from "@/stores/update-store";

/** La primera búsqueda espera a que la app haya arrancado del todo. */
const FIRST_CHECK_MS = 8_000;
const CHECK_EVERY_MS = 6 * 60 * 60 * 1000;

/**
 * Si está encendido en Ajustes (lo está de fábrica): busca una versión nueva
 * al arrancar y cada 6 horas y la baja sin molestar (los avisos, en
 * `useAvisosActualizacion`). Sin red o sin release no dice nada.
 */
export function useAutoUpdate() {
	const lang = useLang();
	const texts = useRef(lang);
	texts.current = lang;
	const active = useUi((s) => s.actualizarSola);

	useEffect(() => {
		if (!active) return;
		let alive = true;
		const checkUpdates = async () => {
			const a = useUpdate.getState();
			if (!(await a.iniciar()) || !alive) return;
			const info = await a.buscar();
			if (!info || !alive) return;
			// Los avisos los pone `useAvisosActualizacion`.
			await useUpdate.getState().bajar();
		};
		const firstId = setTimeout(checkUpdates, FIRST_CHECK_MS);
		const timer = setInterval(checkUpdates, CHECK_EVERY_MS);
		return () => {
			alive = false;
			clearTimeout(firstId);
			clearInterval(timer);
		};
	}, [active]);
}

/**
 * Los avisos de la actualización, se baje sola o desde Ajustes: uno mientras
 * se descarga (con el porcentaje) que pasa a «lista, reiniciar» al terminar,
 * y otro si la descarga falla. Va montado una vez en `App`.
 */
export function useUpdateNotices() {
	const lang = useLang();
	const texts = useRef(lang);
	texts.current = lang;
	useEffect(() => {
		let notified: string | null = null;
		return useUpdate.subscribe((s, before) => {
			const { t, mensaje: message } = texts.current;
			const info = s.info;
			if (!info) return;
			if (s.paso === "bajando" && (before.paso !== "bajando" || s.progreso !== before.progreso)) {
				toast.loading(t("Downloading Tapete {version}…", { version: info.version }), {
					id: NOTICE_ID,
					description: s.progreso !== null ? `${s.progreso} %` : undefined,
				});
			} else if (s.paso === "lista" && before.paso === "bajando" && notified !== info.version) {
				notified = info.version;
				notify(info, s.instalaElSistema, texts.current);
			} else if (s.paso === "disponible" && before.paso === "bajando") {
				toast.error(t("The update couldn't be downloaded."), {
					id: NOTICE_ID,
					description: s.error ? message(s.error) : undefined,
					action: {
						label: t("Download from GitHub"),
						onClick: () => void call("update_open_release", {}),
					},
				});
			}
			if (s.alSalirDeLaMesa && !before.alSalirDeLaMesa) {
				toast.info(t("It will be installed when you leave the table."), { id: NOTICE_ID });
			}
		});
	}, []);
	// Pedida la instalación con la mesa abierta: al salir de ella, se hace.
	useEffect(
		() =>
			useTable.subscribe((s, before) => {
				const a = useUpdate.getState();
				if (before.activa && !s.activa && a.alSalirDeLaMesa) {
					a.instalar().catch((e) => toast.error(texts.current.mensaje(e)));
				}
			}),
		[],
	);
}

const NOTICE_ID = "actualizacion";

function notify(
	info: UpdateInfo,
	systemInstalls: boolean,
	{ t, mensaje: message }: ReturnType<typeof useLang>,
) {
	toast.success(t("Tapete {version} is ready", { version: info.version }), {
		id: NOTICE_ID,
		duration: Number.POSITIVE_INFINITY,
		description: systemInstalls
			? t("Android will ask you to confirm the installation.")
			: info.pidePermiso
				? t("It installs when you restart; your system will ask for your password.")
				: t("It installs when you restart the app."),
		action: {
			label: systemInstalls ? t("Install") : t("Restart"),
			onClick: () => {
				useUpdate
					.getState()
					.instalar()
					.catch((e) => toast.error(message(e)));
			},
		},
	});
}

/** En la barra superior, mientras haya una versión bajada sin instalar. */
export function UpdateButton() {
	const { t, mensaje: message } = useLang();
	const step = useUpdate((s) => s.paso);
	const info = useUpdate((s) => s.info);
	const waiting = useUpdate((s) => s.alSalirDeLaMesa);
	const bySystem = useUpdate((s) => s.instalaElSistema);
	if ((step !== "lista" && step !== "instalando") || !info) return null;
	const install = () => {
		toast.dismiss(NOTICE_ID);
		useUpdate
			.getState()
			.instalar()
			.catch((e) => toast.error(message(e)));
	};
	return (
		<WithTooltip
			content={
				waiting
					? t("It will be installed when you leave the table.")
					: bySystem
						? t("Opens the Android installer with the new version.")
						: info.pidePermiso
							? t("Restarts the app with the new version. Your system will ask for your password.")
							: t("Restarts the app with the new version.")
			}
		>
			<Button
				size="sm"
				variant="outline"
				onClick={install}
				disabled={step === "instalando" || waiting}
			>
				{step === "instalando" ? (
					<Icon icon="lucide:loader-2" className="size-4 animate-spin" />
				) : (
					<Icon icon="lucide:arrow-up-circle" className="size-4 text-primary" />
				)}
				{t("Update to {version}", { version: info.version })}
			</Button>
		</WithTooltip>
	);
}

/**
 * El puntito sobre el botón de Ajustes: ámbar y latiendo mientras se baja una
 * versión nueva; del color de la app cuando está lista para instalarse.
 */
export function UpdateDot() {
	const step = useUpdate((s) => s.paso);
	if (step !== "bajando" && step !== "lista" && step !== "instalando") return null;
	return (
		<span
			aria-hidden
			className={cn(
				"absolute top-1 right-1 size-2 rounded-full ring-2 ring-background",
				step === "bajando" ? "animate-pulse bg-amber-500" : "bg-primary",
			)}
		/>
	);
}

/** Lo que dice el botón de Ajustes mientras hay una actualización en marcha. */
export function useSettingsNotice(): string | null {
	const { t } = useLang();
	const step = useUpdate((s) => s.paso);
	const info = useUpdate((s) => s.info);
	const bySystem = useUpdate((s) => s.instalaElSistema);
	if (!info) return null;
	if (step === "bajando") return t("Downloading {version}…", { version: info.version });
	if (step === "lista" || step === "instalando")
		return bySystem
			? t("{version} is ready: install it from Settings.", { version: info.version })
			: t("{version} is ready: restart from Settings.", { version: info.version });
	return null;
}
