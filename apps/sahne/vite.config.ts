import react from '@vitejs/plugin-react'
import { defineConfig, type Plugin } from 'vite'
import { readFileSync, readdirSync } from 'node:fs'
import { createRequire } from 'node:module'
import { dirname, join } from 'node:path'

// Phase 0 only. Both the browser demo and packaged spike use these local files.
function pdfResources(): Plugin {
  const base = dirname(createRequire(import.meta.url).resolve('pdfjs-dist/package.json'))
  const folders = ['cmaps', 'standard_fonts', 'wasm', 'iccs']
  return {
    name: 'etap-pdf-resources',
    configureServer(server) {
      server.middlewares.use((req, res, next) => {
        const match = /^\/pdf-spike\/(cmaps|standard_fonts|wasm|iccs)\/([\w.-]+)$/.exec((req.url ?? '').split('?')[0]!)
        if (!match) return next()
        try {
          const file = match[2]!
          res.setHeader('Content-Type', file.endsWith('.js') ? 'text/javascript' : file.endsWith('.wasm') ? 'application/wasm' : 'application/octet-stream')
          res.end(readFileSync(join(base, match[1]!, file)))
        } catch { res.statusCode = 404; res.end() }
      })
    },
    generateBundle() {
      for (const folder of folders) for (const file of readdirSync(join(base, folder))) {
        this.emitFile({ type: 'asset', fileName: `pdf-spike/${folder}/${file}`, source: readFileSync(join(base, folder, file)) })
      }
      this.emitFile({ type: 'asset', fileName: 'pdf-spike/LICENSE', source: readFileSync(join(base, 'LICENSE')) })
    },
  }
}

// Tauri expects a fixed dev port (src-tauri/tauri.conf.json build.devUrl).
// Everything must be bundled: the board may only reach Cloudflare (AGENTS.md §6.12).
export default defineConfig(({ command }) => {
  const spike = command === 'serve' || process.env.VITE_ETAP_SPIKE === '1'
  return {
    plugins: [react(), ...(spike ? [pdfResources()] : [])],
    define: { __ETAP_SPIKE__: JSON.stringify(spike), __FIELD_TESTS__: JSON.stringify(process.env.VITE_FIELD_TESTS === '1'), __TP_VERSION__: JSON.stringify(process.env.TP_VERSION ?? '0.0.0-dev') },
    clearScreen: false,
    server: { port: 5174, strictPort: true },
    preview: {
      port: 5174, strictPort: true,
      headers: { 'Content-Security-Policy': JSON.parse(readFileSync(new URL('./src-tauri/tauri.conf.json', import.meta.url), 'utf8')).app.security.csp },
    },
    build: { target: 'es2022', sourcemap: true, assetsInlineLimit: 0 },
  }
})
