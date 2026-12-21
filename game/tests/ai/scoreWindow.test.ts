import test from 'node:test'
import assert from 'node:assert/strict'
import { context } from '../../ai/context.ts'
import { fastWindow, scoreWindow } from '../../ai/runner/scoreWindow.ts'
import { add, fixture, put, rez } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

test('A blind scoring estimate counts plausible agendas, advanceable alternatives and only the winning share', () => {
  const g = fixture('haas_bioroid_engineering_the_future')
  const root = put(g, 'project_junebug', 'new')
  root.counters.advancement = 1
  g.corp.extraPoints = g.goal - 2
  g.corp.credits = 3
  g.check()
  const v = decisionView(g, { side: 'runner', phase: 'action', options: [] })
  const list = { project_junebug: 3, napd_contract: 2, breaking_news: 1, oaktown_renovation: 3 }
  const x = context(v, 'hard', {}, list), site = x.server(root.server)!
  const rich = scoreWindow(x, site)
  assert.ok(rich.agenda > 0 && rich.agenda <= 0.5)
  assert.ok(Math.abs(rich.ready - rich.agenda) < 1e-9)
  assert.ok(Math.abs(rich.wins - rich.agenda * 2 / 3) < 1e-9)
  assert.equal(rich.candidates.length, 2)
  const poor = scoreWindow(x, site, 1)
  assert.equal(poor.wins, 0)
  assert.deepEqual(poor.candidates.map(a => a.id), ['breaking_news'])
  const checked = context(v, 'hard', { knownRoots: { [site.root[0].uid]: 'project_junebug' } }, list)
  assert.equal(scoreWindow(checked, checked.server(site.id)!).agenda, 0)
})

test('A visible discount and campaign payout can fund a next-turn score, but only in that server', () => {
  const g = fixture('haas_bioroid_engineering_the_future')
  const a = put(g, 'napd_contract', 'new')
  const b = put(g, 'napd_contract', 'new')
  rez(g, 'sansan_city_grid', a.server!)
  rez(g, 'adonis_campaign', 'new')
  g.corp.credits = 0
  const v = decisionView(g, { side: 'runner', phase: 'action', options: [] })
  const x = context(v, 'hard', {}, { napd_contract: 2, sansan_city_grid: 1, adonis_campaign: 1 })
  assert.equal(scoreWindow(x, x.server(a.server)!).ready, 1)
  assert.equal(scoreWindow(x, x.server(b.server)!).ready, 0)
})

test('An identified facedown asset is no agenda and stays unrezzed in the Runner forecast', () => {
  const g = fixture()
  const asset = put(g, 'spin_doctor', 'new')
  const other = put(g, 'project_atlas', 'new')
  const v = decisionView(g, { side: 'runner', phase: 'action', options: [] })
  const exposed = v.servers.find(s => s.id === asset.server)!.root[0]
  exposed.seenId = 'spin_doctor'
  const x = context(v, 'hard', {}, { spin_doctor: 1, project_atlas: 1 })
  const seen = x.server(asset.server)!
  assert.equal(scoreWindow(x, seen).agenda, 0)
  assert.equal(seen.root[0].facedown, true)
  assert.ok(!seen.root[0].rezzed)
  assert.equal(exposed.id, undefined)
  assert.ok(scoreWindow(x, x.server(other.server)!).agenda > 0)
})

test('A possible accelerator must be payable and more credible in the next draw than below it', () => {
  const g = fixture('haas_bioroid_engineering_the_future')
  const prize = put(g, 'napd_contract', 'new')
  add(g, 'biotic_labor', 'deck')
  g.corp.credits = 8
  const v = decisionView(g, { side: 'runner', phase: 'action', options: [] })
  const x = context(v, 'hard', {}, { napd_contract: 1, biotic_labor: 1, hedge_fund: 8 })
  const site = x.server(prize.server)!
  const blind = scoreWindow(x, site).ready
  assert.ok(blind > 0 && blind < 1)
  assert.equal(scoreWindow(x, site, 7).ready, 0)
  assert.equal(scoreWindow({ ...x, rd: ['hedge_fund', 'biotic_labor'] }, site).ready, 0)
  assert.equal(scoreWindow({ ...x, rd: ['biotic_labor'] }, site).ready, 1)
})

test('A successful run denies a Tennin counter. A funded sequence of repeat advances remains live', () => {
  const g = fixture('tennin_institute_the_secrets_within')
  const prize = put(g, 'napd_contract', 'new')
  const v = () => decisionView(g, { side: 'runner', phase: 'action', options: [] })
  const ready = (success: boolean, bank: number) => {
    const x = context(v(), 'hard', { success }, { napd_contract: 1 })
    return scoreWindow(x, x.server(prize.server)!, bank).ready
  }
  assert.equal(ready(false, 3), 1)
  assert.equal(ready(true, 4), 0)
  rez(g, 'wage_workers', 'new')
  assert.equal(ready(true, 3), 0)
  assert.equal(ready(true, 4), 1)
})

test('An agenda in a central needs an install click and cannot also supply its own acceleration', () => {
  const g = fixture('haas_bioroid_engineering_the_future')
  const prize = put(g, 'project_vitruvius', 'new')
  g.corp.credits = 9
  g.corp.hand.length = 0
  const read = () => context(decisionView(g, { side: 'runner', phase: 'action', options: [] }),
    'hard', {}, { project_vitruvius: 3, biotic_labor: 2 })
  const emptyHQ = read()
  assert.equal(scoreWindow(emptyHQ, emptyHQ.server(prize.server)!).ready, 1)
  assert.equal(fastWindow(emptyHQ).ready, 0)
  add(g, 'biotic_labor')
  const possible = fastWindow(read())
  assert.ok(possible.ready > 0 && possible.ready < possible.agenda)
  const upgrade = rez(g, 'sansan_city_grid', 'new')
  const live = fastWindow(read())
  assert.equal(live.ready, live.agenda)
  g.move(upgrade, 'discard')
  g.corp.credits = 2
  assert.equal(fastWindow(read()).ready, 0)
})
