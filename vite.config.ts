import path from "node:path";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

const host = process.env.TAURI_DEV_HOST;
// 1520 and not the 1420 of the Tauri template, which another project of Pablo's
// uses; HMR goes on the next one. It has to match `build.devUrl` in
// `tauri.conf.json`. `TAPETE_PUERTO` changes it (with
// `--config '{"build":{"devUrl":"http://localhost:<port>"}}'` in `tauri dev`).
const puerto = Number(process.env.TAPETE_PUERTO) || 1520;

// https://vite.dev/config/
export default defineConfig(async () => ({
	plugins: [react(), tailwindcss()],
	// The 3D dice are loaded with `import()` on rolling: without this, in development
	// Vite discovers them then, optimizes them and reloads the page.
	// And the dependency scan, only from the app (not the `.html` files in `plans/`).
	optimizeDeps: {
		entries: ["index.html"],
		include: ["three", "@dimforge/rapier3d-deterministic-compat"],
	},

	resolve: {
		alias: {
			"@": path.resolve(__dirname, "./src"),
		},
	},

	// Options for `tauri dev` / `tauri build`:
	// 1. do not let Vite hide Rust errors,
	clearScreen: false,
	// 2. Tauri expects a fixed port; if it is taken, fail instead of looking for another,
	server: {
		port: puerto,
		strictPort: true,
		host: host || false,
		hmr: host ? { protocol: "ws", host, port: puerto + 1 } : undefined,
		// 3. and do not watch `src-tauri` (Cargo rebuilds it).
		watch: { ignored: ["**/src-tauri/**"] },
	},
}));
