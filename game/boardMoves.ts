import type { BoardPlan } from './protocol.ts'

export function runnerShortcut(plan?: BoardPlan) {
  return !!(plan?.runServer || plan?.iceHost || plan?.rigHost || plan?.gripBreak || plan?.archives)
}
