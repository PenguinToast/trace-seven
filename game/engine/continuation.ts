// The compiler generates ordinary TypeScript switch bodies. This is the
// server's data-backed implementation of the TypeScript generator protocol.
// Only deployed functions can be invoked. A save contains no executable code.
type Code = (...args: any[]) => any
type Scope = Record<string, unknown>
type Recipe = { name: string; scopes: Scope[]; keys: string[][] }
const factories = new Map<string, {factory: Code; keys: string[][]}>()
const recipes = new WeakMap<Code, Recipe>()
export const types = new Map<string, Code>()
export const names = new Map<Code, string>()
export function registerType(name: string, ctor: Code) {
  types.set(name, ctor)
  names.set(ctor, name)
}
export function register(name: string, factory: Code, keys: string[][] = []) {
  if (factories.has(name)) throw Error('Duplicate rule ' + name)
  factories.set(name, { factory, keys })
}
export function bind(name: string, ...scopes: Scope[]): Code {
  const registered = factories.get(name)
  if (!registered) throw Error('Unknown suspended rule ' + name)
  const { factory, keys } = registered
  const fn: Code = factory(...scopes)
  recipes.set(fn, { name, scopes, keys })
  return fn
}
export function recipe(fn: Code) {
  const r = recipes.get(fn)
  if (!r) throw Error('Unregistered rule ' + fn.name)
  return r
}

type Op = [number, any?]
type Handler = [number, number, number, number]

// A yield* keeps its child, including any pending finally blocks. Each
// frame owns its instruction pointer and locals, even on recursive calls.
export class Machine {
  receiver: unknown
  body: Code
  child?: Iterator<unknown>
  label = 0
  trys: Handler[] = []
  ops: Op[] = []
  private input?: Op
  constructor(receiver: unknown, body: Code) {
    this.receiver = receiver
    this.body = body
  }
  [Symbol.iterator]() { return this }
  next(value?: unknown) { return this.step([0, value]) }
  throw(value: unknown) { return this.step([1, value]) }
  return(value: unknown) { return this.step([2, value]) }
  sent() {
    if (this.input![0] & 1) throw this.input![1]
    return this.input![1]
  }
  private step(op: Op): IteratorResult<unknown> {
    while (this.label >= 0) {
      try {
        if (this.child) {
          const result = op[0] === 2 ? this.child.return?.(op[1])
            : op[0] ? this.child.throw?.(op[1]) : this.child.next(op[1])
          if (result && !result.done) return result
          this.child = undefined
          if (result) op = [op[0] & 2, result.value]
        }
        const trap = this.trys.at(-1)
        switch (op[0]) {
          case 0: case 1: this.input = op; break
          case 4: this.label++; return { done: false, value: op[1] }
          case 5: this.label++; this.child = op[1]; op = [0]; continue
          case 7: op = this.ops.pop()!; this.trys.pop(); continue
          default:
            if (!trap && (op[0] === 6 || op[0] === 2)) {
              this.label = -1
              continue
            }
            if (op[0] === 3 && (!trap || (op[1] > trap[0] && op[1] < trap[3]))) {
              this.label = op[1]
            } else if (trap && op[0] === 6 && this.label < trap[1]) {
              this.label = trap[1]
              this.input = op
            } else if (trap && this.label < trap[2]) {
              this.label = trap[2]
              this.ops.push(op)
            } else {
              if (trap?.[2]) this.ops.pop()
              this.trys.pop()
              continue
            }
        }
        op = this.body.call(this.receiver, this)
      } catch (error) {
        this.child = undefined
        op = [6, error]
      } finally {
        this.input = undefined
      }
    }
    if (op[0] & 5) throw op[1]
    return { done: true, value: op[0] ? op[1] : undefined }
  }
}

export function generator(receiver: unknown, body: Code) { return new Machine(receiver, body) }

// Keep a reference to a live array, including additions during iteration.
// Set and Map loops use insertion order and an explicit cursor.
class Cursor {
  values: unknown[]
  index = 0
  constructor(values: unknown[]) { this.values = values }
  next() {
    return this.index < this.values.length ? { value: this.values[this.index++], done: false } : { done: true }
  }
}
export function values(items: any) {
  if (Array.isArray(items)) return new Cursor(items)
  if (items instanceof Set || items instanceof Map || typeof items === 'string') return new Cursor(Array.from(items as Iterable<unknown>))
  return items[Symbol.iterator]()
}

registerType('frame', Machine as unknown as Code)
registerType('cursor', Cursor as unknown as Code)
