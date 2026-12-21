/** Additional numeric ice and prints with no runtime definition.
 * bun --no-env-file --no-install bench/neural/offline/catalog_vanilla.ts MAIN_GAME --catalog
 */
import assert from 'node:assert/strict'
import type { Action, View } from '../../../types.ts'
import type { Deck } from '../../../catalog.ts'
import { openEngine, printData, workload, replay, type Check } from './catalog_oracle.ts'

const [dir, mode, ...rest] = process.argv.slice(2)
assert.ok(dir && rest.length === (mode === '--audit' ? 1 : 0))
const engine = await openEngine(dir)
const { catalog, registry, ext, lists } = engine

// Require the *same function object* as an existing reference subroutine.
// The printed words alone cannot identify an effect or its parameters.
const operations = new Map<unknown, string>()
for (const [name, id, row] of [
  ['end_run', 'ablative_barrier', 0],
  ['lose_click', 'm_i_c', 0],
  ['trash_program', 'bloop', 1],
  ['return_to_grip', 'f2p', 0],
] as const) {
  const fx = registry[id].subs
  assert.ok(Array.isArray(fx) && typeof fx[row] === 'function' && !operations.has(fx[row]))
  operations.set(fx[row], name)
}
const vanilla = ext.ids.flatMap(id => {
  if (!catalog.historicalIds.has(id) && !catalog.rebootIds.has(id)) return []
  const d = registry[id], fields = Object.keys(d).filter(k => Reflect.get(d, k) !== undefined)
  const card = printData(catalog.cards[id])
  const subs: string[] = []
  if (fields.length) {
    if (fields.join() !== 'subs' || !Array.isArray(d.subs) || !d.subs.length ||
        !d.subs.every(sub => operations.has(sub))) return []
    assert.equal(card.type, 'ice')
    subs.push(...d.subs.map(s => operations.get(s)!))
    assert.equal(subs.length, card.text.split('\n').filter(s => s.startsWith('[subroutine]')).length)
  } else assert.ok(card.type === 'identity' || card.type === 'agenda')
  return [{ id, index: ext.map.index(id), card, subs }]
})
assert.equal(vanilla.length, 20)
assert.equal(vanilla.filter(b => b.subs.length).length, 14)

// Use only the 613-print prefix besides the target of each trial.
type Print = typeof vanilla[number]
function pair(target: Print, synthetic: boolean): [Deck, Deck] {
  const { id, card } = target
  const a = lists.library['spar-hb'], b = lists.library['spar-anarch']
  const label = synthetic ? 'Synthetic mixed Reboot' : 'Unlimited'
  const corp: Deck = { name: label + ' defense', format: 'unlimited', side: 'corp',
    identity: card.type === 'identity' && card.side === 'corp' ? id : a.identity,
    cards: { ...a.cards, seamless_launch: 3 } }
  for (const k of ['n_pot', 'spin_doctor', 'predictive_planogram', 'hansei_review']) delete corp.cards[k]
  if (card.type === 'ice') corp.cards[id] = 3
  else {
    corp.cards.predictive_planogram = 3
    if (card.type === 'agenda') {
      corp.cards[id] = 1
      corp.cards.project_ingatan = 1
    } else if (card.side === 'corp') {
      corp.cards.orbital_superiority = 2
      corp.cards.n_pot = 2
    }
  }
  const runner: Deck = { name: label + ' rig', format: 'unlimited', side: 'runner',
    identity: card.side === 'runner' ? id : b.identity, cards: { ...b.cards, leech: 3 } }
  delete runner.cards.mutual_favor
  if (card.side === 'runner') {
    runner.cards = { daily_casts: 3, dreamnet: 3, jailbreak: 3, matryoshka: 3, mayfly: 3,
      overclock: 3, rejig: 3, side_hustle: 3, smartware_distributor: 3, sure_gamble: 3,
      t400_memory_diamond: 3, valentina_ferreira_carvalho: 3, verbal_plasticity: 3,
      echelon: 3, unity: 3 }
    if (id === 'sunny_lebeau_security_specialist') Object.assign(runner.cards, { gauss: 3, leech: 2 })
    else Object.assign(runner.cards, { unity: 2, carmen: 1 })  // Professor's free first program
  }
  const result: [Deck, Deck] = [corp, runner]
  if (synthetic) {
    // Reboot has no eligible agenda in this subset. Change exactly one
    // legal print to its Reboot counterpart, retaining the full edition ID.
    const base = id.slice('reboot_'.length)
    assert.ok(id.startsWith('reboot_') && catalog.historicalIds.has(base))
    assert.ok(!catalog.cards[id].formats.includes('unlimited'))
    assert.equal(catalog.validate(card.side === 'corp' ? corp : runner).length, 1)
    const original = vanilla.find(b => b.id === base)!
    assert.ok(original)
    const expected = pair(original, false)
    for (const [i, deck] of result.entries()) {
      const legal = { ...deck, cards: { ...deck.cards }, name: expected[i].name }
      if (legal.identity === id) legal.identity = base
      if (legal.cards[id]) {
        legal.cards[base] = legal.cards[id]
        delete legal.cards[id]
      }
      assert.deepEqual(legal, expected[i])
    }
  } else for (const deck of result) assert.deepEqual(catalog.validate(deck), [], id + ' ' + deck.side)
  assert.ok(lists.canPair(corp, runner))
  return result
}

// The scripted fixtures choose a deterministic opening with the test card
// and, for targeted subroutines, actual installed programs to affect.
const openings: Record<string, number> = {
  bastion: 2, battlement: 0, custom_biotics_engineered_for_success: 0, enigma: 1, hourglass: 1,
  quandary: 0, rainbow: 0, reboot_custom_biotics_engineered_for_success: 0, reboot_hourglass: 0,
  reboot_rainbow: 1, reboot_rototurret: 0, reboot_the_professor_keeper_of_knowledge: 0,
  rototurret: 7, sandman: 1, spiderweb: 4, sunny_lebeau_security_specialist: 0,
  the_professor_keeper_of_knowledge: 0, vanilla: 1, vanity_project: 5, wall_of_static: 5,
}
assert.deepEqual(vanilla.map(x => x.id), Object.keys(openings).sort())

function fixture({ id, card, subs }: Print): Check {
  const ice = card.type === 'ice', agenda = card.type === 'agenda'
  const targets = subs.filter(x => x === 'trash_program' || x === 'return_to_grip').length
  const lose = subs.filter(x => x === 'lose_click').length
  const stop = subs.indexOf('end_run')
  let placed = false, ran = false, scored = false, rezzed = false
  let active: { broken: boolean, fired: boolean }[] = []
  let after = false, runnerClicks = 0
  const prior: string[] = [], installed: string[] = []
  return {
    choose(v: View) {
      const m = v.actions, corp = v.side === 'corp'
      let a: Action | undefined
      if (agenda && corp) a = m.find(x => x.kind === 'score' && x.id === id)
      if (ice && corp && ran) a = m.find(x => x.id === id && x.kind === 'rez')
      if (v.phase === 'action') {
        if (corp && (ice || agenda) && !placed)
          a ??= m.find(x => x.id === id && (!ice || x.server === 'hq'))
        if (corp && agenda && placed && !scored)
          a ??= m.find(x => x.id === id && x.kind === 'advance')
        if (!corp && ice && !ran) {
          if (v.rig.length < targets) a ??= m.find(x => x.kind === 'play' && x.id &&
            catalog.cards[x.id].type === 'program' && Number(catalog.cards[x.id].cost) <= 1)
          else a ??= m.find(x => x.kind === 'run' && x.server === 'hq')
        }
        const ready = ice ? ran : !agenda || scored
        a ??= m.find(x => x.kind === (corp && ready ? 'draw' : 'credit'))
      }
      // Keep the first program on optional install trash to exercise both bounces.
      if (!corp && !ran && v.phase === 'choice') a ??= m.find(x => x.kind === 'choice' && !x.id)
      if (!corp && v.phase === 'movement') a ??= m.find(x => x.kind === 'jack-out')
      return m.indexOf(a ?? m.find(x => x.kind === 'continue') ?? m[0])
    },
    observe(g, v, selected) {
      const a = v.actions[selected]
      if (a.id === id && v.side === 'corp') {
        if (a.kind === 'score') scored = true
        else if (a.kind === 'rez') rezzed = true
        else if (v.phase === 'action') placed = true
      }
      const destination = subs.includes('trash_program') ? g.runner.discard : g.runner.hand
      if (a.kind === 'run') {
        assert.ok(ice && placed && !ran, id)
        ran = true
        prior.push(...destination.map(p => p.id))
        installed.push(...g.rig.map(p => p.id))
        assert.equal(installed.length, targets, id)
        runnerClicks = g.runner.clicks
        assert.ok(runnerClicks >= lose)
      }
      if (g.run?.ice?.id === id && g.run.subs.length && !active.length) {
        active = [...g.run.subs]
        assert.equal(active.length, subs.length, id)
      }
      if (ice && !after && active.length && (!g.run || g.run.phase === 'movement')) {
        after = true
        assert.equal(!g.run, stop >= 0, id)
        assert.deepEqual(active.map(s => s.fired), subs.map((_, i) => stop < 0 || i <= stop), id)
        assert.ok(active.every(s => !s.broken), id)
        assert.equal(g.runner.clicks, runnerClicks - lose, id)
        // A hidden-zone entry intentionally refreshes a copy's public handle.
        if (targets) {
          assert.equal(g.rig.length, 0, id)
          assert.deepEqual(destination.map(p => p.id).sort(), prior.concat(installed).sort(), id)
        }
      }
    },
    finish(g) {
      if (ice) assert.ok(placed && ran && rezzed && after, id)
      else if (agenda) {
        assert.ok(scored && g.corp.scored.some(p => p.id === id))
        assert.equal(g.corp.points, card.points)
      } else assert.equal(g[card.side].identity.id, id)
    },
  }
}

if (mode === '--catalog') console.log(JSON.stringify({ vanilla }))
else {
  const synthetic = mode === '--scenarios'
  const pool = synthetic ? catalog.rebootIds : catalog.historicalIds
  const targets = vanilla.filter(b => pool.has(b.id))
  assert.equal(targets.length, synthetic ? 5 : 15)
  const pairs = targets.map(b => pair(b, synthetic))
  if (mode === '--decks') console.log(JSON.stringify(workload(pairs)))
  else if (mode === '--audit') console.log(JSON.stringify(await replay(engine, pairs, { auditPath: rest[0] })))
  else if (mode === '--tapes' || synthetic) {
    const seeds = targets.map(b => 'e1185-' + b.id + '-' + openings[b.id] + '/0')
    console.log(JSON.stringify(await replay(engine, pairs, { seeds, start: i => fixture(targets[i]) })))
  } else throw Error('Expected --catalog, --decks, --tapes, --scenarios or --audit PATH.json')
}
