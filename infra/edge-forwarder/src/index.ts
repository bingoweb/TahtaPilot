// Fallback entry on *.workers.dev (ADR 0006).
//
// It forwards every request, WebSocket upgrades included, to TP_ORIGIN (the
// Cloudflare Tunnel hostname) unchanged. It MUST stay logic-free: no storage,
// no validation, no rewriting of bodies (AGENTS.md §6.14). Authentication is
// end-to-end between board/phone and the Go server (Ed25519 signatures).

export interface Env {
  TP_ORIGIN: string
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const origin = new URL(env.TP_ORIGIN)
    const target = new URL(request.url)
    target.protocol = origin.protocol
    target.host = origin.host
    return fetch(new Request(target.toString(), request))
  },
}
