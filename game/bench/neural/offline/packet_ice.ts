/** E1493. Isolated direct damage and one-click ICE, with legal paired
 * Unlimited and Reboot openings. No changes to the training vocabulary.
 */
import assert from 'node:assert/strict'
import type { Deck } from '../../../catalog.ts'
import type { Effect, EncounterSub } from '../../../engine/api.ts'
import { openEngine, printData, replay, workload, type Check } from './catalog_oracle.ts'

const [dir, mode, ...rest] = process.argv.slice(2)
assert.ok(dir && rest.length === (mode === '--audit' ? 1 : 0))
const engine = await openEngine(dir)
const { catalog, registry, ext, lists, Match } = engine
const keys = (x: object) => Object.keys(x).filter(k => Reflect.get(x, k) !== undefined).sort()

function reference(id: string, i: number) {
  const rows = registry[id].subs
  assert.ok(Array.isArray(rows) && typeof rows[i] === 'function')
  return rows[i]
}
const end = reference('ablative_barrier', 0), trash = reference('bloop', 1)
const net = String(reference('tithe', 0)), core = String(reference('bloop', 0))
assert.notEqual(net, core)

// Conditional rows can advertise the same potential damage. Require the
// direct generator body, then check its closed-over amount and source.
function operation(row: Effect) {
  if (row === end) return 'end'
  if (row === trash) return 'trashProgram'
  const kind = String(row) === net ? 'net' : String(row) === core ? 'core' : undefined
  if (!kind) return
  assert.deepEqual(keys(row), ['subEffect'])
  const damage = row.subEffect?.damage
  assert.ok(damage === 1 || (kind === 'net' && (damage === 2 || damage === 3)))
  assert.deepEqual(row.subEffect, kind === 'net' ? { damage } : { core: true, damage })
  const source = {}, calls: unknown[][] = []
  const probe = { *damage(...args: unknown[]) { calls.push(args) } }
  const flow = Reflect.apply(row, undefined, [probe, source])
  assert.ok(flow.next().done)
  assert.deepEqual(calls, [[damage, kind, source]])
  assert.equal(calls[0][2], source)
  return kind + damage
}

// These rows can be avoided despite an identical public damage preview.
for (const id of ['pup', 'mlinzi']) {
  const row = reference(id, 0)
  assert.deepEqual(row.subEffect, { damage: 1 })
  assert.equal(operation(row), undefined)
}

const packets = ext.ids.flatMap(id => {
  if (!catalog.historicalIds.has(id) && !catalog.rebootIds.has(id)) return []
  const d = registry[id], card = printData(catalog.cards[id])
  if (card.type !== 'ice' || !Array.isArray(d.subs) || !d.subs.length) return []
  const click = d.iceBreakCost === -1
  if (keys(d).filter(k => k !== 'ai').join() !== (click ? 'iceBreakCost,subs' : 'subs')) return []
  const subs = d.subs.map(operation)
  if (!subs.every((x): x is string => x !== undefined)) return []
  if (!click && !subs.some(x => x.startsWith('net') || x.startsWith('core'))) return []
  assert.equal(card.subtypes.includes('bioroid'), click, id)
  const index = ext.map.index(id)
  assert.ok(index > 613 && ext.ids[index - 1] === id && card.cost !== null)
  assert.equal(subs.length, card.text.split('\n').filter(s => s.startsWith('[subroutine]')).length)
  return [{ id, card, index, click, subs }]
})
assert.equal(packets.length, 14)
assert.equal(packets.filter(p => p.click).length, 8)
assert.equal(packets.filter(p => catalog.rebootIds.has(p.id)).length, 5)

const copies = (...ids: string[]) => Object.fromEntries(ids.map(id => [id, 3]))
function pair(id: string): [Deck, Deck] {
  const prefix = catalog.rebootIds.has(id) ? 'reboot_' : ''
  const format = prefix ? 'history:reboot-new_normal:' : 'unlimited'
  const corp: Deck = {
    name: 'Packets', side: 'corp', identity: prefix + 'cybernetics_division_humanity_upgraded', format,
    cards: copies('false_lead', 'vanity_project', 'hedge_fund', 'bastion', 'enigma', 'quandary',
      id, 'wall_of_static', 'beanstalk_royalties', 'restructure', 'pad_campaign', 'adonis_campaign',
      'self_destruct_chips', 'cybernetics_court'),
  }
  const runner: Deck = {
    name: 'Rig', side: 'runner', identity: prefix + 'chaos_theory_wunderkind', format,
    cards: copies('daily_casts', 'self_modifying_code', 'sure_gamble', 'access_to_globalsec',
      'akamatsu_mem_chip', 'diesel', 'quality_time', 'corroder', 'mimic',
      ...['dyson_mem_chip', 'cybersolutions_mem_chip', 'public_sympathy', 'borrowed_satellite', 'box_e']
        .map(key => prefix + key), ...prefix ? [] : ['llds_memory_diamond']),
  }
  for (const deck of [corp, runner]) assert.deepEqual(catalog.validate(deck), [], id)
  assert.ok(lists.canPair(corp, runner))
  return [corp, runner]
}

type Packet = typeof packets[number]
const decks = packets.map(p => pair(p.id))
const pairs = decks.flatMap(d => [d, d])
const program = 'self_modifying_code'

// Select only for the opening ICE and Cobra's target. The two paths see
// the identical registration, shuffle and first run.
function opening({ id, subs }: Packet, i: number) {
  const [corp, runner] = decks[i]
  for (let n = 0; n < 120; n++) {
    const seed = 'packet-' + i + '-' + n + '/0'
    const g = new Match(seed, corp, runner, undefined, undefined, false, corp.format)
    if (g.corp.hand.some(p => p.id === id) &&
        (!subs.includes('trashProgram') || g.runner.hand.some(p => p.id === program))) return [seed, seed]
  }
  throw Error('Missing opening for ' + id)
}

// First let the ICE fire. Then use its own ability to break the first
// row (all three remaining clicks for Janus) or decline rez if absent.
function fixture({ id, card, click, subs }: Packet, alternate: boolean): Check {
  const rez = !alternate || click
  const breaks = alternate && click ? (subs.length === 4 ? 3 : 1) : 0
  const stop = rez ? subs.indexOf('end', breaks) : -1
  const fired = subs.map((_, i) => rez && i >= breaks && (stop < 0 || i <= stop))
  const effects = subs.filter((_, i) => fired[i])
  const damage = effects.reduce((n, op) => n + (/^(net|core)/.test(op) ? Number(op.at(-1)) : 0), 0)
  const cores = effects.filter(op => op === 'core1').length
  const target = subs.includes('trashProgram')
  let placed = false, ran = false, offered = false, rezzed = false, after = false
  let clicks = 0, grip = 0, limit = 0, used = 0, exhausted = false
  let active: EncounterSub[] = []
  const initial: string[] = []
  return {
    choose(v) {
      const m = v.actions, corp = v.side === 'corp'
      const install = corp && !placed && m.find(a => a.kind === 'play' && a.id === id && a.server === 'hq')
      const activate = corp && ran && rez && !rezzed && m.find(a => a.kind === 'rez' && a.id === id)
      const setup = !corp && !ran && target && !v.rig.length
      const start = !corp && !ran && (setup ? m.find(a => a.kind === 'play' && a.id === program) :
        v.corp.credits >= card.cost! && m.find(a => a.kind === 'run' && a.server === 'hq'))
      const use = !corp && used < breaks && m.find(a => a.kind === 'runner-ability' && a.id === id)
      const leave = !corp && v.phase === 'movement' && m.find(a => a.kind === 'jack-out')
      return m.indexOf(install || activate || start || use || leave ||
        m.find(a => a.kind === (corp && after ? 'draw' : 'credit')) ||
        m.find(a => a.kind === 'continue') || m[0])
    },
    observe(g, v, selected) {
      const a = v.actions[selected]
      if (a.kind === 'play' && a.id === id) placed = true
      if (a.kind === 'run') {
        assert.ok(placed && !ran && a.server === 'hq', id)
        ran = true
        clicks = g.runner.clicks
        grip = g.runner.hand.length
        limit = g.handSize('runner')
        assert.ok(clicks >= breaks && grip >= damage, id)
        assert.deepEqual(g.rig.map(p => p.id), target ? [program] : [], id)
        initial.push(...[...g.runner.hand, ...g.runner.discard, ...g.rig].map(p => p.id))
      }
      if (v.actions.some(x => x.kind === 'rez' && x.id === id)) offered = true
      if (a.kind === 'rez' && a.id === id) {
        assert.ok(ran && rez && !rezzed, id)
        rezzed = true
      }
      if (g.run?.ice?.id === id && g.run.subs.length && !active.length) {
        assert.ok(rezzed)
        active = [...g.run.subs]
        assert.equal(active.length, subs.length, id)
      }
      if (v.side === 'runner' && v.phase === 'encounter-ice') {
        const available = v.actions.some(x => x.kind === 'runner-ability' && x.id === id)
        assert.equal(available, click && v.runner.clicks > 0, id)
        if (click && !v.runner.clicks) exhausted = true
      }
      if (a.kind === 'runner-ability' && a.id === id) used++
      if (ran && !after && (!g.run || g.run.phase === 'movement')) {
        after = true
        assert.equal(!g.run, stop >= 0, id)
        assert.equal(rezzed, rez, id)
        assert.equal(used, breaks, id)
        assert.equal(g.runner.clicks, clicks - breaks, id)
        assert.deepEqual(active.map(s => s.broken), rez ? subs.map((_, i) => i < breaks) : [], id)
        assert.deepEqual(active.map(s => s.fired), rez ? fired : [], id)
        assert.equal(g.runner.hand.length, grip - damage, id)
        assert.equal(g.runner.core, cores, id)
        assert.equal(g.handSize('runner'), limit - cores, id)
        assert.deepEqual(g.rig.map(p => p.id), target && !rez ? [program] : [], id)
        const remaining = [...g.runner.hand, ...g.runner.discard, ...g.rig].map(p => p.id)
        assert.deepEqual(remaining.sort(), initial.sort(), id)
      }
    },
    finish(g) {
      assert.ok(placed && ran && offered && after && g.winner === 'runner', id)
      assert.equal(exhausted, breaks === 3, id)
    },
  }
}

if (mode === '--catalog') console.log(JSON.stringify({ packets }))
else if (mode === '--decks') console.log(JSON.stringify(workload(pairs)))
else if (mode === '--audit') console.log(JSON.stringify(await replay(engine, pairs, { auditPath: rest[0] })))
else if (mode === '--tapes') console.log(JSON.stringify(await replay(engine, pairs, {
  seeds: packets.flatMap(opening), start: i => fixture(packets[Math.floor(i / 2)], i % 2 === 1),
})))
else throw Error('Expected --catalog, --decks, --tapes or --audit PATH.json')
