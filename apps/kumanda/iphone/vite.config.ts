import { appendFileSync, createWriteStream, mkdirSync } from 'node:fs'
import { defineConfig, type Plugin } from 'vite'

/** Where the page's answers and films go. */
const out = process.env['IPHONE_OUT'] ?? `${import.meta.dirname}/out`

function answers(): Plugin {
  return {
    name: 'answers',
    configurePreviewServer({ middlewares }) {
      mkdirSync(out, { recursive: true })
      middlewares.use((req, res, next) => {
        if (req.method !== 'POST') return next()
        const url = new URL(req.url ?? '/', 'http://localhost')
        const film = /^\/(film-[a-z]+\.mkv)$/.exec(url.pathname)?.[1]
        if (film) {
          req.pipe(createWriteStream(`${out}/${film}`)).on('finish', () => res.end())
          return
        }
        const parts: Buffer[] = []
        req.on('data', (part: Buffer) => parts.push(part)).on('end', () => {
          const end = url.searchParams.get('end')
          appendFileSync(`${out}/result.txt`, `${Buffer.concat(parts).toString()} @ ${(performance.now() / 1000).toFixed(1)} s\n${end === null ? '' : `END:${end}\n`}`)
          res.end()
        })
      })
    },
  }
}

// The page is built as the phone's own page is, for the same old browsers.
export default defineConfig({
  root: import.meta.dirname,
  publicDir: 'public',
  plugins: [answers()],
  build: { target: 'es2022', outDir: 'dist', emptyOutDir: true },
  preview: { port: 5181, strictPort: true },
})
