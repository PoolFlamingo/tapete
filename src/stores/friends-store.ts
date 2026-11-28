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
	state: FriendsState | null;
	/** The friends dialog is open. */
	isOpen: boolean;
	/** The key of the friend whose conversation is shown (null: the list). */
	chat: string | null;
	/** An accepted invitation: «Play» opens «Play online» with this code and joins with the chosen
	 * deck (if there is none, the code stays filled in and one is asked for). */
	join: string | null;
	/** «Invite to a game» without a game created: «Play» creates it and invites them (their key). */
	inviteTo: string | null;
	/** A friend link: «Add with a code» opens with this code filled in. */
	add: string | null;
	/** Who is typing to me: their key → until when it is shown (ms). */
	typing: Record<string, number>;
	set: (e: FriendsState) => void;
	open: (chat?: string | null) => void;
	close: () => void;
	showChat: (key: string | null) => void;
	requestJoin: (code: string | null) => void;
	requestInvite: (key: string | null) => void;
	requestAdd: (code: string | null) => void;
};

export const useFriends = create<FriendsStore>((set) => ({
	state: null,
	isOpen: false,
	chat: null,
	join: null,
	inviteTo: null,
	add: null,
	typing: {},
	set: (state) => set({ state: state }),
	open: (chat = null) => set({ isOpen: true, chat }),
	close: () => set({ isOpen: false, chat: null }),
	showChat: (chat) => set({ chat }),
	requestJoin: (join) => set({ join: join }),
	requestInvite: (inviteTo) => set({ inviteTo: inviteTo }),
	requestAdd: (addCards) => set({ add: addCards }),
}));

/** How long «typing…» lasts since the last notice (the other app sends it every 3 s). */
export const TYPING_MS = 6000;

/** The name I see a friend by: the one I gave them or, failing that, theirs. */
export function friendName(a: Pick<FriendView, "alias" | "nickname">): string {
	return a.alias ?? a.nickname;
}

/** Whether that friend is typing to me right now (it turns off by itself after `TYPING_MS`). */
export function useTyping(key: string): boolean {
	const target = useFriends((s) => s.typing[key] ?? 0);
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
		const typing = { ...s.typing };
		if (target === null) delete typing[key];
		else typing[key] = target;
		return { typing: typing };
	});
}

/** What needs looking at: unread messages and received requests. */
export function pendingItems(e: FriendsState | null): number {
	if (!e?.active) return 0;
	return e.friends.reduce((n, a) => n + a.unread, 0) + e.incoming.length;
}

let started = false;

/** Loads the state and listens for changes (once, when the shell mounts). */
export function startFriends(): void {
	if (started) return;
	started = true;
	void call("friends_state")
		.then((e) => useFriends.getState().set(e))
		.catch(() => {});
	void on("amigos://estado", (e) => useFriends.getState().set(e));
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
		state: null,
		isOpen: false,
		chat: null,
		join: null,
		inviteTo: null,
		add: null,
		typing: {},
	});
}
