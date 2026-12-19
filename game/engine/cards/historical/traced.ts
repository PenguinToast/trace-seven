import type { Definition, Effect, TraceRule } from '../../api.ts'
import { trace } from '../shared/ice.ts'

export type PrintedTrace = TraceRule & { base: Parameters<typeof trace>[1] }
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
