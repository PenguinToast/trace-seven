import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { english } from '../../engine/messages.ts'
import { packBoard } from '../../engine/playback.ts'
import { restoreView } from '../../engine/recordedMessages.ts'
import { checkStoredBoard } from '../../engine/replayBoard.ts'
import { nextHeist, offers, planHeist, type Heist, type Site } from '../../heist/model.ts'
import { probeHost } from '../../heist/rules.ts'
import { gridShift, gridStrength, nextChoices } from '../../heist/routes.ts'
import { centralCredits, probeCredits, probeRefund, type System } from '../../heist/systems.ts'
import type { Decision } from '../../engine/api.ts'
import { add, exercise, install, live, pass, pick, start, step, use } from '../rulings/corpRulingsHelpers.ts'

// Deterministic central accesses. Neither starter identity adds a trigger.
function match(heist: Heist) {
  const corp = { ...decks['starter-corp'], cards: { palisade: 40 }, format: 'open' }
  const runner = { ...decks['starter-runner'], cards: { sure_gamble: 30 }, format: 'open' }
  const g = new Match('systems', corp, runner, { heist, setup: {} })
  if (heist.job === 'hq') start(g)
  return g
}

function finale(systems: Partial<Record<System, Site['result']>>) {
  const first = planHeist('swift', 1, 1)
  const sites = Object.entries(systems).map(([system, result], i) =>
    ({ ...first.sites![i], system: system as System, result }))
  return match({ ...first, job: 'hq', stage: 4, sites })
}

function endTurn(g: Match) {
  const side = g.active
  while (!g.winner && g.active === side) {
    const v = g.project(g.actingSeat)
    const a = v.actions.find(o => ['end-turn', 'continue'].includes(o.kind)) ?? v.actions[0]
    g.apply(v.side, a.key)
  }
}

const used = (g: Match) => g.project('runner').heist!.systems!.used

test('A finale separates the grid and the printed ability for each copy without identifying hidden ice', () => {
  const first = planHeist('swift', 1, 5)
  const second = nextHeist(first, offers(first)[0])
  const site = nextChoices(second).find(s => s.grid === 'barrier')!
  const third = nextHeist(second, offers(second)[0], undefined, site.job)
  const g = match(nextHeist(third, site.loot))
  const rd = live(g, 'scatter_field', 'rd'), hq = live(g, 'scatter_field', 'hq')
  const hidden = install(g, 'rime', 'hq')
  const board = { ...packBoard(g.project('runner')), actions: [] }
  checkStoredBoard(board)
  const guards = restoreView(board).servers.flatMap(s => s.ice)
  const sources = (uid: string) => guards.find(f => f.uid === uid)!.strengthSources?.map(s => [english(s.label), s.amount])
  assert.equal(g.strength(rd), 7)
  assert.deepEqual(sources(rd.uid), [['Only ice on R&D', 4], ['Finale · Code gates', 3]])
  assert.equal(g.strength(hq), 3)
  assert.deepEqual(sources(hq.uid), [['Other ice on HQ', 0], ['Finale · Code gates', 3]])
  assert.equal(sources(hidden.uid), undefined)
})

test('The last bank diverts power only in the finale, including after a lost job', () => {
  assert(!planHeist('swift', 1, 1).sites!.some(s => s.grid))
  const first = planHeist('swift', 1, 2)
  const second = nextHeist(first, offers(first)[0])
  const ends = nextChoices(second)
  const ice = { barrier: 'palisade', 'code gate': 'whitespace', sentry: 'ballista' }
  assert.equal(new Set(ends.map(s => s.grid)).size, 2)
  assert(!gridShift(second))
  for (const end of ends) {
    const third = nextHeist(second, offers(second)[0], undefined, end.job)
    const shift = { cut: end.grid!, boosted: ends.find(s => s !== end)!.grid! }
    assert.deepEqual(gridShift(third), shift)
    const before = match(third)
    const guard = install(before, ice[shift.cut], 'hq')
    assert.equal(before.strength(guard), guard.card.strength)
    for (const win of [false, true]) {
      const h = nextHeist(third, win ? end.loot : undefined)
      assert.deepEqual(gridShift(h), shift)
      const g = match(h)
      for (const [type, id] of Object.entries(ice)) {
        const p = install(g, id, 'hq')
        const delta = type === shift.cut ? -gridStrength : type === shift.boosted ? gridStrength : 0
        const voltage = g.project('runner').heist!.systems!.corp.includes('voltage')
        assert.equal(g.strength(p), p.card.strength! + delta + Number(voltage))
      }
    }
  }
})

const rez = (d: Decision) => {
  const i = d.options.findIndex(a => a.kind === 'rez')
  return i < 0 ? pass(d) : i
}

test('Ghost Probe patches the Relay loan and follows canonical equipment order into the finale', () => {
  const first = planHeist('swift', 3, 5, undefined, undefined, false, 2)
  const sites: Site[] = [
    { job: 'warehouse', loot: 'chisel', system: 'probe', result: 'stolen' },
    { job: 'relay', loot: 'conduit', system: 'express' },
    { job: 'lab', loot: 'docklands_pass', system: 'perimeter' },
  ]
  const relay: Heist = { ...first, sites, job: 'relay', stage: 2, gear: ['sang_kancil'] }
  assert.equal(probeHost(relay), 'sang_kancil')
  const hq = nextHeist(relay, 'conduit')
  for (const gear of [['makler', 'carmen'], ['carmen', 'makler']])
    assert.equal(probeHost({ ...hq, gear }), 'makler')
  assert.equal(probeHost({ ...hq, sites: sites.map(s => ({ ...s, result: 'off' })) }), undefined)
})

test('Ghost Probe pays once for a stopped run with fresh ice and an installed patched breaker', () => {
  const g = finale({ probe: 'stolen' })
  endTurn(g)
  g.corp.credits = 20
  install(g, 'palisade', 'hq')
  exercise(g.makeRun('hq'), rez)
  assert.deepEqual(used(g), []) // The assigned breaker is missing.
  install(g, 'makler')
  exercise(g.makeRun('hq'), rez)
  assert.deepEqual(used(g), []) // Re-running already rezzed ice cannot pay.
  const balance = g.runner.credits, cards = g.runner.hand.length
  for (const server of ['rd', 'archives']) {
    install(g, 'palisade', server)
    exercise(g.makeRun(server), rez)
    assert.deepEqual(used(g), ['probe'])
    assert.equal(g.runner.credits, balance + probeCredits)
    assert.equal(g.runner.hand.length, cards + 1)
  }
})

test('Ghost Probe stays ready after success and pays when the Runner jacks out after a new rez', () => {
  const g = finale({ probe: 'stolen' })
  endTurn(g)
  install(g, 'makler')
  g.runner.credits = 20
  install(g, 'whitespace', 'hq')
  exercise(g.makeRun('hq'), rez)
  assert.equal(g.flags['success:hq'], 1)
  assert.deepEqual(used(g), [])
  install(g, 'whitespace', 'rd')
  exercise(g.makeRun('rd'), d => {
    const jack = d.options.findIndex(a => a.kind === 'jack-out')
    if (jack >= 0) {
      assert.equal(g.project('runner').heist!.systems!.probe!.live, true)
      return jack
    }
    return rez(d)
  })
  assert.deepEqual(used(g), ['probe'])
})

test('Corp Ghost Probe pays for the first ice rezzed on a run each turn', () => {
  const g = finale({ probe: 'lost' })
  endTurn(g)
  g.corp.credits = 20
  exercise(g.rez(install(g, 'palisade', 'hq')))
  assert.deepEqual(used(g), [])
  for (const server of ['rd', 'archives']) {
    install(g, 'palisade', server)
    exercise(g.makeRun(server), rez)
    assert.deepEqual(used(g), ['probe'])
  }
  assert.equal(g.corp.credits, 11 + probeRefund)
  endTurn(g)
  endTurn(g)
  assert.deepEqual(used(g), [])
})

function accesses(g: Match, server: string) {
  let count = 0
  exercise(g.breach(server), d => {
    if (d.phase === 'access') count++
    return pass(d)
  })
  return count
}

test('A stolen system works on the next raid, a safe exit disables its system and a skipped threat waits for the finale', () => {
  const first = planHeist('docklands_pass', 1, 1, 'warehouse')
  const second = nextHeist({ ...first, bonus: true }, offers(first)[0], undefined, 'lab')
  const prep = match(second)
  assert.equal(accesses(prep, 'hq'), 2)
  assert.deepEqual(prep.project('runner').heist!.systems!.corp, [])
  const third = nextHeist(second, offers(second)[0], undefined, 'relay')
  assert.deepEqual(match(third).project('runner').heist!.systems!.corp, [])
  const last = match(nextHeist(third, offers(third)[0]))
  const { runner, corp } = last.project('runner').heist!.systems!
  assert.deepEqual(runner, ['switchboard'])
  assert.deepEqual(corp, [first.sites!.find(s => s.job === 'exchange')!.system])
})

test('Switchboard stacks with Docklands Pass and recharges independently of Index', () => {
  const g = finale({ switchboard: 'stolen', index: 'stolen' })
  endTurn(g)
  install(g, 'docklands_pass')
  const before = g.runner.credits
  assert.equal(accesses(g, 'hq'), 3)
  assert.equal(g.runner.credits, before + centralCredits)
  assert.deepEqual(used(g), ['switchboard'])
  assert.equal(accesses(g, 'rd'), 2)
  assert.equal(accesses(g, 'hq'), 1)
  assert.equal(accesses(g, 'rd'), 1)
  assert.equal(g.runner.credits, before + 2 * centralCredits)
  endTurn(g)
  endTurn(g)
  assert.deepEqual(used(g), [])
  const nextTurn = g.runner.credits
  assert.equal(accesses(g, 'rd'), 2)
  assert.equal(accesses(g, 'hq'), 3)
  assert.equal(g.runner.credits, nextTurn + 2 * centralCredits)
})

test('Echo Loop remembers breaches of each main central and pays for only one repeat', () => {
  const g = finale({ afterimage: 'stolen', index: 'stolen' })
  endTurn(g)
  const ready = () => g.project('runner').heist!.systems!.repeatTargets
  assert.equal(accesses(g, 'archives'), 0)
  assert.deepEqual(ready(), [])
  assert.equal(accesses(g, 'rd'), 2)
  assert.deepEqual(ready(), ['rd'])
  assert.equal(accesses(g, 'hq'), 1)
  assert.deepEqual(ready(), ['hq', 'rd'])
  const cash = g.runner.credits
  assert.equal(accesses(g, 'rd'), 3)
  assert.equal(g.runner.credits, cash + 2)
  assert.equal(ready(), undefined)
  assert.equal(accesses(g, 'hq'), 1)
  assert.equal(g.runner.credits, cash + 2)
  endTurn(g)
  endTurn(g)
  assert.deepEqual(ready(), [])
  assert.equal(accesses(g, 'hq'), 1)
  assert.equal(accesses(g, 'hq'), 3)
})

test('Crosslink refunds one Archives breach, while Corp Echo Loop counts even failed runs', () => {
  const g = finale({ crosslink: 'stolen', afterimage: 'lost' })
  endTurn(g)
  exercise(g.rez(install(g, 'palisade', 'hq')))
  const before = g.corp.credits, cash = g.runner.credits, clicks = g.runner.clicks
  exercise(g.makeRun('hq'), pass)
  assert.equal(g.flags.success, undefined)
  assert.equal(g.corp.credits, before)
  for (let i = 0; i < 2; i++) {
    exercise(g.makeRun('archives'), pass)
    assert.equal(g.corp.credits, before + 3)
    assert.equal(g.runner.credits, cash + 1)
    assert.equal(g.runner.clicks, clicks + 1)
  }
  assert.deepEqual(used(g), ['crosslink', 'afterimage'])
  const view = g.project('runner')
  const rewards = view.resources!.filter(d => d.activation === 'system')
  assert.deepEqual(rewards.map(d => {
    assert.ok(typeof d.owner === 'number')
    return view.logMessages!.at(d.owner - view.logCount! - 1)!.cause
  }), [{ kind: 'rule', rule: 'heist-afterimage' }, { kind: 'rule', rule: 'heist-crosslink' }])
})

test('Haven checks the final grip. Its upgrade and Crosslink expose independent prevention windows', () => {
  const g = finale({ haven: 'stolen' })
  endTurn(g)
  assert.equal(g.handSize('runner'), 7)
  assert.equal(g.handSize('corp'), 5)
  const credits = g.runner.credits
  const usual = finale({ haven: 'off' })
  endTurn(usual)
  endTurn(usual)
  endTurn(g)
  const income = usual.runner.credits - credits
  assert.equal(g.runner.credits, credits + income + 2)
  endTurn(g)
  exercise(g.damage(1, 'net'))
  assert.equal(g.runner.hand.length, 4)
  endTurn(g)
  assert.equal(g.runner.credits, credits + income * 2 + 2)

  const other = finale({ haven: 'lost', crosslink: 'scored' })
  endTurn(other)
  const due = () => other.project('runner').heist!.systems!.endCredits!
  assert.deepEqual(due(), { haven: 0, crosslink: 2 })
  exercise(other.damage(3, 'net'))
  assert.deepEqual(due(), { haven: 2, crosslink: 2 })
  accesses(other, 'archives')
  assert.deepEqual(due(), { haven: 2, crosslink: 0 })
  const before = other.corp.credits
  endTurn(other)
  assert.equal(other.corp.credits, before + 2)
})

test('Reserve Cell waits for a low pool, expires after one run and discounts only ice for the Corp', () => {
  const g = finale({ capacitor: 'stolen' })
  const target = install(g, 'nico_campaign', 'new')
  endTurn(g)
  g.runner.credits = 3
  exercise(g.makeRun('rd'), pass)
  assert.deepEqual(used(g), [])
  g.runner.credits = 2
  exercise(g.makeRun(target.server!), d => d.phase === 'access' ? pick(d, /^Trash/) : pass(d))
  assert.equal(target.zone, 'discard')
  assert.equal(g.runner.credits, 2)
  assert.deepEqual(used(g), ['capacitor'])
  exercise(g.makeRun('rd'), d => {
    assert.equal(g.run!.credits, 0)
    return pass(d)
  })

  const other = finale({ capacitor: 'lost' })
  const start = other.corp.credits
  exercise(other.rez(install(other, 'palisade', 'hq')))
  assert.equal(other.corp.credits, start - 2)
  const price = other.project('runner').boardReceipts?.findLast(r => r.kind === 'price')
  assert.deepEqual(price?.parts.map(p => [english(p.label), p.amount]), [['Reserve Cell', -1]])
  exercise(other.rez(install(other, 'nico_campaign', 'new')))
  assert.equal(other.corp.credits, start - 4)
})

test('Reserve Cell checks the pool after the event cost and before Tailwind pays', () => {
  for (const remaining of [2, 3]) {
    const g = finale({ slipstream: 'stolen', capacitor: 'stolen' })
    endTurn(g)
    g.runner.credits = remaining + 1
    let sawRun = false
    exercise(g.play(add(g, 'tread_lightly')), d => {
      if (g.run) {
        sawRun = true
        assert.equal(g.runner.credits, remaining + 4)
        assert.equal(g.run.credits, remaining === 2 ? 3 : 0)
      }
      return pass(d)
    })
    assert.ok(sawRun)
    assert.equal(g.runner.credits, remaining + 4)
    assert.equal(used(g).includes('capacitor'), remaining === 2)
    assert.ok(used(g).includes('slipstream'))
  }
})

test('Express pays before the second distinct breach resolves so the credits can trash the accessed card', () => {
  const g = finale({ express: 'stolen' })
  endTurn(g)
  g.runner.credits = 2
  accesses(g, 'hq')
  accesses(g, 'hq')
  assert.equal(g.runner.credits, 2)
  const license = add(g, 'regolith_mining_license', 'deck')
  exercise(g.breach('rd'), d => pick(d, /^Trash/))
  assert.equal(license.zone, 'discard')
  assert.equal(g.runner.credits, 1)
  assert.ok(g.project('runner').resources?.some(r => r.amount === 2 && r.source === 'Express'))
  accesses(g, 'archives')
  assert.equal(g.runner.credits, 1)
})

test('A lost and a skipped central system charge independently for missing breaches', () => {
  const g = finale({ switchboard: 'lost', index: undefined, express: 'off' })
  endTurn(g)
  const beatriz = install(g, 'beatriz_friere_gonzalez')
  function payment(credits: number) {
    const due = g.project('runner').heist!.systems!.endCredits!
    assert.equal(due.index! + due.switchboard!, credits)
    const before = g.corp.credits
    endTurn(g)
    assert.equal(g.corp.credits, before + credits)
    endTurn(g)
  }
  payment(2)
  use(g, beatriz) // Successful HQ run, R&D breach only.
  payment(1)
  accesses(g, 'rd')
  accesses(g, 'hq')
  payment(0)
})

test('Only the first protected remote run gets Perimeter credits and unused credits expire', () => {
  const g = finale({ perimeter: 'stolen', salvage: 'stolen' })
  const first = install(g, 'regolith_mining_license', 'new')
  const second = install(g, 'regolith_mining_license', 'new')
  const open = install(g, 'regolith_mining_license', 'new')
  install(g, 'palisade', first.server)
  install(g, 'palisade', second.server)
  install(g, 'palisade', second.server)
  install(g, 'palisade', second.server)
  endTurn(g)
  g.runner.credits = 0
  exercise(g.makeRun('hq'), pass)
  exercise(g.makeRun(open.server!), pass)
  assert.deepEqual(used(g), [])
  assert.equal(open.zone, 'installed')
  const trash = (server: string) => exercise(g.makeRun(server), d =>
    d.phase === 'access' ? pick(d, /^Trash/) : pass(d))
  trash(first.server!)
  assert.ok(g.project('runner').resources?.some(r => r.source === 'Perimeter' && r.amount === 1))
  assert.equal(first.zone, 'discard')
  assert.equal(g.runner.credits, 0)
  trash(second.server!)
  assert.equal(second.zone, 'installed')
  endTurn(g)
  endTurn(g)
  trash(second.server!)
  assert.ok(g.project('runner').resources?.some(r => r.source === 'Perimeter' && r.amount === 2))
  assert.equal(second.zone, 'discard')
})

test('Scrap Yard stacks with Demolisher on every access without discounting below zero', () => {
  const g = finale({ salvage: 'stolen' })
  endTurn(g)
  install(g, 'demolisher')
  g.runner.credits = 0
  for (const id of ['regolith_mining_license', 'nico_campaign']) {
    const p = add(g, id, 'deck')
    exercise(g.breach('rd'), d => pick(d, /^Trash/))
    assert.equal(p.zone, 'discard')
    assert.equal(g.runner.credits, 1) // Demolisher pays once on the first trash.
  }
})

test('Corp Perimeter and Voltage stack with Palisade on remotes while Runner Voltage boosts only breakers', () => {
  const g = finale({ voltage: 'lost', perimeter: undefined })
  assert.equal(g.strength(install(g, 'palisade', 'hq')), 3)
  const remote = install(g, 'palisade', 'new')
  const guard = g.project('corp').servers.flatMap(s => s.ice).find(f => f.uid === remote.uid)!
  assert.equal(guard.strength, 7)
  assert.deepEqual(guard.strengthSources?.map(s => [english(s.label), s.amount]),
    [['Palisade', 2], ['Voltage', 1], ['Perimeter', 2]])
  assert.equal(g.strength(install(g, 'cleaver')), 3)
  const r = finale({ voltage: 'stolen', perimeter: 'off' })
  assert.equal(r.strength(install(r, 'palisade', 'new')), 4)
  assert.equal(r.strength(install(r, 'cleaver')), 5)
})

test('Corp Express lets Offworld Office score with three advancements only in Server 1', () => {
  const g = finale({ express: undefined })
  const first = install(g, 'offworld_office', 'new')
  const second = install(g, 'offworld_office', 'new')
  first.counters.advancement = second.counters.advancement = 2
  assert.equal(g.canScore(first), false)
  step(g, 'credit')
  step(g, 'advance', second)
  assert.equal(g.canScore(second), false)
  step(g, 'advance', first)
  assert.equal(g.canScore(first), true)
  const credits = g.corp.credits
  step(g, 'score', first)
  assert.equal(g.corp.points, 2)
  assert.equal(g.corp.credits, credits + 7)
})

test('Backup draws once for the batch Light the Fire trashes, then recharges for a steal next turn', () => {
  const g = finale({ backup: 'stolen' })
  const asset = install(g, 'nico_campaign', 'new')
  const upgrade = install(g, 'manegarm_skunkworks', asset.server)
  endTurn(g)
  const fire = install(g, 'light_the_fire')
  const deckSize = g.runner.deck.length
  exercise(g.trashMany([add(g, 'palisade')], 'corp'))
  assert.equal(g.runner.deck.length, deckSize)
  use(g, fire)
  assert.equal(asset.zone, 'discard')
  assert.equal(upgrade.zone, 'discard')
  assert.equal(g.runner.deck.length, deckSize - 2)
  add(g, 'offworld_office', 'deck')
  accesses(g, 'rd')
  assert.equal(g.runner.points, 2)
  assert.equal(g.runner.deck.length, deckSize - 2)
  endTurn(g)
  endTurn(g)
  add(g, 'offworld_office', 'deck')
  accesses(g, 'rd')
  assert.equal(g.runner.points, 4)
  assert.equal(g.runner.deck.length, deckSize - 4)
})

test('Pantograph can install a card drawn by Backup on the same steal', () => {
  const g = finale({ backup: 'stolen' })
  endTurn(g)
  install(g, 'pantograph')
  const casts = add(g, 'daily_casts', 'deck')
  add(g, 'offworld_office', 'deck')
  exercise(g.breach('rd'), d => pick(d, casts))
  assert.equal(g.runner.points, 2)
  assert.equal(casts.zone, 'installed')
  assert.deepEqual(used(g), ['backup'])
})

test('Corp Scrap Yard counts occupied remotes once each, excluding empty servers and centrals', () => {
  const g = finale({ salvage: undefined })
  const site = install(g, 'nico_campaign', 'new')
  install(g, 'manegarm_skunkworks', site.server)
  install(g, 'palisade', 'new')
  install(g, 'nico_campaign', 'new')
  endTurn(g)
  const before = g.corp.credits
  endTurn(g)
  assert.equal(g.corp.credits, before + 2)
  assert.ok(g.project('runner').resources?.some(r => r.amount === 2 && r.source === 'Scrap Yard'))
})

test('Corp Backup deals preventable net damage on the first steal, never on a trash or second steal', () => {
  const g = finale({ backup: undefined })
  endTurn(g)
  const grip = g.runner.hand.length
  exercise(g.trashMany([add(g, 'palisade')], 'runner'))
  assert.equal(g.runner.hand.length, grip)
  for (let i = 0; i < 2; i++) {
    add(g, 'offworld_office', 'deck')
    accesses(g, 'rd')
    assert.equal(g.runner.hand.length, grip - 1)
  }
  assert.equal(g.runner.discard[0].marks.byCorp, 1)
  assert.deepEqual(used(g), ['backup'])
  const view = g.project('runner')
  const hit = view.logMessages!.findLast(line => line.kind === 'damage')!
  assert.ok(hit.cause?.kind === 'entry')
  assert.deepEqual(view.logMessages!.at(hit.cause.at - view.logCount! - 1)!.cause,
    { kind: 'rule', rule: 'heist-backup' })
  endTurn(g)
  endTurn(g)
  const shield = install(g, 'airbladex_jsrf_ed')
  add(g, 'offworld_office', 'deck')
  exercise(g.makeRun('rd'), d => d.focus === shield ? pick(d, 'Prevent 1') : pass(d))
  assert.equal(shield.counters.power, 2)
  assert.equal(g.runner.hand.length, grip - 1)
})
