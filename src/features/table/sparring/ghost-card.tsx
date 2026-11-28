import { useEffect, useState } from "react";
import type { CardOrigin } from "@/bindings/CardOrigin";
import { call } from "@/lib/ipc";
import { cn } from "@/lib/utils";
import { CardImage } from "../card-image";

/**
 * **La carta del fantasma**, por su nombre: la busca Rust en Scryfall
 * (`table_sparring_card`) y se recuerda en esta sesión. Sin red, el nombre y
 * el coste sobre el reverso.
 */

const requested = new Map<string, Promise<CardOrigin | null>>();

function request(name: string): Promise<CardOrigin | null> {
	let p = requested.get(name);
	if (!p) {
		p = call("table_sparring_card", { name: name }).catch(() => {
			requested.delete(name);
			return null;
		});
		requested.set(name, p);
	}
	return p;
}

export function GhostCardView({
	nombre: name,
	ancho: width,
	className,
	contener: contain = false,
}: {
	nombre: string;
	ancho: 244 | 488;
	className?: string;
	/** Entera, sin recortar (la carta en grande del móvil). */
	contener?: boolean;
}) {
	const [origin, setOrigin] = useState<CardOrigin | null>(null);
	useEffect(() => {
		let alive = true;
		setOrigin(null);
		void request(name).then((o) => alive && setOrigin(o));
		return () => {
			alive = false;
		};
	}, [name]);
	return (
		<div className={cn("aspect-[63/88]", className)}>
			<CardImage
				imagen={origin?.caras[0] ?? { tipo: "generica" }}
				ancho={width}
				nombre={name}
				className={contain ? "bg-transparent object-contain" : undefined}
			/>
		</div>
	);
}
