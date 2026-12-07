import type { Decision, Flow } from './api.ts'

// A decision boundary owns a pure builder and the rule values it closes
// over. Timing, disclosure and automatic selections have already happened.
// The exact live offer is ephemeral. Restore it once before accepting input.
const active = new WeakMap<object, Decision>()
type Answer = { decision: Decision; index: number }
export class Prompt<T extends number | Answer> {
  build: () => Decision
  withDecision: boolean
  constructor(build: () => Decision, withDecision: boolean) {
    this.build = build
    this.withDecision = withDecision
  }
  open() {
    const decision = this.build()
    active.set(this, decision)
    return decision
  }
  next(index = 0): IteratorResult<Decision, T> {
    const decision = active.get(this)
    if (!decision) return { done: false, value: this.open() }
    active.delete(this)
    return { done: true, value: (this.withDecision ? { decision, index } : index) as T }
  }
  return(value: T): IteratorReturnResult<T> { return { done: true, value } }
  throw(error: unknown): never { throw error }
  [Symbol.iterator]() { return this }
  [Symbol.dispose]() {}
}

export function ask(build: () => Decision): Flow<number> { return new Prompt<number>(build, false) }
export function offer(build: () => Decision): Flow<Answer> { return new Prompt<Answer>(build, true) }
