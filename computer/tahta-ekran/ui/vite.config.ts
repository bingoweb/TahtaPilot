import react from '@vitejs/plugin-react'
import { defineConfig, type Plugin } from 'vite'

// Vite's own page scripts are inline; only the built page has the strict policy.
const policyOnlyWhenBuilt: Plugin = {
  name: 'policy-only-when-built',
  apply: 'serve',
  transformIndexHtml: (html) => html.replace(/<meta\s+http-equiv="Content-Security-Policy"[\s\S]*?\/>/, ''),
}

// `build.rs` of tahta-ekran puts dist/ into the program.
export default defineConfig({
  plugins: [react(), policyOnlyWhenBuilt],
  server: { port: 5175, strictPort: true },
  build: { target: 'es2022', assetsInlineLimit: 0 },
})
