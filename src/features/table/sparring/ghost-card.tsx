import { useEffect, useState } from "react";
import type { CardOrigin } from "@/bindings/CardOrigin";
import { call } from "@/lib/ipc";
import { cn } from "@/lib/utils";
import { CardImage } from "../card-image";

/**
 * **The ghost's card**, by its name: Rust looks it up on Scryfall
 * (`table_sparring_card`) and it is remembered for this session. Without
 * network, the name and cost over the card back.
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
	/** Whole, uncropped (the enlarged card on mobile). */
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
