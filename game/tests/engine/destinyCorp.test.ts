import assert from 'node:assert/strict'
import test from 'node:test'
import {
  add,
  exercise,
  fixture,
  identity,
  install,
  live,
  pass,
  pick,
  run,
  scored,
  start,
  step,
  use,
} from '../rulings/corpRulingsHelpers.ts'
import { resolveTrace } from '../../engine/cards/shared/events.ts'
import { reopen } from './restore.ts'

test('Sweep reverses in-run bids; Quarantine funds the Corp before it bids and removes base link only on the first trace', () => {
  const g = fixture()
  identity(g, 'kate_mac_mccaffrey_digital_tinker')
  scored(g, 'net_quarantine')
  exercise(g.play(add(g, 'surveillance_sweep')))
  live(g, 'rutherford_grid', 'rd')
  const p = add(g, 'sea_source')
  run(g)
  g.corp.credits = 0
  g.runner.credits = 6
  const seen: string[] = []
  exercise(resolveTrace({ print: p.id }, 1)(g, p), d => {
    if (!d.traceBid) return pass(d)
    seen.push(d.side)
    assert.equal(d.traceBid.link, 0)
    assert.equal(d.traceBid.base, 3)
    assert.equal(d.traceBid.runnerFirst, true)
    if (d.side === 'runner') return pick(d, /^4/)
    assert.equal(d.traceBid.runner, 4)
    assert.equal(g.corp.credits, 2)
    return pick(d, /^2/)
  })
  assert.deepEqual(seen, ['runner', 'corp'])
  assert.equal(g.runner.tags, 1)
  g.run = undefined
  g.corp.credits = 1
  exercise(resolveTrace({ print: p.id }, 1)(g, p), d => {
    assert.equal(d.traceBid!.link, 1)
    assert.equal(d.traceBid!.base, 1)
    seen.push(d.side)
    return 0
  })
  assert.deepEqual(seen.slice(-2), ['corp', 'runner'])
  assert.equal(g.runner.tags, 1)
})

test('NRDB 1264 · Ad Blitz installs from two piles and Spark drains once. Launch Campaign empties after three payouts', () => {
  const g = fixture()
  identity(g, 'spark_agency_worldswide_reach')
  const p = add(g, 'ad_blitz')
  const a = add(g, 'launch_campaign', 'discard')
  const b = add(g, 'launch_campaign')
  start(g)
  g.corp.credits = 12
  const before = g.runner.credits
  step(g, 'play', p)
  for (let i = 0; i < 12 && !(a.rezzed && b.rezzed); i++) {
    const v = g.project(g.project('corp').decision)
    const choice = v.actions.find(
      q => /^2$/.test(q.label) || q.card === a.uid || q.card === b.uid || q.server === 'new',
    )
    g.apply(v.side, (choice ?? v.actions[0]).key)
  }
  assert.ok(a.rezzed && b.rezzed)
  assert.equal(g.runner.credits, before - 1)
  const money = g.corp.credits
  for (let i = 0; i < 3; i++) exercise(g.emit('turnStart'))
  assert.equal(g.corp.credits, money + 12)
  assert.equal(a.zone, 'discard')
})

test('Lily moves an operation to the top; Shannon draws from and tutors to the bottom', () => {
  const g = fixture()
  g.corp.clicks = 3
  g.runner.tags = 1
  const lily = live(g, 'lily_lockwell')
  const q = add(g, 'hedge_fund', 'deck')
  use(g, lily, d => pick(d, q))
  assert.equal(g.runner.tags, 0)
  assert.equal(g.corp.deck[0], q)
  const c = live(g, 'shannon_claire')
  const end = g.corp.deck.at(-1)!
  use(g, c)
  assert.equal(end.zone, 'hand')
  assert.equal(g.corp.deck[0], q)
  const a = add(g, 'hostile_takeover', 'deck')
  use(g, c, d => pick(d, 'R&D', a), 1)
  assert.equal(g.corp.deck.at(-1), a)
})

test('News Team is a negative agenda and trashing Victoria under access awards two points', () => {
  const g = fixture()
  const q = add(g, 'news_team', 'discard')
  exercise(g.access(q), d => pick(d, /-1/))
  assert.equal(q.marks.bonusPoints, -1)
  const v = live(g, 'victoria_jenkins')
  assert.equal(g.mod('opposingClicks'), -1)
  g.runner.credits = 12
  exercise(g.access(v), d => pick(d, /Trash/))
  assert.equal(v.marks.bonusPoints, 2)
})

test('NRDB 1265 · Reality can save resources from All-Seeing I; Keegan spends a real tag on the attacked server', () => {
  const g = fixture()
  live(g, 'reality_threedee')
  const q = install(g, 'kati_jones')
  g.runner.tags = 1
  const before = g.corp.credits
  exercise(g.emit('turnStart'))
  assert.equal(g.corp.credits, before + 2)
  exercise(g.play(add(g, 'the_all_seeing_i')), d => pick(d, 'Yes'))
  assert.equal(q.zone, 'installed')
  exercise(g.play(add(g, 'the_all_seeing_i')))
  assert.equal(q.zone, 'discard')
  const k = live(g, 'keegan_lane', 'rd')
  const m = install(g, 'mimic')
  install(g, 'datasucker')
  run(g)
  use(g, k, d => pick(d, m))
  assert.equal(g.runner.tags, 0)
  assert.equal(m.zone, 'discard')
})

test('News Cycle repeats an intrinsic score effect without triggering Sol, who plays on a real steal', () => {
  const g = fixture()
  identity(g, 'new_angeles_sol_your_news')
  const a = scored(g, 'hostile_takeover')
  const b = scored(g, 'hostile_takeover')
  scored(g, 'breaking_news')
  const news = add(g, '24_7_news_cycle')
  const current = add(g, 'surveillance_sweep', 'discard')
  exercise(g.play(news), d => pick(d, a, b))
  assert.equal(g.corp.badPub, 1)
  assert.equal(current.zone, 'discard')
  exercise(g.access(add(g, 'hostile_takeover')), d => pick(d, current))
  assert.equal(current.zone, 'other')
})

test('Media Blitz inherits a stolen agenda’s static abilities only while active', () => {
  const g = fixture()
  const a = add(g, 'mandatory_upgrades')
  g.addToScore(a, 'runner')
  g.addToScore(add(g, 'hostile_takeover'), 'runner')
  const c = add(g, 'media_blitz')
  exercise(g.play(c), d => pick(d, a))
  assert.equal(g.mod('clicks', g.corp.identity, 'corp'), 1)
  for (const side of ['corp', 'runner'] as const)
    assert.equal(g.project(side).choices?.find(choice => choice.source === c.uid)?.value, 'Mandatory Upgrades')
  exercise(g.trash(c))
  assert.equal(g.mod('clicks', g.corp.identity, 'corp'), 0)
  assert.ok(!g.project('runner').choices?.some(choice => choice.source === c.uid))
})

test('Media Blitz resolves stolen Jumon text with its own source through a saved order and target prompt', () => {
  let g = fixture()
  start(g)
  for (const t of [...g.corp.hand]) g.move(t, 'discard')
  const stolen = add(g, 'jumon')
  g.addToScore(stolen, 'runner')
  const own = scored(g, 'jumon')
  const ronin = install(g, 'ronin', 'new')
  const junebug = install(g, 'project_junebug', 'new')
  const current = add(g, 'media_blitz')
  exercise(g.play(current), d => pick(d, stolen))
  while (g.corp.clicks) step(g, 'credit')
  step(g, 'end-turn')
  // Both triggers are pending. Keep the copy pending through the
  // original's resolution, then resume its separate target menu.
  g = reopen(g)
  step(g, 'choice', own)
  step(g, 'select', ronin)
  g = reopen(g)
  assert.equal(g.project('corp').focus?.uid, current.uid)
  step(g, 'select', junebug)
  for (const target of [ronin, junebug])
    assert.equal(g.installed('corp').find(t => t.uid === target.uid)?.counters.advancement, 2)
})
