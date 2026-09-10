import { defineConfig } from "vite";

// Tauri startet den Entwicklungsserver selbst und erwartet ihn auf einem festen
// Port. Faellt der Port aus, soll der Start abbrechen statt still auf einen
// anderen auszuweichen, den die Anwendung dann nicht findet.
export default defineConfig({
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
  },
  build: {
    // Entspricht der Webkit-Version, die Tauri unter Linux verwendet
    target: "es2021",
    sourcemap: false,
  },
});
