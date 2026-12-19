import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { centralExposure } from '../../ai/corp/centralAccess.ts'
import { rank } from '../../ai/policy.ts'
import { add, fixture, put, rez } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

test('On the last click, cover winning steals through a bioroid before taking more mining income', () => {
  const g = fixture()
  g.active = 'corp'
  g.runner.extraPoints = g.goal - 2
  g.check()
  rez(g, 'ansel_1_0')
  rez(g, 'regolith_mining_license', 'new')
  for (const id of ['project_ingatan', 'send_a_message', 'palisade', 'n_pot']) add(g, id)
  g.runner.credits = 9
  g.corp.credits = 8
  g.corp.clicks = 1
  const v = decisionView(g, { phase: 'action', side: 'corp', options: [...g['basics']('corp')] })
  const pick = rank(context(v, 'hard', {}, { sure_gamble: 8 }))!.action
  assert.equal(pick.server, 'hq')
  // The Runner can pay N-Pot and still click through Ansel.
  assert.equal(pick.id, 'palisade')
})

test('Draw a known winning agenda into protected HQ, but leave it in protected R&D', () => {
  for (const guarded of ['hq', 'rd']) {
    const g = fixture()
    g.active = 'corp'
    g.runner.extraPoints = g.goal - 2
    g.check()
    rez(g, 'maskirovka', guarded)
    add(g, 'offworld_office', 'deck')
    g.corp.clicks = 1
    const v = decisionView(g, { phase: 'action', side: 'corp', options: [...g['basics']('corp')] })
    v.decklist = { hedge_fund: 8, maskirovka: 1, offworld_office: 1 }
    const x = { ...context(v, 'hard', {}, {}), rd: ['offworld_office'] }
    assert.equal(rank(x)!.action.kind, guarded === 'hq' ? 'draw' : 'credit')
  }
})

function board() {
  const g = fixture()
  g.active = 'corp'
  g.runner.extraPoints = g.goal - 2
  g.check()
  add(g, 'offworld_office')
  for (let i = 0; i < 3; i++) add(g, 'hedge_fund')
  add(g, 'offworld_office', 'deck')
  function view(list: Record<string, number> = {}) {
    const v = g.project('corp')
    v.decklist = { hedge_fund: 11, offworld_office: 2 }
    return context(v, 'hard', {}, list)
  }
  return { g, view }
}

test('Arissana keeps a fetched Gauss for repeat HQ runs and pays for the tutor only once', () => {
  const { g, view } = board()
  rez(g, 'palisade', 'hq')
  g.runner.identity.id = 'arissana_rocha_nahu_street_artist'
  g.runner.credits = 8 // Two to search, two to install, one per encounter.
  add(g, 'self_modifying_code')
  function risk(id: string) {
    const x = view({ self_modifying_code: 1, gauss: 1 })
    x.opponent!.held = [id]
    return centralExposure(x, 'hq').win
  }
  // The direct install can also stay in play by using a basic click.
  assert.equal(risk('gauss'), 1 - (3 / 4) ** 3)
  assert.equal(risk('self_modifying_code'), 1 - (3 / 4) ** 4)
  add(g, 'gauss', 'discard').faceup = true
  assert.equal(risk('self_modifying_code'), 0)
})

test('Four open HQ breaches resample four cards and only the first uses Docklands Pass', () => {
  const { g, view } = board()
  put(g, 'docklands_pass')
  const x = view()
  const chance = 1 - 0.5 * (3 / 4) ** 3
  const risk = centralExposure(x, 'hq')
  assert.equal(risk.distinct, 4 * chance)
  assert.equal(risk.hit, chance)
  assert.equal(risk.win, chance)
  const removed = x.v.corp.hand.find(f => f.id === 'offworld_office')
  assert.equal(centralExposure(x, 'hq', removed).hit, 0)
})

test('Overclock can pay for one expensive breach without funding a repeat run', () => {
  const { g, view } = board()
  rez(g, 'maskirovka')
  rez(g, 'maskirovka')
  put(g, 'curupira')
  add(g, 'sure_gamble')
  g.runner.credits = 1
  const x = view({ overclock: 1, sure_gamble: 8 })
  const held = (id: string) => centralExposure({ ...x, opponent: { ...x.opponent!, held: [id] } }, 'hq')
  assert.equal(held('sure_gamble').win, 0)
  assert.equal(held('overclock').win, 0.25)
})

test('When Arruaceiras Crew can trash the only ice, later HQ runs are free', () => {
  const { g, view } = board()
  rez(g, 'maskirovka')
  put(g, 'arruaceiras_crew')
  g.runner.credits = 2
  assert.equal(centralExposure(view(), 'hq').win, 0)
  put(g, 'leech').counters.virus = 1
  assert.equal(centralExposure(view(), 'hq').win, 1 - 0.75 ** 4)
})

test('Known and possible HQ events widen one breach at a price', () => {
  const { g, view } = board()
  add(g, 'sure_gamble')
  const list = { tailgate: 1, sure_gamble: 8 }
  const ordinary = centralExposure(view(), 'hq')
  const x = view(list)
  const held = (id: string) => centralExposure({ ...x, opponent: { ...x.opponent!, held: [id] } }, 'hq')
  const wide = held('tailgate')
  assert.equal(wide.hit, 1 - 0.25 * (3 / 4) ** 3)
  assert.equal(held('sure_gamble').hit, ordinary.hit)
  assert.ok(Math.abs(centralExposure(x, 'hq').hit - (ordinary.hit * 8 + wide.hit) / 9) < 1e-10)
  g.runner.credits = 0
  // Three money clicks fund Tailgate. One three-card breach still competes
  // with four basic runs, but cannot be followed by those same runs.
  const broke = view(list)
  assert.equal(centralExposure({ ...broke, opponent: { ...broke.opponent!, held: ['tailgate'] } }, 'hq').hit, 0.75)
})

test('Alternate breaches overlap R&D, and only direct Conduit runs grow the depth', () => {
  const { g, view } = board()
  put(g, 'eru_ayase_pessoa')
  put(g, 'beatriz_friere_gonzalez')
  assert.equal(centralExposure(view(), 'rd').distinct, 2)
  put(g, 'conduit').counters.virus = 1
  const result = centralExposure(view(), 'rd')
  assert.equal(result.distinct, 5)
  assert.ok(Math.abs(result.win - 5 / 9) < 1e-10)
  g.corp.deck.reverse()
  assert.deepEqual(centralExposure(view(), 'rd'), result)
  rez(g, 'maskirovka', 'rd')
  const guarded = view()
  assert.equal(centralExposure({ ...guarded, rd: ['hedge_fund', 'offworld_office'] }, 'rd').win, 1)
  assert.equal(centralExposure(guarded, 'rd').distinct, 2)
})

test('An unaffordable breaker cannot open a stopped central, and the gate consumes clicks or credits', () => {
  const { g, view } = board()
  rez(g, 'manegarm_skunkworks')
  g.runner.credits = 0
  assert.equal(centralExposure(view(), 'hq').distinct, 1)
  rez(g, 'maskirovka')
  add(g, 'sure_gamble')
  assert.equal(centralExposure(view({ curupira: 1 }), 'hq').distinct, 0)
  g.runner.credits = 30
  const x = view({ curupira: 1 })
  const risk = centralExposure(x, 'hq')
  assert.ok(risk.distinct > 0 && risk.distinct < 1)
})

test('A full rig can give up Cezve to cover HQ, but only the other Cezve can fund the run', () => {
  const { g, view } = board()
  put(g, 'cezve')
  put(g, 'cezve')
  put(g, 'conduit')
  put(g, 'cupellation')
  rez(g, 'maskirovka')
  add(g, 'sure_gamble')
  const estimate = (credits: number) => {
    g.runner.credits = credits
    const x = view({ curupira: 1 })
    return centralExposure({ ...x, opponent: { ...x.opponent!, held: ['curupira'] } }, 'hq')
  }
  // With two clicks to gain money and one to install, three in the pool
  // plus two recurring credits just cover installation and the first break.
  assert.equal(estimate(2).hit, 0)
  assert.equal(estimate(3).hit, 0.25)
})

test('Installed credits charge The Twinning only once across repeated runs', () => {
  const { g, view } = board()
  rez(g, 'maskirovka')
  put(g, 'curupira')
  put(g, 'cezve')
  const twin = put(g, 'the_twinning')
  twin.counters.power = 2
  // Three counters yield two additional cards, then one, then two singles.
  const risk = centralExposure(view(), 'hq')
  assert.equal(risk.hit, 1 - 0.25 * 0.5 * (3 / 4) ** 2)
})

test('Cataloguer needs one counter to order R&D and two more to take a pair through one run', () => {
  const { g, view } = board()
  add(g, 'offworld_office', 'deck')
  g.runner.extraPoints = g.goal - 4
  g.check()
  const tool = put(g, 'cataloguer')
  function estimate(n: number) {
    tool.counters.power = n
    const x = view()
    x.v.decklist!.offworld_office++
    return centralExposure(x, 'rd')
  }
  assert.equal(estimate(1).distinct, 1)
  assert.equal(estimate(2).win, 0)
  assert.ok(Math.abs(estimate(3).win - 4 / 10 * 3 / 9) < 1e-10)
})

test('Interfaces stack with run events and Medium grows on ordinary R&D runs', () => {
  const { g, view } = board()
  put(g, 'r_d_interface')
  put(g, 'r_d_interface')
  add(g, 'the_makers_eye')
  g.runner.credits = 3
  function width(event: boolean) {
    const x = view({ the_makers_eye: 1, sure_gamble: 8 })
    x.opponent!.held = [event ? 'the_makers_eye' : 'sure_gamble']
    return centralExposure(x, 'rd').distinct
  }
  assert.equal(width(false), 3)
  assert.equal(width(true), 5)
  put(g, 'medium')
  // Three build-up runs precede the deepest breach.
  assert.equal(width(false), 6)
  assert.equal(width(true), 8)
})

test('Inside Job gives just one breach and cannot bypass Guard or two stops', () => {
  const { g, view } = board()
  const ice = rez(g, 'maskirovka', 'hq')
  add(g, 'inside_job')
  g.runner.credits = 3
  function win() {
    const x = view({ inside_job: 1 })
    x.opponent!.held = ['inside_job']
    return centralExposure(x, 'hq').win
  }
  assert.equal(win(), 0.25)
  ice.id = 'guard'
  assert.equal(win(), 0)
  ice.id = 'maskirovka'
  rez(g, 'maskirovka', 'hq')
  assert.equal(win(), 0)
})

test('Nerve Agent grows through Sneakdoor but protecting Archives cuts off the route', () => {
  const { g, view } = board()
  rez(g, 'maskirovka', 'hq')
  put(g, 'sneakdoor_beta')
  put(g, 'nerve_agent')
  assert.equal(centralExposure(view(), 'hq').win, 1)
  rez(g, 'maskirovka', 'archives')
  assert.equal(centralExposure(view(), 'hq').win, 0)
})

test('Special Order requires a second setup click. Test Run installs directly', () => {
  const { g, view } = board()
  rez(g, 'palisade', 'hq')
  add(g, 'sure_gamble')
  g.runner.credits = 10
  function win(id: string) {
    const x = view({ [id]: 1, gauss: 1, sure_gamble: 7 })
    x.opponent!.held = [id]
    return centralExposure(x, 'hq').win
  }
  assert.equal(win('special_order'), 1 - 0.75 ** 2)
  assert.equal(win('test_run'), 1 - 0.75 ** 3)
})
