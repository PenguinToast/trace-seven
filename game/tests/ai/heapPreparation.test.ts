import { decisionView, hardPilot } from './pilot.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { decide, type Memory } from '../../ai.ts'
import { observeDecision } from '../../ai/memory.ts'
import { rememberIntent } from '../../ai/intent.ts'
import { runOffers } from '../../ai/runner/setupTurn.ts'
import { opening, project, setup } from '../../ai/runner/setup.ts'
import { cardAbilities } from '../../engine/actions.ts'
import { search } from '../../ai/search.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'

test('A start-window heap install binds the payment, physical copy and host through three menus', () => {
  const g = fixture()
  const chip = put(g, 'simulchip')
  const keep = put(g, 'corroder')
  const spend = put(g, 'corroder')
  const spare = add(g, 'kyuban', 'discard')
  const restore = add(g, 'kyuban', 'discard')
  rez(g, 'ice_wall', 'hq')
  const host = rez(g, 'ice_wall', 'rd')
  const memory: Memory = {}
  let paid = false
  play(g.window('start-window'), d => {
    g['current'] = d
    if (d.side !== 'runner') return d.options.findIndex(a => a.kind === 'continue')
    const v = g.project('runner')
    if (paid) {
      const next = decide(v, 'hard', memory, { ice_wall: 2 })
      return v.actions.findIndex(a => a.key === next.action.key)
    }
    const x = observeDecision(v, 'hard', memory, { ice_wall: 2 })
    const line = search(opening(x), setup(x, 'turn'), s => {
      const t = s.bindings?.[chip.uid]
      if (t?.sacrifice === spend.uid && t.target === restore.uid && t.card === host.uid) return 1
    })!
    assert.equal(line.action.card, chip.uid)
    const board = project(x, line.state)
    assert.equal(board.v.phase, 'start-window')
    assert.equal(board.v.runner.memory, v.runner.memory)
    assert.equal(board.v.runner.clicks, v.runner.clicks)
    assert.ok(board.v.runner.discard.some(t => t.uid === spend.uid))
    assert.ok(!board.v.runner.discard.some(t => t.uid === restore.uid))
    assert.equal(board.server('rd')!.ice[0].hosted?.[0].uid, restore.uid)
    const pass = setup(board, 'turn').find(m => m.action?.kind === 'continue')!
    const next = project(board, pass.step(opening(board))!)
    assert.equal(next.v.phase, 'action')
    assert.ok(setup(next, 'turn').some(m => !m.action && m.label === 'draw'))
    assert.ok(!setup(next, 'turn').some(m => m.action?.card === chip.uid))
    rememberIntent(x, { action: line.action, score: 1, reason: '', installChoice: line.state.bindings![chip.uid] }, memory)
    paid = true
    return v.actions.findIndex(a => a.key === line.action.key)
  })
  assert.ok(paid)
  assert.equal(keep.zone, 'installed')
  assert.equal(spend.zone, 'discard')
  assert.equal(restore.host, host)
  assert.equal(spare.zone, 'discard')
})

test('Shared setup carries a first-draw bonus and counter withdrawals through replanning', () => {
  const g = fixture()
  put(g, 'symmetrical_visage')
  const bank = put(g, 'liberated_account')
  bank.counters.credit = 6
  g.runner.credits = 0
  g['current'] = { side: 'runner', phase: 'action', options: [...g['basics']('runner'), ...cardAbilities(g, 'runner', { phase: 'action' })] }
  let x = observeDecision(g.project('runner'), 'hard', {}, { hedge_fund: 3 })
  for (const [label, money] of [['draw', 1], ['liberated_account', 5], ['draw', 5], ['liberated_account', 7]] as const) {
    const step = setup(x, 'turn').find(m => m.label === label)!
    x = project(x, step.step(opening(x))!)
    assert.equal(x.v.runner.credits, money)
  }
  assert.equal(x.v.runner.clicks, 0)
  assert.ok(!x.v.rig.some(t => t.uid === bank.uid))
  assert.ok(x.v.runner.hand.every(t => !t.id))
})

test('A projected central attempt opens remotes but cannot enable first-action plays or unpaid doubles', () => {
  const g = fixture('jinteki_replicating_perfection')
  const prize = put(g, 'napd_contract', 'new')
  add(g, 'early_bird')
  add(g, 'diversion_of_funds')
  add(g, 'dirty_laundry')
  g['current'] = { side: 'runner', phase: 'action', options: [...g['basics']('runner')] }
  const x = observeDecision(g.project('runner'), 'hard', {}, { napd_contract: 1 })
  const initial = [...runOffers(x, true)]
  assert.ok(initial.length && initial.every(t => t.action && x.v.actions.includes(t.action)))
  assert.ok(!initial.some(t => t.site.id === prize.server))
  const v = { ...x.v, actions: [], runner: { ...x.v.runner, clicks: 1 } }
  const after = [...runOffers({ ...x, v, m: { ...x.m, runs: { rd: 1 } } }, false)]
  assert.ok(after.some(t => t.site.id === prize.server && t.via === 'dirty_laundry'))
  assert.ok(after.every(t => !t.action && !['early_bird', 'diversion_of_funds'].includes(t.via)))
})

test('A pre-action sacrifice earns the next run’s steal payment only on the passable host', () => {
  for (const site of ['hq', 'rd']) {
    const g = fixture('jinteki_replicating_perfection')
    const prize = put(g, 'napd_contract', 'new')
    prize.rememberInstalled()
    rez(g, 'tollbooth', site)
    const host = rez(g, 'enigma', site)
    const keep = put(g, 'yog_0')
    const spend = put(g, 'corroder')
    put(g, 'simulchip')
    const tool = add(g, 'kyuban', 'discard')
    g.runner.extraPoints = g.goal - 2
    g.runner.deck.length = 0
    g.runner.credits = 2
    g.runner.clicks = 2
    g.check()
    const list = { napd_contract: 1, enigma: 1, tollbooth: 1, hedge_fund: 8 }
    const memory: Memory = {}
    const answer = hardPilot(g, 'runner', list, memory)
    play(g.window('start-window'), answer)
    assert.equal(spend.zone, 'discard')
    assert.equal(keep.zone, 'installed')
    assert.equal(tool.host, host)
    function act(server: string) {
      const options = g['clickActions']('runner')
      const v = decisionView(g, { side: 'runner', phase: 'action', options })
      const pick = decide(v, 'hard', memory, list)
      assert.equal(pick.action.server, server)
      play(options[v.actions.indexOf(pick.action)].exec!(), answer)
    }
    act(site)
    assert.equal(g.runner.credits, 4)
    assert.throws(() => act(prize.server!), () => g.winner === 'runner')
  }
})
