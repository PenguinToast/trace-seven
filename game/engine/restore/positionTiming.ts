import { stops } from '../timing.ts'
import {
  type Codec, type Wire, type Data, bool, count, either, expect, integer, list, literal, shape, side, string, textOr,
} from './positionSchema.ts'

// Comparison keys are private to the running rules.
// Store the player's actual selection, including any agreed price. The
// enclosing plan already identifies the side and timing window.
const playFields = {
  card: string, id: string, target: string, server: string, dynamic: string, mode: textOr(integer),
}
const priced = shape({ kind: string }, { ...playFields, credits: integer, clicks: integer, terms: string })
const plan = shape({
  side, window: literal(...Object.keys(stops)), when: literal('continue', 'pass', 'rez', 'act', 'resolve'),
  quote: string, choice: either(v => typeof v === 'string', literal('ask', 'pass'), priced),
}, { ice: string, followUp: literal(true) })
const request = shape({ side }, { choice: priced })

function play(key: string) {
  const [side, , , , kind, card, id, target, server, dynamic, mode] = JSON.parse(key)
  return { side, kind, card: card ?? undefined, id: id ?? undefined, target: target ?? undefined,
    server: server ?? undefined, dynamic: dynamic ?? undefined, mode: mode ?? undefined }
}
function keyFor(side: string, p: Data, window?: string) {
  const phase = window === 'inward' ? 'movement' : window ?? 'response'
  return JSON.stringify([side, phase, window, null, p.kind, p.card, p.id, p.target, p.server, p.dynamic, p.mode])
}
function liveChoice(p: Data) {
  const c = p.choice
  if (!c || typeof c === 'string') return c
  return JSON.stringify([keyFor(p.side, c, p.window ?? 'response'), c.credits, c.clicks, ...(c.terms ? [c.terms] : [])])
}
function selection<T>(schema: Codec<T>): Codec<T> {
  return {
    write(p) {
      if (!p.choice || p.choice === 'pass' || p.choice === 'ask') return schema.write(p)
      const [id, credits, clicks, terms] = JSON.parse(p.choice)
      const choice = { ...play(id), terms, credits: credits ?? undefined, clicks: clicks ?? undefined }
      const row = schema.write({ ...p, choice })
      expect(liveChoice(row as Data) === p.choice, 'response identity')
      return row
    },
    read(value) {
      const p = schema.read(value)
      if (p.choice) p.choice = liveChoice(p)
      return p
    },
  }
}
export const prepared = selection(plan)
export const responseRequest = selection(request)

// A pass can cover a changing set of public opportunities. These are the
// original comparison facts, even when the current board has since changed.
const declined = shape({ side, kind: string }, playFields)
const install = shape({ source: string, targets: list(string), costWaived: bool })
const context = shape({
  grip: count, stack: count, tags: count, core: count, runnerCredits: integer, corpCredits: integer,
  hq: integer, runner: list(shape({ card: string, power: integer, muted: bool })), corp: list(string),
  drew: bool, removedTags: bool,
})
const pass = shape({ turn: count, declined: list(declined) }, {
  purge: literal(true), emergencyUses: list(count), installs: list(install), context, generation: count,
})
function publicFacts(key: string) {
  const [grip, stack, tags, core, runnerCredits, corpCredits, hq, active, corp, drew, removedTags] = JSON.parse(key)
  const runner = active.map(([card, power, muted]: [string, number, boolean]) => ({ card, power, muted }))
  return { grip, stack, tags, core, runnerCredits, corpCredits, hq, runner, corp, drew, removedTags }
}
function livePass(p: Wire<typeof pass>) {
  const ids = p.declined.map(a => keyFor(a.side, a))
  for (const n of p.emergencyUses ?? []) ids.push('cash/' + n)
  for (const i of p.installs ?? []) ids.push(JSON.stringify([i.source, i.targets, i.costWaived]))
  ids.sort()
  if (p.purge) ids.push('purge')
  const key = JSON.stringify([p.turn, ids])
  const c = p.context
  if (!c) {
    expect(p.generation === undefined, 'pass generation')
    return key
  }
  const context = JSON.stringify([c.grip, c.stack, c.tags, c.core, c.runnerCredits, c.corpCredits, c.hq,
    c.runner.map(a => [a.card, a.power, a.muted]), c.corp, c.drew, c.removedTags])
  return { key, context, ...(p.generation !== undefined && { generation: p.generation }) }
}
export const responsePass: Codec<false | Wire<typeof pass>> = {
  write(value) {
    if (value === '') return false
    const simple = typeof value === 'string'
    const [turn, ids] = JSON.parse(simple ? value : value.key)
    const row: Wire<typeof pass> = { turn, declined: [] }
    for (const id of ids) {
      if (id === 'purge') row.purge = true
      else if (id.startsWith('cash/')) (row.emergencyUses ??= []).push(Number(id.slice(5)))
      else {
        const [source, targets, costWaived] = JSON.parse(id)
        if (Array.isArray(targets)) (row.installs ??= []).push({ source, targets, costWaived })
        else row.declined.push(play(id))
      }
    }
    if (!simple) {
      row.context = publicFacts(value.context)
      row.generation = value.generation
    }
    const saved = pass.write(row)
    const restored = livePass(saved)
    expect(typeof restored === 'string' ? restored === value :
      restored.key === value.key && restored.context === value.context, 'pass identity')
    return saved
  },
  read: value => value === false ? '' : livePass(pass.read(value)),
}
