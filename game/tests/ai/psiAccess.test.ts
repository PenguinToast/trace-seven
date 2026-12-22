import assert from 'node:assert/strict'
import test from 'node:test'
import { decide } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { run } from '../../ai/runner/runs.ts'
import { add, fixture, next, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

test('The Corp finishes Spin Doctor after the attacked remote disappears with Cezve in play', () => {
  const g = fixture()
  const doctor = rez(g, 'spin_doctor', 'new')
  const agenda = add(g, 'send_a_message', 'discard')
  put(g, 'cezve').counters.credit = 2
  const corp = hardPilot(g, 'corp')
  play(g.makeRun(doctor.server!), d => {
    // Standalone generators need the same empty-server cleanup as a live decision.
    g.check()
    return corp(d)
  })
  assert.equal(doctor.zone, 'other')
  assert.equal(agenda.zone, 'deck')
})

test('Save the break click when Self-destruct removes the remote during a forced encounter elsewhere', () => {
  const g = fixture()
  const blast = rez(g, 'self_destruct', 'new')
  const server = blast.server!
  rez(g, 'konjin', server)
  const ice = rez(g, 'bran_1_0', 'hq')
  g.manualWindows.runner = g.manualWindows.corp = true
  const runner = hardPilot(g, 'runner', { self_destruct: 1, konjin: 1, bran_1_0: 1, hedge_fund: 8 })
  let passed = false
  play(g.makeRun(server), d => {
    g.check()
    if (d.psiBid) return d.side === 'corp' ? 1 : 0
    if (d.traceBid) return d.side === 'corp' ? 0 : 1
    if (d.side === 'corp') {
      const target = g.run?.ice === ice ? blast : ice
      const i = d.options.findIndex(a => a.card === target.uid)
      return i < 0 ? next(d) : i
    }
    if (g.run?.ice !== ice || g.servers.some(s => s.id === server)) return next(d)
    assert.ok(d.options.some(a => a.kind === 'runner-ability'))
    const i = runner(d)
    assert.equal(d.options[i].kind, 'continue')
    passed = true
    return i
  })
  assert.ok(passed)
  assert.equal(g.run, undefined)
  assert.equal(g.runner.clicks, 4)
})

function site(id: string, corp: number, runner: number, grip: number) {
  const g = fixture('weyland_consortium_building_a_better_world', 'noise_hacker_extraordinaire')
  const prize = put(g, id, 'new')
  prize.rememberInstalled()
  rez(g, 'adrian_seis', prize.server)
  for (let i = 0; i < grip; i++) add(g, 'sure_gamble')
  g.runner.extraPoints = g.goal - 2
  const bids: number[] = []
  function breach() {
    g.corp.credits = corp
    g.runner.credits = runner
    g.check()
    try {
      play(g.makeRun(prize.server!), d => {
        if (!d.psiBid && d.phase !== 'access') return next(d)
        const v = decisionView(g, d)
        const list: Record<string, number> = d.side === 'runner' ? { [id]: 1, adrian_seis: 1 } : { sure_gamble: 3 }
        const pick = decide(v, 'hard', {}, list, true, 0.5)
        if (d.psiBid) bids.push(Number(pick.action.mode))
        return v.actions.indexOf(pick.action)
      })
    } catch (e) {
      if (!g.winner) throw e
    }
    return bids
  }
  return { g, breach }
}

test('Avoid a match that forces lethal access unless the hit can be prevented', () => {
  for (const shield of [false, true]) {
    const { g, breach } = site('fetal_ai', 0, 2, 1)
    if (shield) put(g, 'guru_davinder')
    assert.deepEqual(breach(), [0, shield ? 0 : 1])
    assert.equal(g.winner === 'runner', shield)
    assert.notEqual(g.winner, 'corp')
  }
})

test('The Corp can force access damage or deny a winning steal with the same defense', () => {
  for (const grip of [1, 2]) {
    const { g, breach } = site('city_works_project', 2, 0, grip)
    assert.deepEqual(breach(), [grip === 1 ? 0 : 1, 0])
    assert.equal(g.winner === 'corp', grip === 1)
    assert.notEqual(g.winner, 'runner')
  }
})

test('Reserve the cost of a winning asset trash and bid above that budget to deny it', () => {
  const free = site('director_haas', 0, 5, 1)
  assert.deepEqual(free.breach(), [0, 0])
  assert.equal(free.g.winner, 'runner')
  const funded = site('director_haas', 2, 5, 1)
  assert.deepEqual(funded.breach(), [1, 0])
  assert.ok(!funded.g.winner)
})

test('Cover both survivable bids when a forced encounter can flatline on a later subroutine', () => {
  for (const cash of [0, 10]) {
    const g = fixture('gamenet_where_dreams_are_real', 'virtual_intelligence_p_i_you_can_call_me_vic')
    rez(g, 'konjin', 'hq')
    rez(g, 'mestnichestvo', 'rd')
    const sentry = rez(g, 'seraph', 'new')
    put(g, 'carmen')
    put(g, 'cezve').counters.credit = 1
    put(g, 'fencer_fueno').counters.credit = 2
    add(g, 'sure_gamble')
    g.runner.credits = g.runner.clicks = 0
    g.corp.credits = cash
    let runnerBids: number[] = []
    let target: string | undefined
    const run = () => play(g.makeRun('hq'), d => {
      const v = decisionView(g, d)
      const pick = (roll: number) => decide(v, 'hard', {}, undefined, true, roll).action
      if (d.psiBid) {
        if (d.side === 'corp') {
          assert.equal(pick(0.5).mode, cash ? 2 : 0)
          // Reproduce a smaller bid that the Runner could have matched.
          return cash ? 1 : 0
        }
        assert.equal(v.psiBid?.available?.runner, 1)
        runnerBids = [0.45, 0.55].map(n => Number(pick(n).mode))
        return 0
      }
      if (d.side === 'corp' && d.options.some(o => o.card === sentry.uid)) {
        const a = pick(0.5)
        target = a.card
        return v.actions.indexOf(a)
      }
      return next(d)
    })
    if (cash) {
      assert.throws(run, () => g.winner === 'corp')
      assert.equal(target, sentry.uid)
    } else run()
    assert.deepEqual(runnerBids, cash ? [0, 1] : [0, 0])
  }
})

test('Preserve and spend exactly enough to pump and break the lethal row if the bids differ', () => {
  const g = fixture('gamenet_where_dreams_are_real', 'virtual_intelligence_p_i_you_can_call_me_vic')
  rez(g, 'konjin', 'hq')
  const sentry = rez(g, 'seraph', 'new')
  put(g, 'carmen')
  put(g, 'cezve').counters.credit = 2
  add(g, 'sure_gamble')
  g.runner.credits = 1
  g.runner.clicks = 0
  g.corp.credits = 4
  const rows: number[] = []
  play(g.makeRun('hq'), d => {
    if (d.side === 'corp') return d.psiBid ? 1 : next(d)
    const v = decisionView(g, d)
    const a = decide(v, 'hard', {}, { konjin: 1, seraph: 1 }, true, 0.99).action
    if (d.psiBid) assert.equal(a.mode, 0)
    if (a.subIndex !== undefined && v.run?.ice === sentry.uid) rows.push(a.subIndex)
    return v.actions.indexOf(a)
  })
  assert.deepEqual(rows, [1])
  assert.equal(g.runner.hand.length, 1)
})

test('Reject a forced loss before running and jack out before the inner encounter if already committed', () => {
  for (const defense of ['funded', 'broke', 'limited']) {
    const g = fixture('gamenet_where_dreams_are_real', 'virtual_intelligence_p_i_you_can_call_me_vic')
    rez(g, 'konjin', 'hq')
    rez(g, 'afshar', 'hq')
    rez(g, 'seraph', 'new')
    add(g, 'priority_requisition')
    put(g, 'shibboleth')
    put(g, 'carmen')
    const purse = put(g, 'cezve')
    purse.counters.credit = 2
    put(g, 'fencer_fueno').counters.credit = 2
    if (defense === 'limited') {
      const current = add(g, 'government_investigations')
      g.move(current, 'other')
      current.marks.resolving = 1
    }
    add(g, 'sure_gamble')
    g.runner.credits = 0
    g.runner.clicks = 1
    g.runner.extraPoints = 4
    g.corp.credits = defense === 'broke' ? 0 : 10
    g.check()
    const list = { konjin: 1, seraph: 1, afshar: 1, priority_requisition: 1, hedge_fund: 8 }
    const options = g['clickActions']('runner')
    const x = context(decisionView(g, { phase: 'action', side: 'runner', options }), 'hard', {}, list, true)
    const doomed = defense === 'funded'
    assert.equal(run(x, x.server('hq')!).score < 0, doomed)
    let movement: string | undefined
    const attack = () => play(options.find(a => a.server === 'hq')!.exec!(), d => {
      if (d.side === 'corp') return d.psiBid ? 0 : next(d)
      const v = decisionView(g, d)
      const a = decide(v, 'hard', {}, list, true, 0).action
      if (v.phase === 'movement' && !movement) {
        // Afshar spent half the central credits. The companion only
        // pays after success and cannot match a two-credit bid.
        assert.equal(purse.counters.credit, 1)
        movement = a.kind
      }
      return v.actions.indexOf(a)
    })
    if (doomed) attack()
    else assert.throws(attack, () => g.winner === 'runner')
    assert.equal(movement, doomed ? 'jack-out' : 'continue')
  }
})
