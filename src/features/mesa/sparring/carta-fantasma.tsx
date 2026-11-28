import { useEffect, useState } from "react";
import type { CardOrigin } from "@/bindings/CardOrigin";
import { call } from "@/lib/ipc";
import { cn } from "@/lib/utils";
import { ImagenCarta } from "../imagen-carta";

/**
 * **La carta del fantasma**, por su nombre: la busca Rust en Scryfall
 * (`table_sparring_card`) y se recuerda en esta sesión. Sin red, el nombre y
 * el coste sobre el reverso.
 */

const pedidas = new Map<string, Promise<CardOrigin | null>>();

function pedir(nombre: string): Promise<CardOrigin | null> {
	let p = pedidas.get(nombre);
	if (!p) {
		p = call("table_sparring_card", { name: nombre }).catch(() => {
			pedidas.delete(nombre);
			return null;
		});
		pedidas.set(nombre, p);
	}
	return p;
}

export function CartaFantasma({
	nombre,
	ancho,
	className,
	contener = false,
}: {
	nombre: string;
	ancho: 244 | 488;
	className?: string;
	/** Entera, sin recortar (la carta en grande del móvil). */
	contener?: boolean;
}) {
	const [origen, setOrigen] = useState<CardOrigin | null>(null);
	useEffect(() => {
		let vivo = true;
		setOrigen(null);
		void pedir(nombre).then((o) => vivo && setOrigen(o));
		return () => {
			vivo = false;
		};
	}, [nombre]);
	return (
		<div className={cn("aspect-[63/88]", className)}>
			<ImagenCarta
				imagen={origen?.caras[0] ?? { tipo: "generica" }}
				ancho={ancho}
				nombre={nombre}
				className={contener ? "bg-transparent object-contain" : undefined}
			/>
		</div>
	);
}
