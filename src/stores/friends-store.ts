import { useEffect, useState } from "react";
import { create } from "zustand";
import type { FriendsState } from "@/bindings/FriendsState";
import type { FriendView } from "@/bindings/FriendView";
import { call, on } from "@/lib/ipc";

/**
 * **Friends and messages** on screen (Tapete plan, Phase D). Rust decides everything
 * (`friends/`): here only the last thing it said (`amigos://estado`), which conversation is
 * open and the code of an invitation to take to «Join with a code» are kept.
 */
type FriendsStore = {
	estado: FriendsState | null;
	/** The friends dialog is open. */
	abierto: boolean;
	/** The key of the friend whose conversation is shown (null: the list). */
	chat: string | null;
	/** An accepted invitation: «Play» opens «Play online» with this code and joins with the chosen
	 * deck (if there is none, the code stays filled in and one is asked for). */
	unirse: string | null;
	/** «Invite to a game» without a game created: «Play» creates it and invites them (their key). */
	invitarA: string | null;
	/** A friend link: «Add with a code» opens with this code filled in. */
	anadir: string | null;
	/** Who is typing to me: their key → until when it is shown (ms). */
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

/** How long «typing…» lasts since the last notice (the other app sends it every 3 s). */
export const TYPING_MS = 6000;

/** The name I see a friend by: the one I gave them or, failing that, theirs. */
export function friendName(a: Pick<FriendView, "alias" | "apodo">): string {
	return a.alias ?? a.apodo;
}

/** Whether that friend is typing to me right now (it turns off by itself after `TYPING_MS`). */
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

/** What needs looking at: unread messages and received requests. */
export function pendingItems(e: FriendsState | null): number {
	if (!e?.activo) return 0;
	return e.amigos.reduce((n, a) => n + a.sinLeer, 0) + e.recibidas.length;
}

let started = false;

/** Loads the state and listens for changes (once, when the shell mounts). */
export function startFriends(): void {
	if (started) return;
	started = true;
	void call("friends_state")
		.then((e) => useFriends.getState().poner(e))
		.catch(() => {});
	void on("amigos://estado", (e) => useFriends.getState().poner(e));
	void on("amigos://escribiendo", (key) => noteTyping(key, Date.now() + TYPING_MS));
	// What they were typing arrived: they are no longer typing.
	void on("amigos://mensajes", (keys) => {
		for (const c of keys) noteTyping(c, null);
	});
}

/** For tests only. */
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
