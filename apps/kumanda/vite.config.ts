import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

// Production build is served by cmd/tahtapilot-server from TP_WEB_DIR (Faz 1).
export default defineConfig({
  plugins: [react()],
  server: { port: 5173, strictPort: true },
  build: { target: 'es2022', sourcemap: true },
})
