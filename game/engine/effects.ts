import type { Decision, Flow } from './api.ts'

// A pending effect describes a rules obligation. Its name, stage and fields
// are part of the save format. A handler may be rewritten or moved freely.
// No iterator, executable, wire key or source location is part of this data.
export type PendingEffect = { effect: string; stage: string; data: object }
type Name = Pick<PendingEffect, 'effect' | 'stage'>
type Handler<D, A, T> = Name & {
  resolve: (data: D, result: A) => Flow<T>
  cleanup?: (data: D) => void
}
type Question<D, S extends boolean = boolean> = Name & { selection: S; open: (data: D) => Decision }
type Selection = { decision: Decision; index: number }
type Stage = Handler<any, any, any> | Question<any>
const handlers = new Map<string, Stage>()
const pending = new WeakMap<Decision, PendingEffect[]>()

function key(name: Name) { return name.effect + ':' + name.stage }
function register<T extends Stage>(entry: T): T {
  if (handlers.has(key(entry))) throw Error('Duplicate effect stage ' + key(entry))
  handlers.set(key(entry), entry)
  return entry
}

export function after<D extends object, A, T>(
  effect: string, stage: string, resolve: (data: D, result: A) => Flow<T>, cleanup?: (data: D) => void,
): Handler<D, A, T> {
  return register({ effect, stage, resolve, cleanup })
}

export function question<D extends object>(effect: string, stage: string, open: (data: D) => Decision): Question<D, false>
export function question<D extends object>(effect: string, stage: string, open: (data: D) => Decision, selection: true): Question<D, true>
export function question<D extends object>(
  effect: string, stage: string, open: (data: D) => Decision, selection = false,
): Question<D> {
  return register({ effect, stage, open, selection })
}

export function pendingFor(decision: Decision): PendingEffect[] {
  const effects = pending.get(decision)
  if (!effects?.length) throw Error('Missing pending effect')
  return effects
}

export function request<D extends object>(prompt: Question<D, false>, data: D): Flow<number>
export function request<D extends object>(prompt: Question<D, true>, data: D): Flow<Selection>
export function* request<D extends object>(prompt: Question<D>, data: D): Flow<number | Selection> {
  const decision = prompt.open(data)
  const { effect, stage } = prompt
  pending.set(decision, [{ effect, stage, data }])
  const index = yield decision
  return prompt.selection ? { decision, index } : index
}

// Each caller only retains what must happen after its child resolves. The
// innermost entry is the current question. All later entries consume the
// previous result in order, including any enclosing resource scopes.
export function* follow<D extends object, A, T>(
  child: Flow<A>, handler: Handler<D, A, T>, data: D,
): Flow<T> {
  let step: IteratorResult<Decision, A>
  try {
    step = child.next()
    while (!step.done) {
      const { effect, stage } = handler
      pendingFor(step.value).push({ effect, stage, data })
      step = child.next(yield step.value)
    }
  } finally {
    handler.cleanup?.(data)
  }
  return yield* handler.resolve(data, step.value)
}

function questionFor(first: PendingEffect) {
  const prompt = first && handlers.get(key(first))
  if (!prompt || !('open' in prompt)) throw Error('Unknown pending question')
  return prompt
}

function handlerFor(effect: PendingEffect) {
  const handler = handlers.get(key(effect))
  if (!handler || !('resolve' in handler)) throw Error('Unknown pending effect ' + key(effect))
  return handler
}

// Check the whole chain before opening the question. A valid menu with a
// missing parent effect would otherwise let a player make an unusable move.
export function restoreQuestion(effects: PendingEffect[]): Decision {
  const [first, ...rest] = effects
  const prompt = questionFor(first)
  for (const effect of rest) handlerFor(effect)
  const decision = prompt.open(first.data)
  pending.set(decision, effects)
  return decision
}

// Both live and cold games answer the offered question directly. Keep no
// iterator between inputs. When a handler asks another question, its own
// stages run before any outstanding work from the original decision.
export function answerQuestion(decision: Decision, index: number): IteratorResult<Decision, void> {
  const effects = pendingFor(decision)
  let result: unknown = questionFor(effects[0]).selection ? { decision, index } : index
  let next = 1
  try {
    while (next < effects.length) {
      const entry = effects[next++]
      const handler = handlerFor(entry)
      handler.cleanup?.(entry.data)
      const step = handler.resolve(entry.data, result).next()
      if (!step.done) {
        pendingFor(step.value).push(...effects.slice(next))
        return step
      }
      result = step.value
    }
  } catch (error) {
    // A terminal result can unwind nested payments, control and access.
    for (const entry of effects.slice(next)) handlerFor(entry).cleanup?.(entry.data)
    throw error
  }
  return { done: true, value: undefined }
}

// A rule can skip an optional cost and continue with the same next stage.
export function resolved(): Flow
export function resolved<T>(value: T): Flow<T>
export function* resolved<T>(value?: T): Flow<T | undefined> { return value }
