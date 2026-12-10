import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { fileURLToPath } from "node:url";
import catalogPreview from "../../scripts/catalog-preview.mjs";

// Scripts run from the repository root; the desktop UI lives here.
const here = (file: string) => fileURLToPath(new URL(file, import.meta.url));
export default defineConfig({
  root: here("."),
  plugins: [react(), catalogPreview()],
  clearScreen: false,
  server: { strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
  build: {
    target: "es2022",
    rollupOptions: {
      input: { app: here("index.html"), dice: here("dice-renderer.html") },
    },
  },
});
