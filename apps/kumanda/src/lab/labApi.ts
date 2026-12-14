import { strings } from '@tahtapilot/theme'

const tokenKey = 'tp.labToken'

export function selftestNames(failed: string[]): string {
  return failed.map((name) => strings.lab.checkNames[name] ?? name).join(', ')
}

export type LabBoard = {
  board: string
  short: string
  name: string
  version: string
  lastSeenAt: number
  online: boolean
  controlled: boolean
  selftest: { version: string; at: number; failed: string[] } | null
}

export type LabDevice = {
  id: string
  name: string
  approvedAt: number
  revokedAt: number | null
  holdsLease: boolean
  lastSeenAt?: number
}

export type LabResult = {
  id: string
  board: string
  kind: string
  status: 'queued' | 'delivered' | 'done' | 'failed' | 'expired'
  ok: boolean | null
  error: string | null
  data: unknown
  shot: string | null
}

export type LabImage = { blob: Blob; at: number }

export class LabApiError extends Error {
  constructor(readonly code: string, readonly status: number) {
    super(code)
    this.name = 'LabApiError'
  }
}

export function storedLabToken(): string {
  return localStorage.getItem(tokenKey) ?? ''
}

export class LabApi {
  constructor(private readonly onUnauthorized: () => void = () => {}) {}

  saveToken(token: string): void {
    localStorage.setItem(tokenKey, token)
  }

  clearToken(): void {
    localStorage.removeItem(tokenKey)
  }

  private async request(path: string, options: RequestInit = {}): Promise<Response> {
    const response = await fetch(path, {
      ...options,
      headers: {
        ...(options.headers as Record<string, string> | undefined),
        Authorization: 'Bearer ' + storedLabToken(),
      },
    })
    if (response.status === 401) {
      this.clearToken()
      this.onUnauthorized()
      throw new LabApiError('unauthorized', 401)
    }
    if (!response.ok) {
      const body = await response.json().catch(() => ({})) as { error?: unknown }
      const code = typeof body.error === 'string' ? body.error : 'http_' + response.status
      throw new LabApiError(code, response.status)
    }
    return response
  }

  private async json<T>(path: string, options?: RequestInit): Promise<T> {
    const response = await this.request(path, options)
    return response.json() as Promise<T>
  }

  getBoards(): Promise<LabBoard[]> {
    return this.json('/v1/lab/boards')
  }

  async getDevices(board: string): Promise<LabDevice[]> {
    const { devices } = await this.json<{ devices: LabDevice[] }>(`/v1/lab/boards/${board}/devices`)
    return devices
  }

  async revokeDevice(board: string, device: string): Promise<void> {
    await this.request(`/v1/lab/boards/${board}/devices/${encodeURIComponent(device)}`, { method: 'DELETE' })
  }

  getState(board: string): Promise<unknown> {
    return this.json('/v1/lab/boards/' + board + '/state')
  }

  async getImage(path: string, signal?: AbortSignal): Promise<LabImage> {
    const response = await this.request(path, { signal })
    const rawAt = Number(response.headers.get('X-TP-Shot-At'))
    return { blob: await response.blob(), at: rawAt > 0 ? rawAt : Date.now() }
  }

  async command(board: string, kind: string, args: object): Promise<LabResult> {
    const { id } = await this.json<{ id: string }>('/v1/lab/boards/' + board + '/commands', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ kind, args }),
    })
    for (;;) {
      const result = await this.json<LabResult>('/v1/lab/commands/' + id + '?wait=30')
      if (result.status === 'done' || result.status === 'failed' || result.status === 'expired') {
        return result
      }
    }
  }

  upload(board: string, file: File): Promise<{ materialId: string }> {
    const ext = file.name.split('.').pop()?.toLowerCase() ?? ''
    return this.json('/v1/lab/boards/' + board + '/material?ext=' + encodeURIComponent(ext), {
      method: 'POST',
      body: file,
    })
  }

  startLivePolling(
    board: string,
    onFrame: (frame: LabImage) => void,
    onError: (error: unknown) => void = () => {},
  ): () => void {
    let active = true
    let busy = false
    const controller = new AbortController()
    const poll = async () => {
      if (!active || busy) return
      busy = true
      try {
        const frame = await this.getImage('/v1/lab/boards/' + board + '/live', controller.signal)
        if (active) onFrame(frame)
      } catch (error) {
        if (active && !(error instanceof LabApiError && error.status === 404)) onError(error)
      } finally {
        busy = false
      }
    }
    void poll()
    const timer = setInterval(() => { void poll() }, 3000)
    return () => {
      active = false
      clearInterval(timer)
      controller.abort()
    }
  }
}
