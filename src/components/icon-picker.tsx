import { useEffect, useMemo, useState } from "react";
import { toast } from "sonner";
import type { IconCollection } from "@/bindings/IconCollection";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { ScrollArea } from "@/components/ui/scroll-area";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { call } from "@/lib/ipc";
import { cn } from "@/lib/utils";
import { useIcons } from "@/stores/icons-store";

/** «Todas»: buscar por nombre en todas las colecciones. */
const ALL = "*";
/** Iconos que se pintan de una vez (y cada «Más»). */
const PAGE_SIZE = 240;
/** La colección con la que se abre si no hay icono: la de los juegos. */
const DEFAULT_COLLECTION = "game-icons";

// Lo que ya trajo Rust en esta sesión (Rust además lo guarda en disco).
let collections: IconCollection[] | null = null;
const names = new Map<string, string[]>();
const searches = new Map<string, string[]>();

/**
 * **Elegir cualquier icono de Iconify** (las más de 200 colecciones): una
 * colección o «Todas» (buscar por nombre en todas) y un filtro. Devuelve el id
 * entero (`game-icons:crown`) y Rust lo guarda para que se vea sin red
 * (`icons_choose`). Como el `IconPicker` de la web, pero los datos los pide
 * Rust: la vista no sale a internet.
 */
export function IconPicker({
	valor: value,
	onChange,
	quitable: removable = false,
	className,
	disabled,
}: {
	valor: string | null;
	onChange: (id: string | null) => void;
	quitable?: boolean;
	className?: string;
	disabled?: boolean;
}) {
	const { t, mensaje: message } = useLang();
	const [isOpen, setIsOpen] = useState(false);
	const [list, setList] = useState<IconCollection[]>(collections ?? []);
	const [collection, setCollection] = useState(value?.split(":")[0] ?? DEFAULT_COLLECTION);
	const [choosingCollection, setChoosingCollection] = useState(false);
	const [collectionFilter, setCollectionFilter] = useState("");
	const [filter, setFilter] = useState("");
	const [ids, setIds] = useState<string[]>([]);
	const [loading, setLoading] = useState(false);
	const [error, setError] = useState<unknown>(null);
	const [count, setCount] = useState(PAGE_SIZE);
	const all = collection === ALL;

	useEffect(() => {
		if (!isOpen || collections) return;
		let live = true;
		call("icons_collections")
			.then((c) => {
				collections = c;
				if (live) setList(c);
			})
			.catch((e) => live && setError(e));
		return () => {
			live = false;
		};
	}, [isOpen]);

	// Los ids de la colección (filtrados aquí) o de la búsqueda (en Rust).
	useEffect(() => {
		if (!isOpen) return;
		let live = true;
		setCount(PAGE_SIZE);
		setError(null);
		const q = filter.trim().toLowerCase();
		if (all) {
			if (q.length < 2) {
				setIds([]);
				return;
			}
			const cachedResult = searches.get(q);
			if (cachedResult) {
				setIds(cachedResult);
				return;
			}
			setLoading(true);
			const timer = window.setTimeout(() => {
				call("icons_search", { text: q })
					.then((r) => {
						searches.set(q, r);
						if (live) setIds(r);
					})
					.catch((e) => live && setError(e))
					.finally(() => live && setLoading(false));
			}, 250);
			return () => {
				live = false;
				window.clearTimeout(timer);
			};
		}
		const filterNames = (n: string[]) =>
			(q ? n.filter((x) => x.includes(q)) : n).map((x) => `${collection}:${x}`);
		const cachedNames = names.get(collection);
		if (cachedNames) {
			setIds(filterNames(cachedNames));
			return;
		}
		setLoading(true);
		call("icons_names", { prefix: collection })
			.then((n) => {
				names.set(collection, n);
				if (live) setIds(filterNames(n));
			})
			.catch((e) => live && setError(e))
			.finally(() => live && setLoading(false));
		return () => {
			live = false;
		};
	}, [isOpen, collection, filter, all]);

	const current = list.find((c) => c.prefijo === collection);
	const filtered = useMemo(() => {
		const q = collectionFilter.trim().toLowerCase();
		return q
			? list.filter((c) => c.nombre.toLowerCase().includes(q) || c.prefijo.includes(q))
			: list;
	}, [list, collectionFilter]);

	const choose = (id: string) => {
		call("icons_choose", { id })
			.then((d) => {
				useIcons.getState().recibir({ [id]: d });
				onChange(id);
				setIsOpen(false);
			})
			.catch((e) => toast.error(message(e)));
	};

	const visibleIds = ids.slice(0, count);
	return (
		<Popover open={isOpen} onOpenChange={setIsOpen}>
			<WithTooltip content={value ?? t("Elegir un icono")}>
				<PopoverTrigger asChild disabled={disabled}>
					<Button
						type="button"
						variant="outline"
						size="icon"
						className={cn("shrink-0", className)}
						disabled={disabled}
						aria-label={t("Elegir un icono")}
					>
						<Icon icon={value ?? "lucide:image-plus"} className={cn(!value && "opacity-50")} />
					</Button>
				</PopoverTrigger>
			</WithTooltip>
			<PopoverContent
				align="start"
				className="w-[min(95vw,23rem)] p-2.5 text-xs"
				onOpenAutoFocus={(e) => e.preventDefault()}
			>
				<div className="flex flex-col gap-2.5">
					<Popover open={choosingCollection} onOpenChange={setChoosingCollection}>
						<PopoverTrigger asChild>
							<Button variant="outline" size="sm" className="justify-between">
								<span className="truncate">
									{all ? t("Todas las colecciones") : (current?.nombre ?? collection)}
									{!all && current && (
										<span className="text-muted-foreground"> · {current.total}</span>
									)}
								</span>
								<Icon icon="lucide:chevrons-up-down" className="opacity-60" />
							</Button>
						</PopoverTrigger>
						<PopoverContent align="start" className="w-[min(90vw,20rem)] p-2.5 text-xs">
							<Input
								autoFocus
								value={collectionFilter}
								onChange={(e) => setCollectionFilter(e.target.value)}
								placeholder={t("Buscar colección…")}
							/>
							<ScrollArea className="mt-2.5 h-72">
								<div className="flex flex-col p-1">
									{[{ prefijo: ALL, nombre: t("Todas las colecciones"), total: 0 }]
										.concat(filtered)
										.map((c) => (
											<button
												key={c.prefijo}
												type="button"
												className={cn(
													"flex items-center justify-between gap-2.5 rounded-md px-2 py-1 text-left hover:bg-accent",
													c.prefijo === collection && "bg-accent",
												)}
												onClick={() => {
													setCollection(c.prefijo);
													setChoosingCollection(false);
												}}
											>
												<span className="truncate">{c.nombre}</span>
												{c.total > 0 && (
													<span className="shrink-0 text-muted-foreground tabular-nums">
														{c.total}
													</span>
												)}
											</button>
										))}
								</div>
							</ScrollArea>
						</PopoverContent>
					</Popover>
					<Input
						autoFocus
						value={filter}
						onChange={(e) => setFilter(e.target.value)}
						placeholder={all ? t("Buscar en todas (2 letras o más)…") : t("Filtrar por nombre…")}
					/>
					<ScrollArea className="h-64">
						<div className="grid grid-cols-8 gap-1 p-1">
							{visibleIds.map((id) => (
								<WithTooltip key={id} content={id}>
									<button
										type="button"
										className={cn(
											"flex aspect-square items-center justify-center rounded-md hover:bg-accent",
											id === value && "bg-primary/15 ring-2 ring-primary",
										)}
										onClick={() => choose(id)}
										aria-label={id}
									>
										<Icon icon={id} className="size-5" />
									</button>
								</WithTooltip>
							))}
						</div>
						{ids.length > count && (
							<div className="p-1">
								<Button
									variant="ghost"
									size="sm"
									className="w-full"
									onClick={() => setCount((n) => n + PAGE_SIZE)}
								>
									{t("Mostrar más")}
								</Button>
							</div>
						)}
						{visibleIds.length === 0 && (
							<p className="p-2.5 text-center text-muted-foreground">
								{error
									? message(error)
									: loading
										? t("Cargando…")
										: all && filter.trim().length < 2
											? t("Escribe para buscar en todas las colecciones.")
											: t("Ningún icono con ese nombre.")}
							</p>
						)}
					</ScrollArea>
					{removable && value && (
						<Button
							variant="ghost"
							size="sm"
							onClick={() => {
								onChange(null);
								setIsOpen(false);
							}}
						>
							<Icon icon="lucide:x" />
							{t("Sin icono")}
						</Button>
					)}
				</div>
			</PopoverContent>
		</Popover>
	);
}
