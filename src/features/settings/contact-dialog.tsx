import { useId, useState } from "react";
import { toast } from "sonner";
import type { ContactMessage } from "@/bindings/ContactMessage";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { StackingToggleGroup } from "@/components/stacking-toggle-group";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogBody,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { ToggleGroupItem } from "@/components/ui/toggle-group";
import { call } from "@/lib/ipc";
import { useCloseGuardState } from "@/lib/open-dialogs";

/** What the server accepts. */
const MAX_TEXT = 4000;
const MAX_EMAIL = 254;
const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

const KINDS = [
	["suggestion", markForTranslation("A suggestion")],
	["problem", markForTranslation("Something is wrong")],
	["help", markForTranslation("I need help")],
] as const;

/**
 * **Help and suggestions**: a message to whoever makes Tapete, with an email to answer it
 * (`contact.rs`). The screen says what goes with it before anything is sent.
 */
export function ContactDialog({
	open,
	onOpenChange,
}: {
	open: boolean;
	onOpenChange: (isOpen: boolean) => void;
}) {
	return (
		<Dialog open={open} onOpenChange={onOpenChange}>
			{open && <Content onClose={() => onOpenChange(false)} />}
		</Dialog>
	);
}

function Content({ onClose }: { onClose: () => void }) {
	const { t, lang, message } = useLang();
	// Sent again after a failure, it is the same message: the server keeps one.
	const [id] = useState(() => crypto.randomUUID());
	const [kind, setKind] = useState<string>("suggestion");
	const [email, setEmail] = useState("");
	const [text, setText] = useState("");
	const [busy, setBusy] = useState(false);
	const emailNote = useId();
	const address = email.trim();
	const wrongEmail = address !== "" && !EMAIL.test(address);
	const unsaved = text.trim() !== "";
	useCloseGuardState({ inProgress: busy, unsaved });

	const send = async () => {
		setBusy(true);
		try {
			const m: ContactMessage = { id, kind, email: address, text, language: lang };
			await call("contact_send", { message: m });
			toast.success(
				t("Message sent. If it needs an answer, it will come to {email}.", { email: address }),
			);
			onClose();
		} catch (e) {
			toast.error(message(e));
			setBusy(false);
		}
	};

	return (
		<AdaptiveDialog className="sm:max-w-md" busy={busy} unsavedChanges={unsaved}>
			<DialogHeader>
				<DialogTitle>{t("Help and suggestions")}</DialogTitle>
				<DialogDescription>
					{t(
						"Say what is wrong, what you miss or what you can't find how to do. It is read by whoever makes Tapete.",
					)}
				</DialogDescription>
			</DialogHeader>
			<DialogBody>
				<div className="flex flex-col gap-2.5 p-1 text-xs">
					<StackingToggleGroup
						type="single"
						variant="outline"
						size="sm"
						aria-label={t("What is it about?")}
						value={kind}
						onValueChange={(v) => v && setKind(v)}
					>
						{KINDS.map(([value, label]) => (
							<ToggleGroupItem key={value} value={value} className="px-2 py-1 text-xs">
								{t(label)}
							</ToggleGroupItem>
						))}
					</StackingToggleGroup>
					<label className="flex flex-col gap-1">
						<span className="font-medium">{t("Your email")}</span>
						<Input
							type="email"
							inputMode="email"
							autoComplete="email"
							value={email}
							maxLength={MAX_EMAIL}
							aria-invalid={wrongEmail}
							aria-describedby={emailNote}
							onChange={(e) => setEmail(e.target.value)}
						/>
						<span id={emailNote} className="text-muted-foreground">
							{wrongEmail ? t("That email doesn't look right.") : t("Only to answer you.")}
						</span>
					</label>
					<label className="flex flex-col gap-1">
						<span className="font-medium">{t("Your message")}</span>
						<textarea
							value={text}
							maxLength={MAX_TEXT}
							onChange={(e) => setText(e.target.value)}
							className="min-h-32 rounded-md border bg-transparent p-2 text-xs select-text"
						/>
					</label>
					<p className="text-muted-foreground">
						{t(
							"With it go the version of Tapete, your system and the language; the server adds the country. For 90 days it also keeps your IP address and a random code of this device, only to stop abuse.",
						)}
					</p>
				</div>
			</DialogBody>
			<DialogFooter className="items-center gap-2 sm:justify-between">
				<Button variant="link" size="sm" onClick={() => void call("friends_privacy", { lang })}>
					<Icon icon="lucide:external-link" className="size-4" />
					{t("Privacy policy")}
				</Button>
				<Button
					size="sm"
					disabled={busy || !unsaved || address === "" || wrongEmail}
					onClick={() => void send()}
				>
					<Icon
						icon={busy ? "lucide:loader-2" : "ph:paper-plane-tilt-bold"}
						className={busy ? "size-4 animate-spin" : "size-4"}
					/>
					{t("Send")}
				</Button>
			</DialogFooter>
		</AdaptiveDialog>
	);
}
