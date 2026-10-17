export interface Sample { from: number; to: number; ms: number }

export function summarize(samples: readonly Sample[]) {
  const times = samples.map((sample) => sample.ms).sort((a, b) => a - b)
  return {
    count: times.length,
    max: times.at(-1) ?? 0,
    p95: times[Math.max(0, Math.ceil(times.length * 0.95) - 1)] ?? 0,
    belowTarget: times.length > 0 && times.every((ms) => ms < 300),
  }
}

// The renderer resolves after canvas paint; failed pages never become current.
export class PageProbe {
  page = 0
  readonly samples: Sample[] = []
  private busy = false

  constructor(
    readonly total: number,
    private readonly render: (page: number) => Promise<void>,
    private readonly clock: () => number = () => performance.now(),
  ) {}

  reset() {
    if (this.busy) throw new Error('render busy')
    this.page = 0
    this.samples.length = 0
  }

  async show(page: number) {
    if (!Number.isInteger(page) || page < 1 || page > this.total) throw new Error('invalid page')
    if (this.busy) throw new Error('render busy')
    this.busy = true
    const start = this.clock()
    try {
      await this.render(page)
      const ms = this.clock() - start
      if (this.page && this.page !== page) this.samples.push({ from: this.page, to: page, ms })
      this.page = page
    } finally {
      this.busy = false
    }
  }
}
