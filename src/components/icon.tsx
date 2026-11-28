import type { SVGProps } from "react";
import { BUNDLED } from "@/lib/icons/bundled";
import { useIcons } from "@/stores/icons-store";

/** The size of an icon without a size class (lucide's). */
const ICON_SIZE = 24;

export type IconProps = Omit<SVGProps<SVGSVGElement>, "children"> & {
	/** An Iconify id (`lucide:crown`, `game-icons:crossed-swords`). Empty: nothing. */
	icon: string | null | undefined;
	size?: number | string;
};

/**
 * **An icon from any Iconify collection.** The ones the app writes literally are bundled
 * (`lib/icons/bundled.ts`, `pnpm iconos`) and render instantly; the ones the person picks
 * (`IconPicker`) are fetched by Rust the first time (`icons_data`) and stay in
 * `app_data_dir/iconos/`. While one is on its way, its slot is kept so nothing jumps.
 */
export function Icon({ icon, size, width, height, ...rest }: IconProps) {
	const id = icon?.trim() ?? "";
	const bundled = id ? BUNDLED[id] : undefined;
	const downloaded = useIcons((s) => (id && !bundled ? s.data[id] : undefined));
	if (!id) return null;
	const data = bundled ?? downloaded;
	if (!data && !bundled) useIcons.getState().request(id);
	return (
		<svg
			xmlns="http://www.w3.org/2000/svg"
			width={width ?? size ?? ICON_SIZE}
			height={height ?? size ?? ICON_SIZE}
			viewBox={data?.vb ?? "0 0 24 24"}
			aria-hidden="true"
			data-icono={id}
			// Data from @iconify/json or from the Iconify API passed through Rust: never text from
			// the person.
			dangerouslySetInnerHTML={data ? { __html: data.body } : undefined}
			{...rest}
		/>
	);
}
