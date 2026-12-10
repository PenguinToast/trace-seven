import assert from 'node:assert/strict'
import test from 'node:test'
import { atRaid, toHeadquarters } from './finish.ts'
import { cards, cardLegality } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { derez } from '../../engine/cards/shared/rig.ts'
import { choose, type Memory } from '../../ai.ts'
import { nextHeist, planHeist, raid, type Heist } from '../../heist/model.ts'
import { heistDeal } from '../../heist/setup.ts'
import { headquartersCredits } from '../../heist/rules.ts'
import { control } from '../../heist/systems.ts'
import { pinSpare } from '../../heist/kits.ts'
import { exercise, run } from '../rulings/corpRulingsHelpers.ts'

const start = () => planHeist('docklands_pass', 1, 1, 'warehouse')
function deal(h: Heist) {
  const d = heistDeal(h, 'systems-board')
  const g = new Match('systems-board/' + h.job, d.corp, d.runner, { heist: h, setup: d.setup })
  if (h.job !== 'hq' && g.project('runner').phase === 'mulligan') g.apply('runner', g.project('runner').actions.find(a => a.kind === 'keep')!.key)
  return g
}
const view = (g: Match) => g.project('runner').heist!
const prize = (g: Match) => g.servers.find(s => s.id === 'remote1')!.root[0]

test('A guard that starts rezzed at Headquarters turns facedown on derez', () => {
  const g = deal(toHeadquarters(planHeist('docklands_pass', 4, 2)))
  const guard = g.servers.flatMap(s => s.ice).find(p => p.rezzed)!
  const face = () => g.project('runner').servers.flatMap(s => s.ice).find(f => f.uid === guard.uid)!
  assert.equal(face().id, guard.id)
  exercise(derez(g, guard))
  assert.equal(face().id, undefined)
  exercise(g.rez(guard, Infinity))
  assert.equal(face().id, guard.id)
})

// Use normal runner clicks and accesses. The Corp passes on its two
// central rezzes to isolate whether the optional card was actually taken.
function breach(g: Match, lane: string) {
  const a = g.project('runner').actions.find(a => a.kind === 'run' && a.server === lane)!
  assert.ok(a, lane)
  g.apply('runner', a.key)
  for (let n = 0; !g.winner; n++) {
    assert.ok(n < 75)
    const v = g.project(g.actingSeat)
    assert.ok(!v.actions.some(a => a.mode === 'push' || a.mode === 'extract'))
    if (v.phase === 'action') return
    const action = v.actions.find(a => a.access === 'steal') ?? v.actions.find(a => a.kind === 'continue') ??
      v.actions.find(a => a.kind !== 'rez')!
    g.apply(v.side, action.key)
  }
}

test('A reachable board prize is part of the Runner’s route even when the job ends on a different server', () => {
  const h = start()
  const g = deal({ ...h, corp: 'nbn', sideboard: pinSpare(h, 'makler') })
  const m: Memory = {}
  const openings: string[] = []
  for (let i = 0; !g.winner; i++) {
    assert.ok(i < 180)
    const seat = g.actingSeat, v = g.project(seat)
    const key = choose(v, 2, seat === 'runner' ? m : {})
    // Run events open the same servers as basic runs. Observe the actual route.
    if (v.run && v.run.server !== openings.at(-1)) openings.push(v.run.server)
    g.apply(seat, key)
  }
  assert.equal(g.winner, 'runner')
  assert.equal(view(g).bonus, true)
  assert.ok(openings.includes('remote1'))
  assert.ok(openings.indexOf('remote1') < openings.lastIndexOf('hq'))
})

test('Taking the actual agenda earns hardware. An overwritten copy can be recovered from Archives', () => {
  const h = start()
  const g = deal(h)
  const card = prize(g)
  assert.equal(card.id, 'heist_agenda_switchboard')
  assert.equal(g.project('runner').servers.find(s => s.id === 'remote1')!.root[0].id, card.id)
  assert.equal(cardLegality(cards[card.id], 'open'), 'outside')
  assert.equal(Object.keys(cards).includes(card.id), false)
  exercise(g.agenda(card, 'runner'))
  assert.equal(g.runner.points, 1)
  assert.equal(view(g).systemTarget?.status, 'stolen')
  assert.deepEqual(view(g).systems!.runner, [])
  breach(g, 'archives')
  breach(g, 'hq')
  assert.equal(g.winner, 'runner')
  assert.equal(view(g).bonus, true)
  const next = nextHeist({ ...h, bonus: view(g).bonus }, raid(h)!.loot)
  const lab = deal(next)
  const hardware = lab.rig.find(c => c.id === 'heist_hardware_switchboard')!
  assert.equal(hardware.card.type, 'hardware')
  assert.deepEqual(view(lab).systems!.runner, ['switchboard'])
  exercise(lab.trashMany([hardware], 'corp', 'faceup'))
  assert.deepEqual(view(lab).systems!.runner, [])

  const unclaimed = deal(h)
  const objective = prize(unclaimed)
  exercise(unclaimed.trashMany([objective], 'corp', 'faceup'))
  assert.equal(view(unclaimed).systemTarget?.status, 'archives')
  // A central breach can recover an overwritten agenda, including from Archives.
  breach(unclaimed, 'archives')
  assert.equal(view(unclaimed).systemTarget?.status, 'stolen')
  breach(unclaimed, 'hq')
  assert.equal(view(unclaimed).bonus, true)
})

test('Haven accounts for the extra hand space only while the stolen hardware is installed', () => {
  const h = start()
  raid(h)!.system = 'haven'
  const g = deal(nextHeist({ ...h, bonus: true }, raid(h)!.loot))
  const haven = g.rig.find(c => c.id === 'heist_hardware_haven')!
  for (const side of ['runner', 'corp'] as const) {
    const { handSize, handSizeSources } = g.project(side).runner
    assert.equal(handSize, 7)
    assert.deepEqual(handSizeSources, [{ id: haven.id, uid: haven.uid, amount: 2 }])
  }
  exercise(g.trashMany([haven], 'corp', 'faceup'))
  assert.equal(g.project('runner').runner.handSize, 5)
  assert.equal(g.project('runner').runner.handSizeSources, undefined)
})

test('A Corp score gives a real trashable upgrade even if the Runner completes the raid for cash', () => {
  const h = start()
  const g = deal(h)
  const objective = prize(g)
  objective.counters.advancement = 4
  exercise(g.agenda(objective, 'corp'))
  assert.equal(view(g).systemTarget?.status, 'scored')
  assert.equal(g.corp.points, 1)
  breach(g, 'archives')
  breach(g, 'hq')
  assert.equal(g.winner, 'runner')
  assert.equal(view(g).bonus, false)
  const lab = nextHeist({ ...h, systemScored: true }, raid(h)!.loot)
  const third = nextHeist(lab, raid(lab)!.loot)
  const finale = nextHeist(third)
  assert.equal(headquartersCredits(finale), 13)
  assert.ok(control(finale).corp.includes('switchboard'))
  const boss = deal({ ...finale, gear: ['makler', 'sang_kancil'] })
  const corpUpgrade = boss.servers.find(s => s.id === 'hq')!.root.find(p => p.id === 'heist_upgrade_switchboard')!
  assert.ok(corpUpgrade.rezzed)
  assert.ok(view(boss).systems!.corp.includes('switchboard'))
  // Light the Fire! blanks only the root under attack, only during that run.
  const r = run(boss)
  r.flags.blankRoot = 1
  assert.ok(view(boss).systems!.corp.includes('switchboard'))
  r.server = 'hq'
  assert.ok(!view(boss).systems!.corp.includes('switchboard'))
  boss.run = undefined
  assert.ok(view(boss).systems!.corp.includes('switchboard'))
  exercise(derez(boss, corpUpgrade))
  assert.equal(boss.project('runner').servers.find(s => s.id === 'hq')!.root.find(f => f.uid === corpUpgrade.uid)!.id, undefined)
  assert.ok(!view(boss).systems!.corp.includes('switchboard'))
  exercise(boss.rez(corpUpgrade, Infinity))
  assert.ok(view(boss).systems!.corp.includes('switchboard'))
  exercise(boss.trashMany([corpUpgrade], 'runner', 'faceup'))
  assert.ok(!view(boss).systems!.corp.includes('switchboard'))
})

test('Three misses leave four distinct upgrades in play, including the one sharing the scoring remote', () => {
  const h = start()
  const last = nextHeist(nextHeist(nextHeist(h)))
  const g = deal(last)
  const locations = g.servers.flatMap(s => s.root.filter(c => c.id.startsWith('heist_upgrade_')).map(c => [s.id, c.id]))
  assert.deepEqual(locations, [
    ['hq', 'heist_upgrade_switchboard'], ['rd', 'heist_upgrade_index'],
    ['archives', 'heist_upgrade_perimeter'], ['remote1', 'heist_upgrade_express'],
  ])
  const remote = g.servers.find(s => s.id === 'remote1')!
  assert.ok(remote.root.some(c => c.card.type !== 'upgrade'))
  assert.equal(view(g).systems!.corp.length, 4)
  exercise(g.trashMany([remote.root.find(c => c.id === 'heist_upgrade_express')!], 'runner', 'faceup'))
  assert.deepEqual(view(g).systems!.corp, ['switchboard', 'index', 'perimeter'])
})

test('A contract depends on who trashes the exact upgrade. Breaching the central alone earns nothing', () => {
  const h = atRaid('swift', 1, 3, 'warehouse', 'courier')
  const declined = deal(h)
  breach(declined, 'rd')
  assert.equal(view(declined).systemTarget?.status, 'installed')
  breach(declined, 'archives')
  breach(declined, 'hq')
  assert.equal(view(declined).bonus, false)
  assert.equal(declined.winner, 'runner')
  for (const by of ['corp', 'runner'] as const) {
    const g = deal(h)
    const site = g.servers.find(s => s.id === 'rd')!
    const upgrade = site.root.find(p => p.card.type === 'upgrade')!
    assert.ok(upgrade.rezzed)
    assert.equal(upgrade.card.trash, 3)
    exercise(g.trashMany([upgrade], by, 'faceup'))
    assert.equal(view(g).systemTarget?.status, by === 'runner' ? 'stolen' : 'removed')
    breach(g, 'archives')
    breach(g, 'hq')
    assert.equal(view(g).bonus, by === 'runner')
    assert.equal(g.winner, 'runner')
  }
})
