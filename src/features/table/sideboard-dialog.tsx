import { useEffect, useMemo, useState } from "react";
import { toast } from "sonner";
import type { PlayerId } from "@/bindings/PlayerId";
import type { SideboardView } from "@/bindings/SideboardView";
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
import { ScrollArea } from "@/components/ui/scroll-area";
import { call } from "@/lib/ipc";
import { cn } from "@/lib/utils";
import { useNet } from "@/stores/net-store";
import { useTable } from "@/stores/table-store";
import {
	adjust,
	type CardGroup,
	group,
	hasSideboardChange,
	idsFor,
	isValidSideboarding,
	type NameCounts,
	NO_SIDEBOARDING,
	type PlayerSideboarding,
	total,
	useMatch,
} from "./matches";

type SideboardData = { id: PlayerId; mazo: CardGroup[]; banquillo: CardGroup[] };

const grouped = (b: SideboardView, id: PlayerId): SideboardData => ({
	id,
	mazo: group(b.mazo),
	banquillo: group(b.banquillo),
});

/**
 * **El banquillo entre dos partidas** de un encuentro: cada jugador cambia
 * cartas del mazo por cartas de su banquillo (siempre las mismas que salen
 * que entran) y, al empezar la siguiente partida, Rust monta los mazos
 * nuevos. En una partida local se cambia el de cada uno; en red cada uno
 * cambia solo el suyo (el invitado se lo manda al anfitrión, que tiene los
 * mazos de todos) y la siguiente partida la empieza el anfitrión.
 */
export function SideboardDialog({ onCerrar: onClose }: { onCerrar: () => void }) {
	const { t, mensaje: errorMessage } = useLang();
	const currentMatch = useMatch();
	const everyone = useTable((s) => s.asientos);
	const me = useTable((s) => s.yo);
	const players = useTable((s) => s.jugadores);
	const netRole = useNet((s) => s.papel);
	// En red, cada uno solo toca su mazo.
	const seats = useMemo(
		() => (netRole !== null && me !== null ? [me] : everyone),
		[netRole, me, everyone],
	);
	const isGuest = netRole === "jugador";
	const [data, setData] = useState<SideboardData[]>([]);
	const [changes, setChanges] = useState<Record<number, PlayerSideboarding>>({});
	const [current, setCurrent] = useState<PlayerId>(seats[0] ?? 0);
	const [starting, setStarting] = useState(false);

	useEffect(() => {
		let alive = true;
		Promise.all(seats.map(async (id) => grouped(await call("table_sideboard", { player: id }), id)))
			.then((d) => alive && setData(d))
			.catch((e) => {
				if (alive) toast.error(errorMessage(e));
			});
		return () => {
			alive = false;
		};
	}, [seats, errorMessage]);

	const from = data.find((d) => d.id === current);
	const change = changes[current] ?? NO_SIDEBOARDING;
	const allValid = useMemo(() => Object.values(changes).every(isValidSideboarding), [changes]);
	const played = currentMatch?.estado?.jugadas ?? 0;
	const next = played + 1;

	const changeCount = (side: "sale" | "entra", name: string, delta: number, max: number) =>
		setChanges((c) => {
			const previous = c[current] ?? NO_SIDEBOARDING;
			return {
				...c,
				[current]: { ...previous, [side]: adjust(previous[side], name, delta, max) },
			};
		});

	const start = async () => {
		setStarting(true);
		try {
			for (const d of data) {
				const c = changes[d.id];
				if (!c || !hasSideboardChange(c)) continue;
				await call("table_sideboard_swap", {
					player: d.id,
					leaves: idsFor(d.mazo, c.sale),
					enters: idsFor(d.banquillo, c.entra),
				});
			}
			// El invitado solo deja su cambio: la partida la empieza el anfitrión.
			if (!isGuest) await call("table_next_game");
			onClose();
		} catch (e) {
			toast.error(errorMessage(e));
		} finally {
			setStarting(false);
		}
	};

	return (
		<Dialog open onOpenChange={(o) => !o && onClose()}>
			<AdaptiveDialog className="sm:max-w-2xl" cambiosSinGuardar={false}>
				<DialogHeader>
					<DialogTitle>{t("Banquillo")}</DialogTitle>
					<DialogDescription>
						{t(
							"Cambia cartas del mazo por cartas del banquillo: tienen que salir tantas como entran.",
						)}
					</DialogDescription>
				</DialogHeader>
				{seats.length > 1 && (
					<div className="flex flex-wrap gap-1.5">
						{seats.map((id) => {
							const c = changes[id] ?? NO_SIDEBOARDING;
							return (
								<button
									key={id}
									type="button"
									onClick={() => setCurrent(id)}
									className={cn(
										"rounded-full border px-2.5 py-1 text-xs",
										id === current && "border-primary bg-primary/10",
										!isValidSideboarding(c) && "border-destructive text-destructive",
									)}
								>
									{players[id]?.nombre ?? "?"}
									{hasSideboardChange(c) && ` · ${total(c.sale)}`}
								</button>
							);
						})}
					</div>
				)}
				{from && (
					<div className="grid grid-cols-2 gap-2.5">
						<CardColumn
							titulo={t("Mazo ({cuantas})", {
								cuantas: from.mazo.reduce((a, g) => a + g.ids.length, 0),
							})}
							grupos={from.mazo}
							cuantas={change.sale}
							onTocar={(name, delta, max) => changeCount("sale", name, delta, max)}
							etiqueta={(card) => t("Sacar {carta} del mazo", { carta: card })}
						/>
						<CardColumn
							titulo={t("Banquillo ({cuantas})", {
								cuantas: from.banquillo.reduce((a, g) => a + g.ids.length, 0),
							})}
							grupos={from.banquillo}
							cuantas={change.entra}
							onTocar={(name, delta, max) => changeCount("entra", name, delta, max)}
							etiqueta={(card) => t("Meter {carta} en el mazo", { carta: card })}
							vacio={t("No hay cartas en el banquillo.")}
						/>
					</div>
				)}
				<p
					className={cn(
						"text-xs",
						isValidSideboarding(change) ? "text-muted-foreground" : "text-destructive",
					)}
				>
					{isValidSideboarding(change)
						? t("Salen {sale} y entran {entra}.", {
								sale: total(change.sale),
								entra: total(change.entra),
							})
						: t("Tienen que salir y entrar las mismas cartas ({sale} y {entra}).", {
								sale: total(change.sale),
								entra: total(change.entra),
							})}
				</p>
				{isGuest && (
					<p className="text-xs text-muted-foreground">
						{t("El anfitrión empieza la siguiente partida.")}
					</p>
				)}
				<DialogFooter>
					<Button variant="outline" onClick={onClose}>
						{t("Cancelar")}
					</Button>
					<Button disabled={!allValid || starting} onClick={() => void start()}>
						{isGuest ? (
							<Icon icon="lucide:check" className="size-4" />
						) : (
							<Icon icon="lucide:play" className="size-4" />
						)}
						{isGuest ? t("Guardar") : t("Empezar la partida {siguiente}", { siguiente: next })}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

function CardColumn({
	titulo: title,
	grupos: groups,
	cuantas: counts,
	onTocar: onAdjust,
	etiqueta: label,
	vacio: empty,
}: {
	titulo: string;
	grupos: CardGroup[];
	cuantas: NameCounts;
	onTocar: (name: string, delta: number, max: number) => void;
	/** La etiqueta de los botones de una carta. */
	etiqueta: (name: string) => string;
	vacio?: string;
}) {
	return (
		<div className="flex min-w-0 flex-col gap-1.5">
			<h3 className="text-xs font-medium">{title}</h3>
			<ScrollArea className="h-72 rounded-lg border">
				<ul className="flex flex-col gap-0.5 p-1">
					{groups.length === 0 && empty && (
						<li className="p-2 text-xs text-muted-foreground">{empty}</li>
					)}
					{groups.map((g) => {
						const n = counts[g.nombre] ?? 0;
						return (
							<li
								key={g.nombre}
								className={cn(
									"flex items-center gap-1.5 rounded-md px-1.5 py-0.5 text-xs",
									n > 0 && "bg-primary/10",
								)}
							>
								<span className="min-w-0 flex-1 truncate">{g.nombre}</span>
								<span className="text-muted-foreground tabular-nums">×{g.ids.length}</span>
								<Stepper
									etiqueta={label(g.nombre)}
									disabled={n === 0}
									onClick={() => onAdjust(g.nombre, -1, g.ids.length)}
								>
									<Icon icon="lucide:minus" className="size-3" />
								</Stepper>
								<b className="min-w-3 text-center tabular-nums">{n}</b>
								<Stepper
									etiqueta={label(g.nombre)}
									disabled={n >= g.ids.length}
									onClick={() => onAdjust(g.nombre, 1, g.ids.length)}
								>
									<Icon icon="lucide:plus" className="size-3" />
								</Stepper>
							</li>
						);
					})}
				</ul>
			</ScrollArea>
		</div>
	);
}

function Stepper({
	etiqueta: label,
	disabled,
	onClick,
	children,
}: {
	etiqueta: string;
	disabled: boolean;
	onClick: () => void;
	children: React.ReactNode;
}) {
	return (
		<button
			type="button"
			aria-label={label}
			disabled={disabled}
			onClick={onClick}
			className="flex size-5 shrink-0 items-center justify-center rounded-full border bg-background/50 hover:bg-accent disabled:opacity-30"
		>
			{children}
		</button>
	);
}
