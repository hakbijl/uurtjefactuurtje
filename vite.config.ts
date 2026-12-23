import { defineConfig } from "vite";

// Tauri expects a fixed dev port and readable Rust errors in the terminal.
export default defineConfig({
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: {
      ignored: ["**/src-tauri/**", "**/kern/**", "**/target/**"],
    },
  },
});
