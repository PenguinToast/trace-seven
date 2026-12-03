import assert from 'node:assert/strict'
import test from 'node:test'
import { Match } from '../../engine.ts'
import { atRaid } from './finish.ts'
import { dealSites, nextHeist, offers, planHeist, prepJobs } from '../../heist/model.ts'
import { bridgeUsed, nextChoices, routeChoices, districtFor, districts, finalSites, gridShift, routePosition } from '../../heist/routes.ts'
import { control } from '../../heist/systems.ts'
import { heistDeal } from '../../heist/setup.ts'
import { add, exercise, pass, step } from '../rulings/corpRulingsHelpers.ts'

function start(job: 'vault' | 'exchange' | 'switchyard' | 'skyhook' | 'sluice', attempt = 2) {
  const h = atRaid('docklands_pass', 1, attempt, job)
  const { corp, runner, setup } = heistDeal(h, 'after-hours')
  const g = new Match('after-hours/' + job, corp, runner, { heist: h, setup })
  step(g, 'keep')
  return g
}
const view = (g: Match) => g.project('runner').heist!

// Use normal actions and access choices. Pass the rez windows to isolate
// what each actual breach contributes, including one that closes a server.
function breach(g: Match, server: string) {
  const action = g.project('runner').actions.find(a => a.kind === 'run' && a.server === server)
  assert.ok(action, server)
  g.apply('runner', action.key)
  for (let n = 0; !g.winner; n++) {
    assert.ok(n < 80)
    const v = g.project(g.actingSeat)
    if (v.phase === 'action') return
    const next = v.actions.find(a => a.access === 'steal') ?? v.actions.find(a => a.kind === 'continue')
      ?? v.actions.find(a => a.kind !== 'rez')!
    g.apply(v.side, next.key)
  }
}

test('The Warehouse opens both banks without using the crossing', () => {
  const h = planHeist('docklands_pass', 1, 1)
  assert.deepEqual(routeChoices(h).map(s => s.job), ['warehouse'])
  assert.deepEqual(nextChoices(h).map(s => s.job), ['lab', 'evidence'])
  for (const site of nextChoices(h)) {
    const second = nextHeist(h, offers(h)[0], undefined, site.job)
    assert.equal(second.job, site.job)
    assert.deepEqual(nextChoices(second).map(s => s.job).sort(), ['exchange', 'relay'])
  }
})

test('Between heists, each job can appear on either bank and in any raid', () => {
  const later = Array.from({ length: 60 }, (_, i) => dealSites(i + 7, 'docklands_pass').filter(s => prepJobs.some(job => job === s.job)))
  for (let slot = 0; slot < 6; slot++)
    assert.deepEqual(new Set(later.map(sites => sites[slot].job)), new Set(prepJobs))
})

test('Crossing early locks the final bank even after a lost raid. Only the last fork feeds the Corp', () => {
  const sites = dealSites(2, 'docklands_pass')
  for (const bank of [0, 1]) {
    const first = planHeist('docklands_pass', 1, 2, sites[bank].job)
    assert.equal(first.job, sites[bank].job)
    assert.deepEqual(routeChoices(first), sites.slice(0, 2))
    assert.deepEqual(nextChoices(first), [sites[2 + bank], sites[3 - bank]])
    for (const side of [0, 1]) {
      const second = nextHeist(first, offers(first)[0], undefined, sites[2 + side].job)
      const ends = [sites[4 + side]]
      if (side === bank) ends.push(sites[5 - side])
      assert.deepEqual(nextChoices(second), ends)
      for (const end of ends) {
        const third = nextHeist(second, undefined, undefined, end.job)
        assert.equal(bridgeUsed(third), side !== bank)
        assert.deepEqual(routeChoices(third), ends)
        assert.equal(third.job, end.job)
        const finale = nextHeist(third, offers(third)[0])
        const kept = sites.slice(4).find(s => s !== end)!
        assert.deepEqual(control(finale).corp, [sites[2 + side].system, kept.system])
        assert.deepEqual(finale.loot, [sites[bank].loot, end.loot])
        assert.equal(heistDeal(finale, 'river').setup.runner!.credits, 13)
      }
    }
  }
})

test('Exchange counts each actual HQ or R&D access, including multiple cards and repeat breaches', () => {
  const g = start('exchange')
  exercise(g.access(add(g, 'hedge_fund')), pass)
  add(g, 'hedge_fund', 'discard')
  exercise(g.breach('archives'), pass)
  assert.equal(view(g).progress, 0)
  step(g, 'play', g.runner.hand.find(p => p.id === 'docklands_pass')!)
  breach(g, 'hq')
  assert.equal(view(g).progress, 2)
  assert.deepEqual(view(g).targets, ['hq', 'rd'])
  assert.deepEqual(view(g).scouted, ['hq'])
  breach(g, 'rd')
  assert.equal(view(g).progress, 3)
  assert.deepEqual(view(g).scouted, ['hq', 'rd'])
  g.flags.nextMainAccess = 2
  breach(g, 'rd')
  assert.equal(g.winner, 'runner')
  assert.equal(view(g).progress, 6)
  assert.equal(view(g).bonus, false)
})

test('An empty HQ gives Exchange intel but no progress, even with extra access permission', () => {
  const g = start('exchange')
  while (g.corp.hand.length) g.move(g.corp.hand[0], 'deck')
  g.flags.nextMainAccess = 2
  breach(g, 'hq')
  assert.equal(view(g).progress, 0)
  assert.deepEqual(view(g).scouted, ['hq'])
})

test('Vault remembers breached remotes through steals, repeats and the last server disappearing', () => {
  const g = start('vault')
  const remotes = g.project('runner').servers.filter(s => s.id.startsWith('remote'))
  assert.deepEqual(remotes.map(s => s.ice.length), [2, 1, 1])
  assert.ok(remotes.every(s => s.ice.every(c => !c.id)))
  assert.ok(remotes.slice(1).every(s => s.root.length === 1 && !s.root[0].id))
  const hidden = g.servers.find(s => s.id !== 'remote1' && s.root[0]?.card.type === 'agenda')!
  exercise(g.trashMany([...hidden.ice], 'corp', 'faceup'), pass)
  breach(g, 'remote1')
  assert.equal(view(g).systemTarget?.status, 'stolen')
  assert.deepEqual(view(g).targets, ['remote2', 'remote3'])
  breach(g, 'remote1')
  breach(g, 'hq')
  assert.equal(view(g).progress, 1)
  assert.deepEqual(view(g).scouted, ['hq'])
  breach(g, hidden.id)
  assert.ok(!g.servers.includes(hidden))
  assert.equal(g.winner, 'runner')
  assert.equal(view(g).bonus, true)
})

test('Vault can close without the guarded system or either central report', () => {
  const g = start('vault')
  breach(g, 'remote3')
  breach(g, 'remote2')
  assert.equal(g.winner, 'runner')
  assert.equal(view(g).systemTarget?.status, 'installed')
  assert.equal(view(g).bonus, false)
  assert.deepEqual(view(g).scouted, [])
})

test('Each landmark changes legal routes and only the two connected feeds power Headquarters', () => {
  const paths = {
    underway: ['LLL', 'LLR', 'CLL', 'CRR', 'RRL', 'RRR'],
    beanstalk: ['LLL', 'LCL', 'LCR', 'RCL', 'RCR', 'RRR'],
    floodplain: ['LLL', 'LLC', 'LRR', 'LRC', 'RLL', 'RLC', 'RRR', 'RRC'],
  }
  for (const attempt of [3, 4, 5, 7, 8, 10]) {
    const map = districtFor(attempt)
    assert.ok(map !== 'river')
    const start = planHeist('docklands_pass', 1, attempt)
    const sites = start.sites!
    assert.deepEqual(sites.filter(s => !prepJobs.some(j => j === s.job)).map(s => s.job), [districts[map].landmark])
    const seen: string[] = []
    for (const a of routeChoices(start)) {
      const first = planHeist(start.signature, 1, attempt, a.job)
      for (const b of nextChoices(first)) {
        const second = nextHeist(first, undefined, undefined, b.job)
        assert.deepEqual(routeChoices(second), nextChoices(first))
        const feeds = finalSites(second)
        assert.equal(feeds.length, 2)
        for (const c of nextChoices(second)) {
          seen.push([a, b, c].map(s => routePosition(start, s).bank[0].toUpperCase()).join(''))
          const third = nextHeist(second, undefined, undefined, c.job)
          assert.deepEqual(routeChoices(third), nextChoices(second))
          assert.equal(third.job, c.job)
          const finale = nextHeist(third)
          const kept = feeds.find(s => s.job !== c.job)!
          assert.deepEqual(gridShift(finale), { cut: c.grid, boosted: kept.grid })
          assert.deepEqual(gridShift(third), gridShift(finale))
          assert.deepEqual(control(finale).corp.sort(), [a, b, c, kept].map(s => s.system).sort())
          const freight: boolean = map === 'beanstalk' && b.job !== 'skyhook'
          assert.equal(heistDeal(finale, 'district').setup.runner!.credits, freight ? 10 : 7)
        }
      }
    }
    assert.deepEqual(seen.sort(), paths[map].sort())
  }
})

test('Switchyard counts each central once, with Archives allowed first', () => {
  const g = start('switchyard', 3)
  breach(g, 'archives')
  breach(g, 'archives')
  assert.equal(view(g).progress, 1)
  assert.deepEqual(view(g).targets.sort(), ['hq', 'rd'])
  breach(g, 'rd')
  assert.deepEqual(view(g).targets, ['hq'])
  breach(g, 'hq')
  assert.equal(g.winner, 'runner')
})

test('Skyhook ignores breaches out of order and needs a return trip to R&D', () => {
  const g = start('skyhook', 4)
  breach(g, 'hq')
  assert.equal(view(g).progress, 0)
  breach(g, 'rd')
  assert.deepEqual(view(g).targets, ['hq'])
  breach(g, 'hq')
  assert.deepEqual(view(g).targets, ['rd'])
  breach(g, 'rd')
  assert.equal(g.winner, 'runner')
})

test('Sluice opens Archives after either remote, including a stolen system', () => {
  for (const remote of ['remote1', 'remote2']) {
    const g = start('sluice', 5)
    const servers = g.project('runner').servers.filter(s => s.id.startsWith('remote'))
    assert.deepEqual(servers.map(s => s.ice.length), [2, 1])
    assert.ok(servers.every(s => s.ice.every(card => !card.id)))
    breach(g, 'archives')
    assert.equal(view(g).progress, 0)
    breach(g, remote)
    assert.deepEqual(view(g).targets, ['archives'])
    breach(g, 'archives')
    assert.equal(g.winner, 'runner')
    assert.equal(view(g).bonus, remote === 'remote1')
  }
})
