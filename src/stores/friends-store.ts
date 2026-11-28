import { useEffect, useState } from "react";
import { create } from "zustand";
import type { FriendsState } from "@/bindings/FriendsState";
import type { FriendView } from "@/bindings/FriendView";
import { call, on } from "@/lib/ipc";

/**
 * **Amigos y mensajes** en pantalla (plan Tapete, Fase D). Todo lo decide Rust (`amigos/`):
 * aquí solo se guarda lo último que dijo (`amigos://estado`), qué conversación está abierta y
 * el código de una invitación que hay que llevar a «Unirse con un código».
 */
type FriendsStore = {
	estado: FriendsState | null;
	/** El diálogo de amigos está abierto. */
	abierto: boolean;
	/** La clave del amigo cuya conversación se ve (null: la lista). */
	chat: string | null;
	/** Una invitación aceptada: «Jugar» abre «Jugar en red» con este código y se une con el deck
	 * elegido (si no hay ninguno, el código queda puesto y se pide uno). */
	unirse: string | null;
	/** «Invitar a una partida» sin partida creada: «Jugar» la crea y le invita (su clave). */
	invitarA: string | null;
	/** Un enlace de amigo: «Añadir con un código» sale con este código puesto. */
	anadir: string | null;
	/** Quién me está escribiendo: su clave → hasta cuándo se enseña (ms). */
	escribiendo: Record<string, number>;
	poner: (e: FriendsState) => void;
	abrir: (chat?: string | null) => void;
	cerrar: () => void;
	verChat: (key: string | null) => void;
	pedirUnirse: (code: string | null) => void;
	pedirInvitar: (key: string | null) => void;
	pedirAnadir: (code: string | null) => void;
};

export const useFriends = create<FriendsStore>((set) => ({
	estado: null,
	abierto: false,
	chat: null,
	unirse: null,
	invitarA: null,
	anadir: null,
	escribiendo: {},
	poner: (state) => set({ estado: state }),
	abrir: (chat = null) => set({ abierto: true, chat }),
	cerrar: () => set({ abierto: false, chat: null }),
	verChat: (chat) => set({ chat }),
	pedirUnirse: (join) => set({ unirse: join }),
	pedirInvitar: (inviteTo) => set({ invitarA: inviteTo }),
	pedirAnadir: (addCards) => set({ anadir: addCards }),
}));

/** Cuánto dura «escribiendo…» desde el último aviso (la otra app lo manda cada 3 s). */
export const TYPING_MS = 6000;

/** El nombre con el que veo a un amigo: el que le puse yo o, si no, el suyo. */
export function friendName(a: Pick<FriendView, "alias" | "apodo">): string {
	return a.alias ?? a.apodo;
}

/** Si ese amigo me está escribiendo ahora (se apaga solo al pasar `ESCRIBIENDO_MS`). */
export function useTyping(key: string): boolean {
	const target = useFriends((s) => s.escribiendo[key] ?? 0);
	const [, repaint] = useState(0);
	useEffect(() => {
		const remaining = target - Date.now();
		if (remaining <= 0) return;
		const t = setTimeout(() => repaint((n) => n + 1), remaining + 50);
		return () => clearTimeout(t);
	}, [target]);
	return target > Date.now();
}

function noteTyping(key: string, target: number | null): void {
	useFriends.setState((s) => {
		const typing = { ...s.escribiendo };
		if (target === null) delete typing[key];
		else typing[key] = target;
		return { escribiendo: typing };
	});
}

/** Lo que hay que mirar: mensajes sin leer y solicitudes recibidas. */
export function pendingItems(e: FriendsState | null): number {
	if (!e?.activo) return 0;
	return e.amigos.reduce((n, a) => n + a.sinLeer, 0) + e.recibidas.length;
}

let started = false;

/** Carga el estado y escucha los cambios (una vez, al montar el shell). */
export function startFriends(): void {
	if (started) return;
	started = true;
	void call("friends_state")
		.then((e) => useFriends.getState().poner(e))
		.catch(() => {});
	void on("amigos://estado", (e) => useFriends.getState().poner(e));
	void on("amigos://escribiendo", (key) => noteTyping(key, Date.now() + TYPING_MS));
	// Llegó lo que escribía: ya no está escribiendo.
	void on("amigos://mensajes", (keys) => {
		for (const c of keys) noteTyping(c, null);
	});
}

/** Solo para los tests. */
export function resetFriends(): void {
	started = false;
	useFriends.setState({
		estado: null,
		abierto: false,
		chat: null,
		unirse: null,
		invitarA: null,
		anadir: null,
		escribiendo: {},
	});
}
