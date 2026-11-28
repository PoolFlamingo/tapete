import type { SVGProps } from "react";
import { BUNDLED } from "@/lib/icons/bundled";
import { useIcons } from "@/stores/icons-store";

/** Lo que mide un icono sin clase de tamaño (lo de lucide). */
const ICON_SIZE = 24;

export type IconProps = Omit<SVGProps<SVGSVGElement>, "children"> & {
	/** Un id de Iconify (`lucide:crown`, `game-icons:crossed-swords`). Vacío: nada. */
	icon: string | null | undefined;
	size?: number | string;
};

/**
 * **Un icono de cualquier colección de Iconify.** Los que la app escribe tal
 * cual van dentro (`lib/iconos/incluidos.ts`, `pnpm iconos`) y se pintan al
 * momento; los que elige la persona (`SelectorIcono`) los trae Rust la primera
 * vez (`icons_data`) y se quedan en `app_data_dir/iconos/`. Mientras llega
 * uno, se guarda su hueco para que nada salte.
 */
export function Icon({ icon, size, width, height, ...rest }: IconProps) {
	const id = icon?.trim() ?? "";
	const bundled = id ? BUNDLED[id] : undefined;
	const downloaded = useIcons((s) => (id && !bundled ? s.datos[id] : undefined));
	if (!id) return null;
	const data = bundled ?? downloaded;
	if (!data && !bundled) useIcons.getState().pedir(id);
	return (
		<svg
			xmlns="http://www.w3.org/2000/svg"
			width={width ?? size ?? ICON_SIZE}
			height={height ?? size ?? ICON_SIZE}
			viewBox={data?.vb ?? "0 0 24 24"}
			aria-hidden="true"
			data-icono={id}
			// Datos de @iconify/json o de la API de Iconify pasados por Rust: nunca
			// texto de la persona.
			dangerouslySetInnerHTML={data ? { __html: data.body } : undefined}
			{...rest}
		/>
	);
}
