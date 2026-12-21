/** E1180. Static porting inventory. Run with Bun from the research game directory:
 * bun --no-env-file --no-install bench/neural/offline/catalog_gaps.ts MAIN_GAME [--rows]
 * Membership, callback identity and declared parameters guide differential testing.
 * Nothing here authorizes native play or executes an effect or condition.
 */
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync, realpathSync } from 'node:fs'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { cards as frozen } from '../../../catalog.ts'
import { registry as old } from '../../../registry.ts'
import { reactionRegistry } from '../../rust/reactions_registry.ts'
import { expanded } from './expanded_catalog.ts'

const intrinsic = ['access', 'empty', 'install', 'encounter', 'rez', 'score', 'steal', 'trash'] as const
const flags = ['faceup', 'stolenActive', 'oncePerTrash', 'paidPrevention'] as const
type Rule = (typeof old)[string] & { inactiveTriggers?: Record<string, string[]> }
const keys = (o: object = {}) => Object.keys(o).filter(k => Reflect.get(o, k) !== undefined).sort()
const hash = (data: unknown) => createHash('sha256').update(JSON.stringify(data)).digest('hex')

function counts(names: string[]) {
  const bins = new Map<string, number>()
  for (const key of names) bins.set(key, (bins.get(key) ?? 0) + 1)
  return Object.fromEntries([...bins.keys()].sort().map(k => [k, bins.get(k)!]))
}

// The snapshot imported in src/reactions/registry.rs also includes source
// exceptions, predicates and intrinsic effects. Never infer them from text.
function membership(d: Rule) {
  return {
    intrinsic: intrinsic.filter(k => d[k]), flags: flags.filter(k => d[k]),
    on: keys(d.on), when: keys(d.when), persistent: [...d.persistent?.on ?? []].sort(),
    discard: [...d.discardTriggers ?? []].sort(), inactive: d.inactiveTriggers ?? {},
  }
}

function shape(d: Rule) {
  return keys(d).flatMap(k => k === 'when' || k === 'on' || k === 'mod'
    ? keys(d[k]).map(name => k + '.' + name) : [k])
}

// Body text is only a review signal within one runtime. Equal bodies can
// close over different data, and helper implementations can change.
function bodies(d: Rule) {
  const body = (fx: unknown) => {
    assert.equal(typeof fx, 'function')
    return hash(Function.prototype.toString.call(fx).replaceAll('\r\n', '\n'))
  }
  return Object.fromEntries([
    ...intrinsic.filter(k => d[k]).map(k => [k, body(d[k])]),
    ...(['on', 'when'] as const).flatMap(k => keys(d[k]).map(e => [k + '.' + e, body(d[k]![e])])),
  ])
}

// Only a stand-alone five-field breaker can feed a simple Interface table.
// A conditional fee, a persistent pump, an extra ability or a positional
// restriction still needs a separate implementation.
function fixedInterface(d: Rule) {
  const b = d.breaker
  if (!b || keys(d).join() !== 'breaker' || keys(b).join() !== 'breakCost,breaks,pump,pumpCost,type') return
  if ([b.breakCost, b.breaks, b.pumpCost, b.pump].every(n => typeof n === 'number' && Number.isSafeInteger(n)))
    return { type: b.type, fee: b.breakCost, batch: b.breaks, pumpCost: b.pumpCost, boost: b.pump }
}

const [dir, flag, ...rest] = process.argv.slice(2)
assert.ok(dir && (!flag || flag === '--rows') && !rest.length)
const root = realpathSync(dir)
const load = (file: string) => import(pathToFileURL(resolve(root, file)).href)
const catalog = await load('catalog.ts')
const { map, ids, doc } = expanded(catalog)
const { registry }: { registry: Record<string, Rule> } = await load('registry.ts')
const { baseDesign }: { baseDesign: (id: string) => string } = await load('reboot.ts')
const rebootDeclarations = new Set<string>()
for (const name of ['corp', 'runner', 'corpPatches', 'runnerPatches']) {
  const module = await load('engine/cards/reboot/' + name + '.ts')
  const key = name === 'corp' ? 'rebootCorp' : name === 'runner' ? 'rebootRunner' : name
  for (const id of keys(module[key])) {
    assert.ok(catalog.rebootIds.has(id) && !rebootDeclarations.has(id))
    rebootDeclarations.add(id)
  }
}
const snapshot = reactionRegistry()
const readRust = (file: string) => readFileSync(new URL('../../rust/' + file, import.meta.url), 'utf8')
assert.deepEqual(snapshot, JSON.parse(readRust('reactions_registry.json')))
const modern = ids.slice(0, snapshot.count)
assert.deepEqual(modern, Object.keys(frozen).sort())
const events = new Set(Object.keys(snapshot.on))
const listener = readRust('src/reactions.rs').match(/fn listener_event\(event: &str\) -> bool \{([^}]+)\}/)
assert.ok(listener && readRust('src/reactions/registry.rs').includes('!super::listener_event(event) && event != "beforeDamage"'))
assert.deepEqual(new Set(['beforeDamage', ...Array.from(listener[1].matchAll(/"(\w+)"/g), m => m[1])]), events)

const changed = modern.flatMap(id => {
  const a = old[id], b = registry[id]
  assert.deepEqual(membership(b), membership(a), 'Review native reaction registration for ' + id)
  assert.equal(catalog.cards[id].copies, frozen[id].copies)
  const left = shape(a), right = shape(b)
  const added = right.filter(k => !left.includes(k)), removed = left.filter(k => !right.includes(k))
  const previous = bodies(a), current = bodies(b)
  const callbacks = keys(previous).filter(k => current[k] !== previous[k])
  return added.length || removed.length || callbacks.length ? [{ id, added, removed, callbacks }] : []
})
const known = new Set(modern.flatMap(id => shape(registry[id])))
const arrows = new Map<unknown, string[]>()
for (const id of modern) {
  const fx = registry[id].subs
  if (Array.isArray(fx)) fx.forEach((f, i) => arrows.set(f, [...arrows.get(f) ?? [], id + '#' + (i + 1)]))
}

const rows = ids.slice(snapshot.count).map(id => {
  const d = registry[id], c = catalog.cards[id], base = baseDesign(id)
  assert.ok(d && map.index(id) > modern.length)
  const source = catalog.historicalIds.has(id) ? 'historical'
    : rebootDeclarations.has(id) ? base === id ? 'rebootOriginal' : 'rebootPatch' : 'rebootInherited'
  if (source === 'rebootInherited') {
    assert.notEqual(base, id)
    assert.deepEqual(d, registry[base], 'Review inherited rule ' + id)
  }
  const fields = shape(d), reactions = membership(d)
  const extra = fields.filter(k => !known.has(k))
  const newEvents = reactions.on.filter(e => !events.has(e))
  const subRows = Array.isArray(d.subs) ? d.subs.map(fx => arrows.get(fx) ?? []) : undefined
  if (subRows) assert.equal(subRows.length, c.text.split('\n').filter((s: string) => s.startsWith('[subroutine]')).length, id)
  const fixed = fixedInterface(d)
  const candidate = !keys(d).length ? 'emptyDefinition'
    : fixed ? 'fixedBreaker'
    : keys(d).join() === 'subs' && subRows?.length && subRows.every(refs => refs.length) ? 'sharedArrowsOnly'
    : 'review'
  return { id, index: map.index(id), side: c.side, type: c.type, source, base, fields, extra, reactions,
    newEvents, subRows, fixed, candidate }
})
function summary(group: typeof rows) {
  const listeners = group.flatMap(x => x.reactions.on), missing = group.flatMap(x => x.newEvents)
  return {
    prints: group.length, bySource: counts(group.map(x => x.source)), bySide: counts(group.map(x => x.side)),
    byCandidate: counts(group.map(x => x.candidate)), withNewFields: group.filter(x => x.extra.length).length,
    listenerPrints: group.filter(x => x.reactions.on.length).length, listeners: listeners.length,
    newWindows: new Set(missing).size, newListeners: missing.length, newWindowPrints: group.filter(x => x.newEvents.length).length,
    inactive: group.filter(x => keys(x.reactions.inactive).length).map(x => x.id),
  }
}
const report = {
  native: { prints: modern.length, listenerEvents: events.size, listeners: Object.values(snapshot.on).flat().length,
    registry: hash(snapshot), changedSurface: changed.filter(x => x.added.length || x.removed.length).length,
    changedBeyondHints: changed.filter(x => [...x.added, ...x.removed].some(k => k !== 'ai' && k !== 'runnerPayoff')).length,
    changedReactionBodies: changed.filter(x => x.callbacks.length).map(x => x.id) },
  added: summary(rows), historical: summary(rows.filter(x => x.source === 'historical')),
  reboot: summary(rows.filter(x => x.source !== 'historical')), windows: counts(rows.flatMap(x => x.newEvents)),
  inventory: hash({ changed, rows }),
}
assert.equal(report.historical.prints, doc.historical.length)
assert.equal(report.reboot.prints, doc.reboot.length)
console.log(JSON.stringify(flag ? { ...report, changed, rows } : report))
