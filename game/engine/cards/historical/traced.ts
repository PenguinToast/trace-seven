import type { Definition, Effect, TraceRule } from '../../api.ts'
import { click, trace } from '../shared/ice.ts'

export type PrintedTrace = TraceRule & { base: Parameters<typeof trace>[1]; income?: number }
export function traced(print: string, ...printed: (PrintedTrace | Effect)[]): Definition {
  const traces: Record<number, TraceRule> = {}
  const subs = printed.map((item, index) => {
    if (typeof item === 'function') return item
    const arrow = index + 1
    traces[arrow] = item
    return trace({ print, arrow }, item.base, item)
  })
  return { traces, subs }
}

// Only quote a fixed final trace with understood preceding effects.
export function fixedStop(d: Definition) {
  if (!Array.isArray(d.subs) || !d.traces) return
  const last: Partial<PrintedTrace> | undefined = d.traces[d.subs.length]
  if (typeof last?.base !== 'number' || !last.success?.subEffect?.end || last.failure || last.repeatAt) return
  const base = last.base
  if (d.subs.length === 1) return { base }
  const first: Partial<PrintedTrace> | undefined = d.traces[1]
  if (d.subs.length !== 2 || first?.failure || first?.repeatAt) return
  if (first?.income) return { base, prior: { income: first.income } }
  if (first?.success === click) return { base, prior: { loseClick: true as const } }
}
