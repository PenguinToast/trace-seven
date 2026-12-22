// Browser, Node and the reference server can all load the same decision
// modules. Only a native worker binds the sibling library from its build.
type Kernel = (op: number, words: Float64Array, len: number) => number
const rules = {
  turns: 1, reactions: 3, discard: 4, plan: 5, batch: 6, timeline: 7, command: 8, append: 9, deck: 10,
} as const

// Rust receives a pointer, so only the worker can check that the logical
// slice actually fits the scratch array. Guard before FFI converts to u32.
function checked(call: Kernel): Kernel {
  return (op, words, length) => {
    if ((length >>> 0) !== length || length > words.length) throw RangeError('Invalid engine buffer length')
    return call(op, words, length)
  }
}

function load(path: string) {
  const { dlopen, toBuffer } = process.getBuiltinModule('node:module').createRequire(import.meta.url)('bun:ffi')
  const kernel = { args: ['u32', 'buffer', 'u32'], returns: 'u32' }
  const { symbols } = dlopen(path, {
    trace7_rule: kernel,
    trace7_board_move: { args: ['u32', 'buffer', 'u32', 'u32'], returns: 'i32' },
    trace7_priority: { args: ['u32', 'u32'], returns: 'u32' },
    trace7_turn: { args: ['u32', 'u32', 'f64', 'f64'], returns: 'u32' },
    trace7_draw: { args: ['u32', 'f64', 'f64', 'f64', 'f64'], returns: 'f64' },
    trace7_outcomes: kernel,
    trace7_rule_result: { args: [], returns: 'ptr' },
    trace7_payments: kernel,
    trace7_ai: kernel,
    trace7_breakers: kernel,
    trace7_resources: kernel,
    trace7_run: kernel,
    trace7_actions: kernel,
    trace7_cards: kernel,
    trace7_access: kernel,
    trace7_reactions: kernel,
  })
  function rule<T>(name: keyof typeof rules, input: unknown): T {
    const bytes = Buffer.from(JSON.stringify(input))
    const length = symbols.trace7_rule(rules[name], bytes, bytes.length)
    if (!length) throw Error('Invalid engine input for ' + name)
    // Consume the entire value synchronously before the next rule call.
    return JSON.parse(toBuffer(symbols.trace7_rule_result(), 0, length).toString())
  }
  // Key-only moves and short selections use one reusable buffer. Encode
  // separate slices so no escaping or JSON envelope is needed for the key.
  const scratch = Buffer.alloc(1024)
  function boardMove(runner: boolean, key: string, plan = ''): number {
    const bytes = (key.length + plan.length) * 3 <= scratch.length
      ? scratch : Buffer.allocUnsafe(Buffer.byteLength(key) + Buffer.byteLength(plan))
    const length = bytes.write(key)
    const size = plan ? length + bytes.write(plan, length) : length
    return symbols.trace7_board_move(+runner, bytes, length, size)
  }
  return {
    rule,
    boardMove,
    priority: symbols.trace7_priority as (prompt: number, facts: number) => number,
    turn: symbols.trace7_turn as (at: number, facts: number, hand: number, limit: number) => number,
    draw: symbols.trace7_draw as (corp: number, count: number, extra: number, deck: number, limit: number) => number,
    outcomes: checked(symbols.trace7_outcomes),
    payments: checked(symbols.trace7_payments),
    ai: checked(symbols.trace7_ai),
    breakers: checked(symbols.trace7_breakers),
    resources: checked(symbols.trace7_resources),
    run: checked(symbols.trace7_run),
    actions: checked(symbols.trace7_actions),
    cards: checked(symbols.trace7_cards),
    access: checked(symbols.trace7_access),
    reactions: checked(symbols.trace7_reactions),
  }
}

const api = typeof process !== 'undefined' && process.versions?.bun && process.env.TRACE7_NATIVE_ENGINE
  ? load(process.env.TRACE7_NATIVE_ENGINE) : undefined
export const native = api?.rule
export const nativeValidDeck = api && ((deck: unknown) => api.rule<boolean>('deck', deck))
export const nativeBoardMove = api?.boardMove
export const nativePayments = api?.payments
export const nativeAi = api?.ai
export const nativeReactions = api?.reactions
export const nativeDraw = api?.draw
export const nativeOutcomes = api?.outcomes
export const nativeBreakers = api?.breakers
export const nativeResources = api?.resources
export const nativeRun = api?.run
export const nativeActions = api?.actions
export const nativeCards = api?.cards
export const nativeAccess = api?.access
export const nativeTurn = api?.turn
export const nativePriority = api?.priority
