import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

// Tauri expects a fixed dev port (src-tauri/tauri.conf.json build.devUrl).
// Everything must be bundled: the board may only reach Cloudflare (AGENTS.md §6.12).
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 5174, strictPort: true },
  build: { target: 'es2022', sourcemap: true, assetsInlineLimit: 0 },
})
