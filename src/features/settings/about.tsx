import { useEffect, useId, useState } from "react";
import { toast } from "sonner";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { call } from "@/lib/ipc";
import { ContactDialog } from "./contact-dialog";

/**
 * **About**: “Help and suggestions” (`contact-dialog.tsx`) and the way to “Support Tapete”. It only opens the server's page, which says how to help (and
 * whether there are donations): the app asks nothing and never brings it up by itself. And the switch
 * of the record of devices that open the app (`usage.rs`).
 */
export function AboutSettings() {
	const { t, lang, message } = useLang();
	const [writing, setWriting] = useState(false);
	return (
		<div className="flex flex-col gap-2 rounded-lg border p-2.5">
			<span className="flex items-center gap-2 text-xs font-medium">
				<Icon icon="lucide:info" className="size-3.5" />
				{t("About")}
			</span>
			<div className="flex flex-wrap items-center justify-between gap-2.5 text-xs">
				<span className="min-w-0 flex-1 basis-60 text-muted-foreground">
					{t(
						"Something is wrong, you miss something or you need help? Write to whoever makes Tapete.",
					)}
				</span>
				<Button size="xs" variant="outline" onClick={() => setWriting(true)}>
					<Icon icon="ph:chat-circle-text-bold" />
					{t("Help and suggestions")}
				</Button>
				<ContactDialog open={writing} onOpenChange={setWriting} />
			</div>
			<div className="flex flex-wrap items-center justify-between gap-2.5 text-xs">
				<span className="min-w-0 flex-1 basis-60 text-muted-foreground">
					{t(
						"Tapete is free and has no ads. If you want to help it keep going, there are several ways.",
					)}
				</span>
				<Button
					size="xs"
					variant="outline"
					onClick={() => void call("support_open", { lang }).catch((e) => toast.error(message(e)))}
				>
					<Icon icon="lucide:heart-handshake" />
					{t("Support Tapete")}
				</Button>
			</div>
			<UsageCount />
		</div>
	);
}

/** Tells Rust that the app is open, and in which language, for that record. */
export function UsageStart() {
	const { lang } = useLang();
	useEffect(() => {
		void call("usage_start", { language: lang }).catch(() => {});
	}, [lang]);
	return null;
}

function UsageCount() {
	const { t, message } = useLang();
	const id = useId();
	const [enabled, setEnabled] = useState<boolean | null>(null);
	useEffect(() => {
		call("usage_count", {})
			.then(setEnabled)
			.catch(() => {});
	}, []);
	const change = (v: boolean) => {
		setEnabled(v);
		call("usage_count_set", { enabled: v }).catch((e) => {
			setEnabled(!v);
			toast.error(message(e));
		});
	};
	return (
		<div className="flex items-center justify-between gap-2.5">
			<label htmlFor={id} className="flex min-w-0 flex-col gap-0.5 text-xs">
				<span>{t("Count this device")}</span>
				<span className="text-muted-foreground">
					{t(
						"When it opens, Tapete tells its server with a random code: the system, the version, the installer, the language and whether you use Friends. The server adds the country. It carries neither your name nor your decks, and turning it off deletes it from the server.",
					)}
				</span>
			</label>
			<Switch
				id={id}
				checked={enabled ?? true}
				disabled={enabled === null}
				onCheckedChange={change}
			/>
		</div>
	);
}
