import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { accessResult, trashQuote } from '../../ai/runner/accessResult.ts'
import { closeRun, runBoundary } from '../../ai/runner/boundary.ts'
import { freeAccess } from '../../ai/runner/freeAccess.ts'
import { breachGoal } from '../../ai/runner/breachGoals.ts'
import { finishBreach } from '../../ai/runner/finishBreach.ts'
import { launch } from '../../ai/runner/passage.ts'
import { routeOdds, run } from '../../ai/runner/runs.ts'
import { serverStealTax } from '../../ai/serverSteal.ts'
import { positionBudget, view } from '../../engine/replayBoard.ts'
import { add, fixture, next, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

function attack(g: ReturnType<typeof fixture>, site: string, list: Record<string, number> = { hedge_fund: 8 }) {
  const x = context(decisionView(g, { phase: 'action', side: 'runner', options: g['clickActions']('runner') }),
    'hard', {}, list)
  return runBoundary(launch(x, x.server(site)!)!).find(b => b.kind === 'access')!
}

test('A rezzed steal tax trashed first still prices this server until the run ends', () => {
  for (const [id, kind, price] of [
    ['reboot_red_herrings', 'credits', 5], ['strongbox', 'clicks', 1], ['reboot_ben_musashi', 'net', 2],
    ['daniela_jorge_inacio', 'grip', 2], ['old_hollywood_grid', 'copy', 1],
  ] as const) {
    const g = fixture()
    put(g, 'neutralize_all_threats')
    for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
    const tax = rez(g, id, 'rd'), agenda = add(g, 'project_atlas', 'deck')
    const start = attack(g, 'rd', { hedge_fund: 8, [id]: 1, project_atlas: 1 })
    const trash = accessResult(start, start.x.server('rd')!.root[0], 1)!
    assert.equal(trash.kind, 'trash', id)
    const { x } = trash.boundary
    assert.equal(serverStealTax(x.server('rd'), kind), price, id)
    assert.equal(serverStealTax(x.server('hq'), kind), 0)
    const result = accessResult(trash.boundary, { id: agenda.id, uid: agenda.uid })!
    assert.equal(result.kind, kind === 'copy' ? 'leave' : 'steal', id)
    const end = closeRun(result.boundary)!
    assert.equal(serverStealTax(end.server('rd'), kind), 0)
    let checked = false
    g.runner.clicks--
    play(g.makeRun('rd'), d => {
      if (d.options.some(o => o.pickPurpose === 'access' && o.card === tax.uid))
        return d.options.findIndex(o => o.card === tax.uid)
      if (d.phase === 'access' && d.focus === agenda) {
        const publicBoard = decisionView(g, d)
        assert.ok(view(JSON.parse(JSON.stringify(publicBoard)), positionBudget()))
        assert.equal(serverStealTax(publicBoard.servers.find(s => s.id === 'rd'), kind), price)
        checked = true
        return d.options.findIndex(o => o.access === result.kind)
      }
      return next(d)
    })
    assert.ok(checked, id)
    assert.equal(g.runner.hand.length, end.v.runner.hand.length, id)
    assert.equal(g.runner.credits, end.v.runner.credits, id)
    assert.equal(g.runner.clicks, end.v.runner.clicks, id)
    assert.equal(g.runner.points, end.v.runner.points, id)
    assert.equal(serverStealTax(g.project('runner').servers.find(s => s.id === 'rd'), kind), 0)
  }
})

test('An exposed defense can deny a known win only when the Corp can pay to rez it', () => {
  for (const funded of [true, false]) {
    const g = fixture()
    put(g, 'red_herrings', 'rd')
    add(g, 'napd_contract', 'deck')
    g.runner.credits = 7
    g.runner.extraPoints = g.goal - 2
    g.corp.credits = Number(funded)
    g.check()
    const publicBoard = decisionView(g, { phase: 'action', side: 'runner', options: g['clickActions']('runner') })
    const site = publicBoard.servers.find(s => s.id === 'rd')!
    site.root[0].seenId = 'red_herrings'
    const x = context(publicBoard, 'hard', {}, { hedge_fund: 8, red_herrings: 1, napd_contract: 1 })
    x.rd = ['napd_contract']
    assert.equal(routeOdds(x, site, '', 1, { byAgenda: true })?.agendaReach?.get('napd_contract') ?? 0, Number(!funded))
    assert.equal(!!run(x, site).prize, !funded)
    const start = runBoundary(launch(x, site)!).find(b => b.kind === 'access')!
    const seen = [{ ...site.root[0], id: 'red_herrings' }, { id: 'napd_contract', uid: 'top' }]
    const result = finishBreach(start, seen, breachGoal(start.x, site)!)
    if (funded) assert.equal(result, undefined)
    else assert.equal(result?.x.v.runner.points, g.goal)
    assert.ok(!site.root[0].rezzed && !site.root[0].id)
  }
})

test('A mandatory trash must wait until after a possible taxed steal from the central pile', () => {
  const g = fixture()
  put(g, 'neutralize_all_threats')
  const tax = rez(g, 'red_herrings', 'rd'), prize = add(g, 'napd_contract', 'deck')
  g.runner.credits = 9
  const list = { hedge_fund: 8, red_herrings: 1, napd_contract: 1 }
  const start = attack(g, 'rd', list), site = start.x.server('rd')!
  const seen = [site.root[0], { id: prize.id, uid: prize.uid }]
  const result = finishBreach(start, seen, breachGoal(start.x, site)!)!
  assert.equal(result.x.v.runner.points, 2)
  assert.equal(result.x.v.runner.credits, 0)
  const pilot = hardPilot(g, 'runner', list)
  play(g.makeRun('rd'), d => d.options.some(o => o.pickPurpose === 'access') || d.phase === 'access' ? pilot(d) : next(d))
  assert.ok(g.runner.scored.includes(prize))
  assert.equal(tax.zone, 'installed')
  assert.equal(g.runner.credits, 0)
})

test('Remove stacked taxes before returning to an agenda, retaining cash if a spare click can pay', () => {
  for (const [clicks, credits, wins, guard, agenda] of [
    [2, 6, true, 'strongbox', 'napd_contract'],
    [2, 5, false, 'strongbox', 'napd_contract'],
    [3, 5, true, 'strongbox', 'napd_contract'],
    [2, 5, true, 'old_hollywood_grid', 'project_atlas'],
  ] as const) {
    const g = fixture(), box = rez(g, guard, 'new'), site = box.server!
    const bill = rez(g, 'red_herrings', site)
    const prize = put(g, agenda, site)
    prize.counters.advancement = 2
    g.runner.extraPoints = g.corp.extraPoints = g.goal - 2
    g.runner.clicks = clicks
    g.runner.credits = credits
    g.check()
    const list = { hedge_fund: 8, [guard]: 1, red_herrings: 1, [agenda]: 1 }
    const start = attack(g, site, list), room = start.x.server(site)!
    const seen = room.root.map(f => f.uid === prize.uid ? { ...f, id: prize.id } : f)
    const first = finishBreach(start, seen, breachGoal(start.x, room)!)!.x
    assert.equal(first.v.runner.points, g.goal - 2)
    const again = first.server(site)!
    const second = runBoundary(launch(first, again)!).find(b => b.kind === 'access')!
    const result = finishBreach(second, again.root, breachGoal(second.x, again)!)!
    assert.equal(result.x.v.runner.points >= g.goal, wins, clicks + ' clicks, ' + credits + ' credits')

    const pilot = hardPilot(g, 'runner', list), order: string[] = []
    function visit() {
      const options = g['clickActions']('runner')
      // Force both visits in the shortfall control to check the result
      // even if the pilot has already ruled out the second trip.
      const action = wins ? options[pilot({ side: 'runner', phase: 'action', options })] :
        options.find(a => a.kind === 'run' && a.server === site)!
      assert.equal(action.server, site)
      return action.exec!()
    }
    play(visit(), d => {
      if (d.phase === 'access') order.push(d.focus!.id)
      return pilot(d)
    })
    assert.deepEqual(order, [prize.id, bill.id, box.id])
    assert.equal(g.runner.credits, first.v.runner.credits)
    assert.equal(g.runner.clicks, first.v.runner.clicks)
    assert.deepEqual(g.corp.discard.map(f => f.id), first.v.corp.discard.map(f => f.id))
    try { play(visit(), pilot) } catch (e) { if (!g.winner) throw e }
    assert.equal(g.winner === 'runner', wins)
  }
})

test('An unaffordable first trash still satisfies the directive. Encryption Protocol taxes installed cards', () => {
  const g = fixture()
  put(g, 'neutralize_all_threats')
  const team = rez(g, 'reboot_dedicated_response_team', 'new')
  rez(g, 'encryption_protocol', 'new')
  g.runner.credits = 4
  const first = attack(g, team.server!)
  const f = first.x.server(team.server)!.root[0]
  assert.equal(trashQuote(first.x, f, first.budget), undefined)
  const left = accessResult(first, f)!
  assert.equal(left.kind, 'leave')
  assert.equal(left.boundary.x.v.runner.trashableAccess, true)
  assert.equal(trashQuote(first.x, f, { ...first.budget, credits: 5 })?.cost, 5)
  play(g.makeRun(team.server!), next)
  assert.equal(g.project('runner').runner.trashableAccess, true)
  assert.equal(g.runner.credits, 4)
})

test('An observed central asset pays a forced trash once, using restricted credits before ordinary cash', () => {
  for (const forced of [false, true]) {
    const g = fixture()
    add(g, 'private_contracts')
    if (forced) put(g, 'neutralize_all_threats')
    put(g, 'scrubber').counters.credit = 2
    g.runner.credits = 3
    const first = attack(g, 'hq')
    const hit = accessResult(first, { id: 'private_contracts', uid: 'observed' })!
    assert.equal(hit.kind, forced ? 'trash' : 'leave')
    const after = closeRun(hit.boundary)!
    const pilot = hardPilot(g, 'runner', { private_contracts: 1, hedge_fund: 8 })
    play(g.makeRun('hq'), d => d.phase === 'access' ? pilot(d) : next(d))
    assert.equal(after.v.runner.credits, g.runner.credits)
    assert.equal(after.v.corp.discard.length, g.corp.discard.length)
    assert.equal(after.v.rig.find(t => t.id === 'scrubber')!.counters!.credit, forced ? 0 : 2)
    assert.equal(first.x.v.corp.hand.length, 1)
  }
})

test('An asset behind an operation in Archives satisfies Adam’s directive and saves the next steal fee', () => {
  for (const asset of [false, true]) {
    const g = fixture(undefined, 'adam_compulsive_hacker')
    put(g, 'neutralize_all_threats')
    put(g, 'r_d_interface')
    if (asset) add(g, 'pad_campaign', 'discard').faceup = true
    add(g, 'hedge_fund', 'discard').faceup = true
    add(g, 'napd_contract', 'deck')
    add(g, 'private_contracts', 'deck')
    const top = g.corp.deck.slice(0, 2).map(({ uid, id }) => ({ uid, id }))
    g.runner.credits = 5
    const list = { hedge_fund: 9, pad_campaign: Number(asset), napd_contract: 1, private_contracts: 1 }
    const first = attack(g, 'archives', list)
    const goal = breachGoal(first.x, first.x.server('archives')!)!
    const { x } = finishBreach(first, first.x.v.corp.discard, goal)!
    const second = runBoundary(launch(x, x.server('rd')!)!).find(b => b.kind === 'access')!
    const hit = accessResult(second, top[0], 1)!
    const prize = accessResult(hit.boundary, top[1])!
    assert.equal(hit.kind, asset ? 'leave' : 'trash')
    assert.equal(prize.kind, asset ? 'steal' : 'leave')
    const pilot = hardPilot(g, 'runner', list)
    for (const site of ['archives', 'rd'])
      play(g.makeRun(site), d => d.phase === 'access' ? pilot(d) : next(d))
    assert.equal(g.runner.points, prize.points)
    assert.equal(g.runner.credits, prize.boundary.budget.credits)
  }
})

test('An Archives steal skips Fetal access damage, pays its fee and shares a first-steal trigger across the breach', () => {
  const g = fixture('jinteki_personal_evolution')
  add(g, 'fetal_ai', 'discard').faceup = true
  add(g, 'project_atlas', 'discard').faceup = true
  rez(g, 'phat_gioan_baotixita', 'new')
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  g.corp.badPub = 1
  g.runner.credits = 1
  const start = attack(g, 'archives')
  const first = accessResult(start, start.x.v.corp.discard.find(f => f.id === 'fetal_ai')!, 1)!
  assert.equal(first.boundary.budget.hand, 1)
  const second = accessResult(first.boundary, first.boundary.x.v.corp.discard[0])!
  const done = closeRun(second.boundary)!
  assert.equal(done.v.runner.hand.length, 0)
  assert.equal(done.v.runner.credits, 0)
  assert.equal(done.v.runner.points, 4)
  assert.equal(done.v.corp.discard.length, 0)
})

test('A second run can recover points by trashing The Board, but cannot steal twice from Haarpsichord', () => {
  const g = fixture('haarpsichord_studios_entertainment_unleashed')
  const site = rez(g, 'the_board', 'new').server!
  add(g, 'project_atlas', 'discard').faceup = true
  add(g, 'project_atlas', 'discard').faceup = true
  put(g, 'brain_chip')
  const start = attack(g, 'archives')
  const first = accessResult(start, start.x.v.corp.discard[0], 1)!
  assert.equal(first.points, 1)
  const second = accessResult(first.boundary, first.boundary.x.v.corp.discard[0])!
  assert.equal(second.kind, 'leave')
  const x = closeRun(second.boundary)!
  const board = runBoundary(launch(x, x.server(site)!)!).find(b => b.kind === 'access')!
  const trash = accessResult(board, x.server(site)!.root[0])!
  assert.equal(trash.points, 3)
  assert.equal(trash.boundary.x.v.runner.handSize, start.x.v.runner.handSize + 4)
  assert.equal(trash.boundary.x.v.runner.points, 4)
})

test('Access damage with an unknown grip survivor cannot guarantee a follow-up when a trash may draw three', () => {
  const g = fixture()
  add(g, 'ive_had_worse')
  add(g, 'sure_gamble')
  add(g, 'shock', 'discard').faceup = true
  const b = attack(g, 'archives')
  assert.equal(accessResult(b, b.x.v.corp.discard[0]), undefined)
})

test('At match point, inspect a large unknown Archives for free unless a reveal or jack-out changes resources', () => {
  const g = fixture()
  g.runner.extraPoints = g.goal - 1
  g.check()
  put(g, 'corroder')
  for (const id of ['hedge_fund', 'project_atlas', 'sds_drone_deployment', 'hedge_fund', 'project_atlas'])
    add(g, id, 'discard').faceup = false
  function free(extra: Record<string, number> = {}) {
    const menu = { side: 'runner', phase: 'action', options: g['clickActions']('runner') } as const
    const x = context(decisionView(g, menu), 'hard', {},
      { hedge_fund: 10, project_atlas: 2, sds_drone_deployment: 1, ...extra })
    const exits = runBoundary(launch(x, x.server('archives')!)!)
    return freeAccess(exits.find(b => b.kind === 'jack')!, exits.find(b => b.kind === 'access')!)
  }
  assert.equal(free(), true)
  assert.equal(free({ cyberdex_virus_suite: 1 }), false)
  assert.equal(free({ shock: 1 }), false)
  put(g, 'au_revoir')
  assert.equal(free(), false)
})
