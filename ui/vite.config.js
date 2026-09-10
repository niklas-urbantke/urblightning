import { defineConfig } from "vite";

// Tauri startet den Entwicklungsserver selbst und erwartet ihn auf einem festen
// Port. Faellt der Port aus, soll der Start abbrechen statt still auf einen
// anderen auszuweichen, den die Anwendung dann nicht findet.
//
// Bewusst nicht der Vite-Standard 5173: auf einem Rechner mit mehreren
// Projekten ist der regelmaessig belegt, und dann laedt die Anwendung
// wortlos die Oberflaeche eines fremden Projekts. Der Fehler sieht aus wie
// ein Fehler von urblightning und ist es nicht.
export default defineConfig({
  clearScreen: false,
  server: {
    port: 5183,
    strictPort: true,
  },
  build: {
    // Entspricht der Webkit-Version, die Tauri unter Linux verwendet
    target: "es2021",
    sourcemap: false,
  },
});
