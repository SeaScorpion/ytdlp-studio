import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  build: { target: "es2022", chunkSizeWarningLimit: 1500 },
  // The test server (crates/core/examples/devserver.rs) stands in for the app window.
  server: { port: 5173, strictPort: true, proxy: { "/api": "http://127.0.0.1:5174" } },
});
