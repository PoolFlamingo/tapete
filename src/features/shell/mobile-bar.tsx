import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { MenuRow, MenuSheet } from "@/components/menu-sheet";
import { FriendsDot, FriendsRow } from "@/features/friends/friends-button";
import { cn } from "@/lib/utils";
import { useUi, type View } from "@/stores/ui-store";
import { UpdateButton, UpdateDot, useSettingsNotice } from "./auto-update";

/** Las pantallas que tienen pestaña propia abajo, en este orden. */
export const MOBILE_TABS: { vista: View; icono: string; texto: string }[] = [
	{ vista: "deck", icono: "lucide:layers", texto: markForTranslation("Deck") },
	{ vista: "disenar", icono: "lucide:brush", texto: markForTranslation("Diseñar") },
	{ vista: "biblioteca", icono: "lucide:book-open", texto: markForTranslation("Biblioteca") },
	{ vista: "buscar", icono: "lucide:search", texto: markForTranslation("Buscar") },
	{ vista: "mesa", icono: "game-icons:crossed-swords", texto: markForTranslation("Jugar") },
];

/**
 * **La barra de pestañas de abajo (móvil).** Deck, Diseñar, Biblioteca, Buscar, Jugar y
 * «Más». Respeta la zona segura de abajo con `env(safe-area-inset-bottom)`
 * (el `#root` ya la lleva como relleno en táctil; por eso aquí no se repite)
 * y se esconde mientras el teclado está abierto (`data-teclado` en `<html>`,
 * `lib/teclado.ts`): quita sitio justo cuando más falta hace.
 *
 * `lado` (el teléfono en horizontal): un carril a la izquierda en vez de una
 * barra abajo. De lado solo hay unos 360 dp de alto y cada fila apilada se nota.
 */
export function MobileBottomBar({
	vista: view,
	onCambiar: onSelect,
	onMas: onMore,
	masAbierto: moreOpen,
	lado: side = false,
}: {
	vista: View;
	onCambiar: (v: View) => void;
	onMas: () => void;
	masAbierto: boolean;
	lado?: boolean;
}) {
	const { t } = useLang();
	const updateNotice = useSettingsNotice();
	return (
		<nav
			aria-label={t("Pantallas")}
			data-tutorial="pestanas"
			className={cn(
				"flex shrink-0 bg-background [[data-teclado]_&]:hidden",
				side ? "order-first w-16 flex-col border-r" : "border-t",
			)}
		>
			{MOBILE_TABS.map((p) => {
				const active = view === p.vista && !moreOpen;
				return (
					<button
						key={p.vista}
						type="button"
						aria-current={active ? "page" : undefined}
						onClick={() => onSelect(p.vista)}
						className={cn(
							"flex min-w-0 flex-1 flex-col items-center justify-center gap-0.5 px-1 text-[11px] font-medium",
							side ? "min-h-0" : "min-h-14",
							active ? "text-primary" : "text-muted-foreground",
						)}
					>
						<Icon icon={p.icono} className="size-5" />
						<span className="max-w-full truncate">{t(p.texto)}</span>
					</button>
				);
			})}
			<button
				type="button"
				aria-haspopup="dialog"
				aria-expanded={moreOpen}
				onClick={onMore}
				data-tutorial="ajustes"
				className={cn(
					"relative flex min-w-0 flex-1 flex-col items-center justify-center gap-0.5 px-1 text-[11px] font-medium",
					side ? "min-h-0" : "min-h-14",
					moreOpen ? "text-primary" : "text-muted-foreground",
				)}
				aria-label={updateNotice ? `${t("Más")}: ${updateNotice}` : t("Más")}
			>
				<span className="relative">
					<Icon icon="lucide:menu" className="size-5" />
					<UpdateDot />
					<FriendsDot />
				</span>
				<span className="max-w-full truncate">{t("Más")}</span>
			</button>
		</nav>
	);
}

/**
 * **El «Más» del móvil**: una hoja con Ajustes, el tutorial de la pantalla en
 * que se está y la actualización (si hay una bajada, su botón de reiniciar).
 */
export function MoreSheet({
	abierta: isOpen,
	onCerrar: onClose,
	onAjustes: onSettings,
	vista: view,
}: {
	abierta: boolean;
	onCerrar: () => void;
	onAjustes: () => void;
	vista: View;
}) {
	const { t } = useLang();
	const notice = useSettingsNotice();
	return (
		<MenuSheet abierta={isOpen} onCerrar={onClose} titulo={t("Más")} sinRelleno>
			<MenuRow
				icono="lucide:settings"
				texto={t("Ajustes")}
				onClick={onSettings}
				marca={<UpdateDot />}
			/>
			<FriendsRow />
			<MenuRow
				icono="lucide:circle-help"
				texto={t("Tutorial de esta pantalla")}
				onClick={() => useUi.getState().abrirTutorial(view)}
			/>
			{notice && <p className="px-4 py-2 text-xs text-muted-foreground">{notice}</p>}
			<div className="flex px-4 py-2 empty:hidden">
				<UpdateButton />
			</div>
		</MenuSheet>
	);
}

/** Las tres pestañas dentro de Deck en el móvil. */
export type DeckSubtab = "lista" | "hojas" | "exportar";

const SUBTABS: { id: DeckSubtab; texto: string; icono: string }[] = [
	{ id: "lista", texto: markForTranslation("Lista"), icono: "lucide:list" },
	{ id: "hojas", texto: markForTranslation("Hojas"), icono: "lucide:files" },
	{ id: "exportar", texto: markForTranslation("Exportar"), icono: "lucide:printer" },
];

/** Lista, Hojas y Exportar, bajo la barra de arriba, en la pantalla Deck del móvil. */
export function DeckTabs({
	valor: value,
	onCambiar: onSelect,
	enCabecera: inHeader = false,
}: {
	valor: DeckSubtab;
	onCambiar: (v: DeckSubtab) => void;
	/** De lado: dentro de la cabecera, en vez de en una fila más. */
	enCabecera?: boolean;
}) {
	const { t } = useLang();
	return (
		<div
			role="tablist"
			aria-label={t("Deck")}
			className={cn(
				"flex shrink-0 bg-background",
				inHeader ? "h-full [&>button]:px-3" : "border-b",
			)}
		>
			{SUBTABS.map((p) => (
				<button
					key={p.id}
					type="button"
					role="tab"
					aria-selected={value === p.id}
					onClick={() => onSelect(p.id)}
					className={cn(
						"flex min-h-11 flex-1 items-center justify-center gap-1.5 border-b-2 text-xs font-medium",
						value === p.id
							? "border-primary text-primary"
							: "border-transparent text-muted-foreground",
					)}
				>
					<Icon icon={p.icono} className="size-4" />
					{t(p.texto)}
				</button>
			))}
		</div>
	);
}
