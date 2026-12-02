import assert from 'node:assert/strict'
import test from 'node:test'
import { Match } from '../../engine.ts'
import { dealSites, planHeist, prepJobs } from '../../heist/model.ts'
import { heistDeal } from '../../heist/setup.ts'
import { add, exercise, pass, step } from '../rulings/corpRulingsHelpers.ts'

function start(job: 'vault' | 'exchange') {
  const h = planHeist('docklands_pass', 1, job === 'exchange' ? 2 : 3, job)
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

test('The first route stays familiar, then introduces Exchange and Vault on successive deals', () => {
  const jobs = (attempt: number) => dealSites(attempt, 'docklands_pass').map(s => s.job)
  assert.deepEqual(jobs(1), ['warehouse', 'lab', 'evidence', 'relay'])
  assert.ok(jobs(2).includes('exchange') && !jobs(2).includes('vault'))
  assert.ok(jobs(3).includes('vault'))
  const later = Array.from({ length: 60 }, (_, i) => jobs(i + 7))
  for (const job of prepJobs) {
    assert.ok(later.some(route => route.includes(job)))
    assert.ok(later.some(route => !route.includes(job)))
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
  exercise(g.trashMany([...hidden.ice], 'corp', true), pass)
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
