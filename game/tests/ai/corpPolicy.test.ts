import test from 'node:test'
import assert from 'node:assert/strict'
import { fixture, add, rez, play, put, run } from '../rulings/rigCases.ts'
import type { Match } from '../../engine.ts'
import type { Decision, Option } from '../../engine/api.ts'
import type { View } from '../../types.ts'
import { choose, type Memory } from '../../ai.ts'
import { planHeist } from '../../heist/model.ts'
import { HeistRules } from '../../heist/rules.ts'

// Offer legal actions exactly as the seat sees them, then drive any resulting
// prompts through the same policy. No hidden engine state enters the chooser.
function pilot(m: Match, decklist: Record<string, number>, memory: Memory = {}, tier: 'hard' | 'medium' | 'easy' = 'hard') {
  m.active = 'corp'
  function decide(options: Option[], extra: Partial<View> = {}) {
    const v: View = {
      ...m.project('corp'),
      decklist,
      active: 'corp',
      decision: 'corp',
      phase: 'action',
      prompt: undefined,
      focus: undefined,
      actions: options.map(({ exec, ...a }, i) => ({ ...a, key: String(i) })),
      ...extra,
    }
    return Number(choose(v, tier, memory))
  }
  return (execute = true) => {
    const options = [...m['basics']('corp'), ...m['paid']('corp', 'action', true, true)]
    const a = options[decide(options)]
    if (execute && a.exec)
      play(a.exec(), (d) =>
        decide(d.options, {
          phase: d.phase,
          prompt: d.prompt,
          pickProgress: d.pickProgress,
          focus: d.focus && { uid: d.focus.uid, id: d.focus.id },
        }),
      )
    return a
  }
}

test('Paywall builds a scoring remote while keeping Magistrate protected in Server 1', () => {
  const g = fixture('nbn_reality_plus')
  const h = planHeist('jeitinho', 3, 2)
  Object.assign(g, { heist: new HeistRules({ ...h, job: 'hq', sites: [] }) })
  const magistrate = rez(g, 'magistrate_revontulet', 'new')
  for (const id of [magistrate.server, 'hq', 'rd']) rez(g, 'ping', id)
  g.corp.clicks = 3
  const barrier = add(g, 'capacitor')
  const agenda = add(g, 'artificial_cryptocrash')
  const step = pilot(g, { artificial_cryptocrash: 3, ping: 3, capacitor: 2, magistrate_revontulet: 1 })
  step()
  assert.equal(barrier.zone, 'installed')
  step()
  assert.equal(agenda.zone, 'installed')
  assert.equal(agenda.server, barrier.server)
  assert.notEqual(agenda.server, magistrate.server)
})

test('An untimed raid needs a scoring server even if an income asset is already protected', () => {
  for (const horizontal of [false, true]) {
    const g = fixture('nbn_reality_plus')
    const h = planHeist('docklands_pass', 1, 2, 'lab')
    Object.assign(g, { heist: new HeistRules(h) })
    const paying = rez(g, 'nico_campaign', 'new')
    for (const server of [paying.server, 'rd', 'hq']) rez(g, 'ping', server)
    g.corp.clicks = 3
    g.corp.credits = 20
    const guard = add(g, 'capacitor')
    const agenda = add(g, 'artificial_cryptocrash')
    const assets = add(g, 'public_health_portal')
    const step = pilot(g, { artificial_cryptocrash: 3, ping: 3, capacitor: 2, nico_campaign: 2,
      flood_the_market: horizontal ? 3 : 0 }, {}, 'medium')
    step()
    assert.equal(guard.zone, 'installed')
    assert.notEqual(guard.server, paying.server)
    step()
    assert.equal(agenda.zone, 'installed')
    assert.equal(agenda.server, guard.server)
    assert.equal(paying.zone, 'installed')
    assert.equal(assets.zone, 'hand')
  }
})

test('NBN risks a taxed remote sooner in a finale when R&D is short of cards', () => {
  const g = fixture('nbn_reality_plus')
  const gate = rez(g, 'whitespace', 'new')
  put(g, 'unity')
  g.corp.clicks = 3
  const agenda = add(g, 'artificial_cryptocrash')
  const step = pilot(g, { artificial_cryptocrash: 3, whitespace: 3 })
  assert.notEqual(step(false).card, agenda.uid)
  const h = planHeist('jeitinho', 3, 2)
  Object.assign(g, { heist: new HeistRules({ ...h, job: 'hq', sites: [] }) })
  step()
  assert.equal(agenda.server, gate.server)
})

test('Méliès adapts its secret campus to a successful run on an exposed central', () => {
  const m = fixture('melies_u_only_the_brightest')
  put(m, 'palisade', 'hq')
  const predict = () => {
    m.active = 'corp'
    play(m.emit('turnEnd'), d => {
      const prev = m['current']
      m['current'] = d
      const v = m.project('corp')
      m['current'] = prev
      const key = choose(v, 'hard', { turn: v.turn, bluffSlot: 0 })
      return v.actions.findIndex(a => a.key === key)
    })
    assert.equal(m.project('runner').corp.identity.face, undefined)
    return m.corp.identity.marks.secret
  }
  assert.equal(predict(), 1)
  m.active = 'runner'
  play(m.makeRun('rd'))
  play(m.emit('turnEnd'))
  assert.equal(predict(), 2)
})

test('Draw a spare card before Hansei Review would put an agenda into Archives', () => {
  const m = fixture()
  const review = add(m, 'hansei_review')
  const agenda = add(m, 'send_a_message')
  const spare = add(m, 'urtica_cipher', 'deck')
  m.corp.clicks = 2
  m.corp.credits = 7
  const step = pilot(m, { hansei_review: 3, send_a_message: 3 })
  assert.equal(step().kind, 'draw')
  assert.equal(step().card, review.uid)
  assert.ok(m.corp.discard.includes(spare))
  assert.ok(m.corp.hand.includes(agenda))
})

test('Planogram refills a sparse HQ, but protects near-empty R&D even if both effects are available', () => {
  for (const scarce of [false, true]) {
    const m = fixture()
    const op = add(m, 'predictive_planogram')
    add(m, 'send_a_message')
    m.corp.credits = 9
    if (scarce) {
      m.corp.deck.length = 2
      m.runner.tags = 1
    }
    assert.equal(pilot(m, { predictive_planogram: 3, send_a_message: 3 })().card, op.uid)
    assert.equal(m.corp.credits, scarce ? 12 : 9)
    assert.equal(m.corp.hand.length, scarce ? 1 : 4)
  }
})

test('Nico stays facedown until the Corp can collect its first payout', () => {
  const m = fixture()
  const nico = put(m, 'nico_campaign', 'new')
  m.corp.credits = 5
  m.corp.clicks = 0
  const step = pilot(m, { nico_campaign: 3 })
  assert.notEqual(step(false).kind, 'rez')
  const memory: Memory = {}
  play(m.window('start-window'), (d) => {
    const prev = m['current']
    m['current'] = d
    const v = m.project(d.side)
    m['current'] = prev
    const key = choose(v, 'hard', memory)
    return v.actions.findIndex((a) => a.key === key)
  })
  play(m.emit('turnStart'))
  assert.ok(nico.rezzed)
  assert.equal(m.corp.credits, 6)
})

test('A known Holo Man line scores a three-advance agenda from HQ with no intervening Runner turn', () => {
  const m = fixture()
  m.corp.clicks = 3
  m.corp.credits = 6
  const tool = rez(m, 'the_holo_man', 'new')
  const doc = add(m, 'off_the_books')
  const step = pilot(m, { the_holo_man: 2, off_the_books: 3 })
  assert.equal(step().server, tool.server)
  assert.equal(step().card, tool.uid)
  assert.equal(doc.counters.advancement, 2)
  assert.equal(step().kind, 'advance')
  assert.equal(step().kind, 'score')
  assert.ok(m.corp.scored.includes(doc))
})

test('Reinforce HQ when a cheap break lets Docklands Pass see the whole hand', () => {
  const m = fixture()
  rez(m, 'whitespace', 'hq')
  put(m, 'unity')
  put(m, 'docklands_pass')
  m.corp.clicks = 1
  add(m, 'send_a_message')
  const wall = add(m, 'palisade')
  const a = pilot(m, { send_a_message: 3, nico_campaign: 3, palisade: 3, whitespace: 3 })(false)
  assert.equal(a.card, wall.uid)
  assert.equal(a.server, 'hq')
})

test('Anoetic Void protects a score but does not empty HQ just to save itself', () => {
  for (const scoring of [false, true]) {
    const m = fixture()
    const gate = rez(m, 'anoetic_void', 'new')
    if (scoring) put(m, 'send_a_message', gate.server)
    add(m, 'hedge_fund')
    add(m, 'whitespace')
    run(m, undefined, gate.server)
    const key = choose(
      {
        ...m.project('corp'),
        decision: 'corp',
        phase: 'choice',
        focus: { uid: gate.uid, id: gate.id },
        prompt: 'End the run for 2 credits and 2 cards from HQ?',
        actions: [
          { key: 'yes', kind: 'choice', label: 'Use Anoetic Void', answer: true },
          { key: 'no', kind: 'choice', label: 'Let the run continue', answer: false },
        ],
      },
      'hard',
      {},
    )
    assert.equal(key, scoring ? 'yes' : 'no')
  }
})

test('With one tag and five credits, Mindscaping must deal its damage before End of the Line removes the tag', () => {
  const m = fixture()
  for (let i = 0; i < 4; i++) add(m, 'sure_gamble')
  m.runner.tags = 1
  m.corp.credits = 5
  m.corp.clicks = 2
  add(m, 'end_of_the_line')
  add(m, 'mindscaping')
  const step = pilot(m, { mindscaping: 2, end_of_the_line: 3 })
  assert.equal(step().id, 'mindscaping')
  assert.equal(m.runner.hand.length, 3)
  assert.equal(step(false).id, 'end_of_the_line')
})

test('A sparse asset deck can hide a short agenda in any of three new remotes, using private HQ order', () => {
  const list = { off_the_books: 3, urtica_cipher: 3, byte: 3 }
  const positions = new Set<number>()
  for (const a of Object.keys(list))
    for (const b of Object.keys(list).filter((k) => k !== a)) {
      const m = fixture()
      const c = Object.keys(list).find((k) => k !== a && k !== b)!
      for (const id of [a, b, c]) add(m, id)
      m.corp.clicks = 3
      const step = pilot(m, list)
      const actions = [step(), step(), step()]
      assert.ok(actions.every((o) => o.server === 'new'))
      positions.add(actions.findIndex((o) => o.id === 'off_the_books'))
    }
  assert.deepEqual([...positions].sort(), [0, 1, 2])
})

test('A previously caught bluff or a winning steal rules out another unprotected scoring attempt', () => {
  for (const caught of [true, false]) {
    const m = fixture()
    m.corp.clicks = 1
    put(m, 'urtica_cipher', 'new')
    put(m, 'byte', 'new')
    add(m, 'off_the_books')
    if (!caught) m.runner.extraPoints = m.runner.points = m.project('runner').runner.goal - 2
    const decklist = { off_the_books: 3, urtica_cipher: 3, byte: 3 }
    const memory: Memory = { turn: m.turn, bluffSlot: 1, bluffFailed: caught }
    assert.notEqual(pilot(m, decklist, memory)(false).id, 'off_the_books')
  }
})

test('Fully defended remotes let Flood the Market finish a five-advance agenda with two clicks left', () => {
  const m = fixture()
  m.active = 'corp'
  for (let i = 0; i < 4; i++) {
    const asset = put(m, 'spin_doctor', 'new')
    put(m, 'palisade', asset.server)
  }
  const wall = put(m, 'palisade', 'new')
  const doc = add(m, 'send_a_message')
  add(m, 'flood_the_market')
  m.corp.clicks = 3
  m.corp.credits = 3
  const step = pilot(m, { send_a_message: 3, spin_doctor: 3, palisade: 3, flood_the_market: 2 })
  assert.equal(step().server, wall.server)
  assert.equal(step().id, 'flood_the_market')
  assert.equal(doc.counters.advancement, 5)
  assert.equal(step().kind, 'score')
  assert.ok(m.corp.scored.includes(doc))
})

test('Recovering Flood cannot reuse the first Double discount to score a second agenda', () => {
  const m = fixture()
  m.active = 'corp'
  for (let i = 0; i < 5; i++) {
    const asset = i === 0 ? rez(m, 'synchrocyclotron', 'new') : put(m, 'spin_doctor', 'new')
    put(m, 'palisade', asset.server)
  }
  add(m, 'send_a_message')
  add(m, 'flood_the_market')
  m.corp.clicks = 2
  const list = { send_a_message: 3, spin_doctor: 3, palisade: 3, flood_the_market: 2 }
  assert.equal(pilot(m, list)(false).id, 'send_a_message')
  m.flags.double = 1
  assert.notEqual(pilot(m, list)(false).id, 'send_a_message')
})

test('A Teia refuses a free agenda install when it would be the only card in an exposed server', () => {
  const m = fixture('a_teia_ip_recovery')
  m.corp.clicks = 3
  add(m, 'palisade')
  const target = add(m, 'off_the_books')
  const step = pilot(m, { palisade: 2, off_the_books: 3, regolith_mining_license: 3 })
  const action = step()
  assert.equal(action.server, 'new')
  assert.ok(m.corp.hand.includes(target))
  assert.equal(m.servers.filter((s) => s.id.startsWith('remote')).length, 1)
})

test('Reality Plus can fund Retribution with its first tag and close the scoring route', () => {
  const m = fixture('nbn_reality_plus')
  m.corp.clicks = 2
  m.corp.credits = 4
  m.runner.credits = 7
  m.flags.lastSuccess = 1
  rez(m, 'palisade', 'new')
  put(m, 'carmen')
  put(m, 'docklands_pass')
  const breaker = put(m, 'principia')
  const trail = add(m, 'public_trail')
  const removal = add(m, 'retribution')
  const step = pilot(m, { public_trail: 3, retribution: 3, palisade: 3 })
  assert.equal(step().card, trail.uid)
  assert.equal(m.runner.tags, 1)
  assert.equal(m.corp.credits, 2)
  assert.equal(step().card, removal.uid)
  assert.ok(m.runner.discard.includes(breaker))
})

test('Retribution protects a two-card HQ when trashing a fracter would leave every route open', () => {
  const m = fixture('nbn_reality_plus')
  m.corp.clicks = 1
  m.corp.credits = 3
  m.runner.tags = 1
  put(m, 'ballista', 'hq')
  put(m, 'principia')
  const pass = put(m, 'docklands_pass')
  add(m, 'orbital_superiority')
  add(m, 'hedge_fund')
  const removal = add(m, 'retribution')
  assert.equal(pilot(m, { retribution: 3 })().card, removal.uid)
  assert.ok(m.runner.discard.includes(pass))
})

test('Public Trail precedes an Orbital score even when the remote would be costly to defend', () => {
  const m = fixture('nbn_reality_plus')
  m.corp.clicks = 3
  m.corp.credits = 6
  m.runner.credits = 7
  m.flags.lastSuccess = 1
  for (let n = 0; n < 4; n++) add(m, 'sure_gamble')
  const agenda = put(m, 'orbital_superiority', 'new')
  agenda.counters.advancement = 2
  put(m, 'ballista', agenda.server)
  const trail = add(m, 'public_trail')
  const step = pilot(m, { orbital_superiority: 2, public_trail: 3 })
  assert.equal(step().card, trail.uid)
  assert.equal(step().kind, 'advance')
  assert.equal(step().kind, 'advance')
  assert.equal(step().kind, 'score')
  assert.ok(m.corp.scored.includes(agenda))
  assert.equal(m.runner.hand.length, 0)
})

test('Longevity Serum keeps defenses in HQ and shuffles away a surplus agenda', () => {
  const m = fixture()
  const serum = put(m, 'longevity_serum', 'new')
  serum.counters.advancement = 3
  m.corp.clicks = 0
  const gate = add(m, 'anoetic_void')
  const wall = add(m, 'palisade')
  const a = add(m, 'sericulture_expansion')
  const b = add(m, 'send_a_message')
  const step = pilot(m, { anoetic_void: 3, longevity_serum: 1 })
  assert.equal(step().kind, 'score')
  assert.ok(m.corp.hand.includes(gate) && m.corp.hand.includes(wall))
  assert.equal([a, b].filter((t) => m.corp.deck.includes(t)).length, 1)
  assert.equal([a, b].filter((t) => m.corp.hand.includes(t)).length, 1)
})

test('Draw the second expendable card for Anoetic Void before ending a scoring turn', () => {
  const m = fixture()
  const gate = rez(m, 'anoetic_void', 'new')
  rez(m, 'palisade', gate.server)
  put(m, 'sericulture_expansion', gate.server)
  m.corp.clicks = 1
  m.corp.credits = 6
  add(m, 'hedge_fund')
  add(m, 'send_a_message')
  const step = pilot(m, { anoetic_void: 3 })
  assert.equal(step().kind, 'draw')
  assert.equal(m.corp.hand.filter((t) => t.card.type !== 'agenda').length, 2)
})

test('Budget for repeated runs through breakable ice before scoring behind Anoetic Void', () => {
  const m = fixture()
  const gate = rez(m, 'anoetic_void', 'new')
  rez(m, 'palisade', gate.server)
  put(m, 'principia')
  m.runner.credits = 8
  m.corp.clicks = 1
  m.corp.credits = 9
  const agenda = add(m, 'sericulture_expansion')
  for (let i = 0; i < 2; i++) add(m, 'hedge_fund')
  const step = pilot(m, { anoetic_void: 3 })
  assert.notEqual(step(false).card, agenda.uid)
  add(m, 'diviner')
  add(m, 'diviner')
  assert.equal(step(false).card, agenda.uid)
})

test('Do not trust N-Pot alone when a Runner without a decoder can pay through it', () => {
  const m = fixture()
  rez(m, 'n_pot', 'new')
  m.corp.clicks = 1
  const agenda = add(m, 'embedded_reporting')
  const step = pilot(m, { n_pot: 3 })
  m.runner.credits = 9
  m.runner.points = 4
  assert.notEqual(step(false).card, agenda.uid)
  m.runner.credits = 0
  assert.equal(step(false).card, agenda.uid)
})

test('Use spare ice to guard Archives if it holds an agenda or pays the Runner through Red Team', () => {
  const m = fixture()
  rez(m, 'palisade', 'hq')
  rez(m, 'palisade', 'rd')
  rez(m, 'palisade', 'new')
  m.corp.clicks = 1
  add(m, 'ping')
  const step = pilot(m, { ping: 3, nico_campaign: 3 })
  assert.notEqual(step(false).server, 'archives')
  const team = put(m, 'red_team')
  team.counters.credit = 12
  assert.equal(step(false).server, 'archives')
  play(m.trash(team))
  add(m, 'send_a_message', 'discard')
  assert.equal(step(false).server, 'archives')
})

// Resolve the projected menu with deliberately misleading prose. Neither
// copy selection nor the amount of a payment should depend on the wording.
function relabeled(m: Match) {
  const memory: Memory = {}
  return (d: Decision) => {
    const previous = m['current']
    m['current'] = d
    const v = m.project(d.side)
    m['current'] = previous
    const actions = v.actions.map(a => ({ ...a, label: 'Decline' })).reverse()
    const key = choose({ ...v, prompt: 'Trash a card from HQ?', actions }, 'hard', memory)
    return v.actions.findIndex(a => a.key === key)
  }
}

test('Hearts and Minds takes a spare counter from ice to complete an agenda', () => {
  const m = fixture()
  m.active = 'corp'
  const hearts = rez(m, 'hearts_and_minds', 'new')
  const ice = put(m, 'pharos', hearts.server)
  const agenda = put(m, 'offworld_office', 'new')
  ice.counters.advancement = 1
  agenda.counters.advancement = 3
  play(m.emit('turnStart'), relabeled(m))
  assert.equal(ice.counters.advancement, 0)
  assert.equal(agenda.counters.advancement, 4)
  assert.ok(m.canScore(agenda))
})

test('Bigger Picture removes only enough tags to take the remaining credits', () => {
  const m = fixture()
  m.active = 'corp'
  const op = add(m, 'bigger_picture')
  m.runner.credits = 8
  m.runner.tags = 3
  const expected = m.corp.credits - m.playCost(op) + 8
  play(m.operation(op, m.playCost(op)), relabeled(m))
  assert.equal(m.runner.tags, 1)
  assert.equal(m.runner.credits, 0)
  assert.equal(m.corp.credits, expected)
})

test('Brân installs affordable ice inside the current encounter even on a defended server', () => {
  const m = fixture()
  const bran = rez(m, 'bran_1_0', 'rd')
  const wall = add(m, 'palisade', 'discard')
  add(m, 'pharos')
  m.corp.credits = 3
  const attack = run(m, bran)
  play(m.fireSub(bran, attack.subs[0]), relabeled(m))
  assert.equal(m.servers.find(s => s.id === 'rd')!.ice[0], wall)
  assert.equal(m.corp.credits, 3)
})

test('Heist Corp can build a scoring server while Phật occupies its only guarded remote', () => {
  const g = fixture('jinteki_restoring_humanity')
  const h = planHeist('docklands_pass', 1, 1)
  Object.assign(g, { heist: new HeistRules({ ...h, job: 'hq', sites: [] }) })
  g.runner.credits = 0
  const phat = rez(g, 'phat_gioan_baotixita', 'new')
  for (const id of [phat.server, 'hq', 'rd']) rez(g, 'palisade', id)
  g.corp.clicks = 3
  const ice = add(g, 'karuna')
  const agenda = add(g, 'offworld_office')
  const step = pilot(g, { offworld_office: 3, karuna: 3, palisade: 3, phat_gioan_baotixita: 1 })
  step()
  assert.equal(ice.zone, 'installed')
  assert.match(ice.server!, /^remote/)
  assert.notEqual(ice.server, phat.server)
  step()
  assert.equal(agenda.server, ice.server)
  assert.equal(phat.zone, 'installed')
})

test('A threatening Conduit draws a payable R&D guard first and a purge before more economy', () => {
  const g = fixture('jinteki_restoring_humanity')
  const h = planHeist('docklands_pass', 1, 1)
  Object.assign(g, { heist: new HeistRules({ ...h, job: 'hq', sites: [] }) })
  const conduit = put(g, 'conduit')
  conduit.counters.virus = 4
  g.corp.clicks = 3
  add(g, 'hedge_fund')
  const ice = add(g, 'karuna')
  const step = pilot(g, { hedge_fund: 3, karuna: 3 })
  step()
  assert.equal(ice.server, 'rd')
  g.corp.clicks = 3
  assert.equal(step().kind, 'purge')
  assert.equal(conduit.counters.virus ?? 0, 0)
})

function scoringGame(mode: 'skirmish' | 'heist') {
  const g = fixture('jinteki_restoring_humanity')
  if (mode !== 'skirmish') {
    const h = planHeist('docklands_pass', 1, 1)
    Object.assign(g, { heist: new HeistRules({ ...h, job: 'hq', sites: [] }) })
  }
  g.corp.clicks = 3
  return g
}

const remoteList = { flood_the_market: 2, project_yagi_uda: 3, nico_campaign: 3, palisade: 3 }

test('A funded Corp can trade an income asset for a defended score in Skirmish and heists', () => {
  for (const mode of ['skirmish', 'heist'] as const) {
    const g = scoringGame(mode)
    const nico = rez(g, 'nico_campaign', 'new')
    const server = nico.server
    rez(g, 'palisade', server)
    const agenda = add(g, 'let_them_dream')
    const step = pilot(g, remoteList)
    step()
    assert.equal(agenda.server, server)
    assert.equal(nico.zone, 'discard')
    assert.equal(agenda.zone, 'installed')
    step()
    assert.ok(agenda.counters.advancement > 0)
  }
})

test('A free defended scoring server beats giving up income, and a steal tax stays online', () => {
  for (const vacant of [false, true]) {
    const g = scoringGame('skirmish')
    const asset = rez(g, vacant ? 'nico_campaign' : 'magistrate_revontulet', 'new')
    rez(g, 'palisade', asset.server)
    const other = vacant ? rez(g, 'palisade', 'new') : undefined
    const agenda = add(g, 'project_yagi_uda')
    pilot(g, remoteList)()
    assert.equal(asset.zone, 'installed')
    if (vacant) assert.equal(agenda.server, other!.server)
    else assert.equal(agenda.zone, 'hand')
  }
})

test('Three funded protected remotes justify drawing for agendas ahead of another economy asset', () => {
  for (const mode of ['skirmish', 'heist'] as const) {
    const g = scoringGame(mode)
    for (let i = 0; i < 3; i++) {
      const asset = rez(g, 'regolith_mining_license', 'new')
      rez(g, 'palisade', asset.server)
    }
    add(g, 'nico_campaign')
    const next = add(g, 'project_yagi_uda', 'deck')
    const step = pilot(g, remoteList)
    assert.equal(step().kind, 'draw')
    assert.equal(next.zone, 'hand')
    step()
    assert.equal(next.zone, 'installed')
  }
})

test('A payable first guard closes HQ after R&D has two layers, even with no agenda in hand', () => {
  for (const mode of ['skirmish', 'heist'] as const) {
    const g = scoringGame(mode)
    rez(g, 'whitespace', 'rd')
    rez(g, 'whitespace', 'rd')
    put(g, 'conduit')
    put(g, 'makler')
    const gate = add(g, 'palisade')
    pilot(g, { palisade: 3, whitespace: 3, hedge_fund: 3 })()
    assert.equal(gate.server, 'hq')
  }
})

test('Fully Operational can still fill a protected remote before setting aside a scoring lane', () => {
  const g = scoringGame('skirmish')
  const guard = rez(g, 'whitespace', 'new')
  put(g, 'unity')
  const asset = add(g, 'nico_campaign')
  add(g, 'send_a_message')
  pilot(g, { ...remoteList, fully_operational: 3 })()
  assert.equal(asset.server, guard.server)
})

test('Take a basic credit to fund Hedge Fund when the second click can cash it in', () => {
  const m = fixture()
  const hedge = add(m, 'hedge_fund')
  add(m, 'nico_campaign')
  m.corp.credits = 4
  m.corp.clicks = 2
  const step = pilot(m, { hedge_fund: 3, nico_campaign: 3 })
  assert.equal(step().kind, 'credit')
  assert.equal(step().card, hedge.uid)
  assert.equal(m.corp.credits, 9)
})

test('An otherwise empty HQ can charge WAKE. Protect it when the Runner can still add a counter', () => {
  for (const power of [0, 3]) {
    const m = fixture()
    const ice = put(m, 'palisade', 'hq')
    add(m, 'unity')
    add(m, 'unity')
    const wake = put(m, 'wake_implant_v2a_jrj')
    wake.counters.power = power
    m.corp.credits = 4
    const memory: Memory = {}
    play(m.makeRun('hq'), d => {
      const prev = m['current']
      m['current'] = d
      const v = m.project(d.side)
      m['current'] = prev
      const choice = choose(v, 'hard', memory)
      return v.actions.findIndex(a => a.key === choice)
    })
    assert.equal(ice.rezzed, power === 0)
  }
})

test('A live scoring remote stays free for an agenda when Spin Doctor can use a spare lane', () => {
  const m = fixture()
  const wall = rez(m, 'palisade', 'new')
  const asset = add(m, 'spin_doctor')
  const agenda = add(m, 'send_a_message')
  m.corp.credits = 3
  m.corp.clicks = 1
  const step = pilot(m, { spin_doctor: 3, send_a_message: 3 })
  const move = step()
  assert.equal(move.id, 'spin_doctor')
  assert.equal(asset.zone, 'installed')
  assert.notEqual(asset.server, wall.server)
  assert.ok(m.corp.hand.includes(agenda))
})

test('Apprentice spends the last draws on a known Holo Man score instead of recycling a stolen agenda forever', () => {
  const g = fixture('epiphany_analytica_nations_undivided')
  g.corp.deck.length = 1
  const holo = put(g, 'the_holo_man', 'new')
  const asset = put(g, 'magistrate_revontulet', holo.server)
  const agenda = add(g, 'tomorrows_headline')
  g.corp.identity.counters.power = 1
  g.corp.clicks = 3
  g.corp.credits = 7
  const step = pilot(g, { the_holo_man: 2, tomorrows_headline: 1 }, {}, 'easy')
  assert.equal(step().server, holo.server)
  assert.equal(asset.zone, 'discard')
  for (let i = 0; i < 5 && !g.corp.scored.includes(agenda); i++) step()
  assert.ok(g.corp.scored.includes(agenda))
  assert.equal(g.corp.deck.length, 1)
})

test('Draw cover for an agenda-heavy HQ facing cheap accesses, but keep the last cards in R&D', () => {
  for (const deck of [6, 8]) {
    const g = fixture('haas_bioroid_precision_design', 'zahya_sadeghi_versatile_smuggler')
    put(g, 'docklands_pass')
    rez(g, 'whitespace', 'hq')
    for (const id of ['project_ingatan', 'send_a_message', 'offworld_office']) add(g, id)
    g.corp.credits = 9
    g.corp.clicks = 3
    g.runner.credits = 11
    g.corp.deck.length = deck
    const action = pilot(g, {})(false)
    assert.equal(action.kind === 'draw', deck === 8, action.label)
  }
})

test('Guard agenda-heavy HQ before R&D when both face extra accesses', () => {
  for (const identity of ['mercury_chrome_libertador', 'zahya_sadeghi_versatile_smuggler']) {
    const g = fixture('epiphany_analytica_nations_undivided', identity)
    if (identity.startsWith('zahya')) put(g, 'the_twinning').counters.power = 1
    add(g, 'project_ingatan')
    add(g, 'nanomanagement')
    add(g, 'send_a_message')
    add(g, 'palisade')
    g.corp.credits = 5
    g.corp.clicks = 3
    const action = pilot(g, {})(false)
    assert.equal(action.server, 'hq', action.label)
  }
})

test('With both centrals open, protect the likely winning steal even when the other server has a higher hit rate', () => {
  for (const winning of ['hq', 'rd']) {
    const g = fixture()
    // Three more points win. After installing Palisade, two accesses
    // hit HQ with probability 2/3 and R&D with probability 13/28.
    g.addToScore(add(g, 'send_a_message'), 'runner')
    g.check()
    const high = 'send_a_message', low = 'greenmail'
    const hq = winning === 'hq' ? high : low
    const rd = winning === 'rd' ? high : low
    g.corp.deck.length = 6
    add(g, rd, 'deck')
    add(g, rd, 'deck')
    add(g, hq)
    add(g, 'hedge_fund')
    add(g, 'hedge_fund')
    add(g, 'palisade')
    put(g, 'the_twinning').counters.power = 1
    g.corp.clicks = 1
    g.corp.credits = 7
    const list = { [hq]: 1, [rd]: 2, hedge_fund: 8, palisade: 1 }
    list[high]++ // The stolen agenda is also part of the starting list.
    const step = pilot(g, list)
    const move = step(false)
    assert.equal(move.server, winning, move.label)
  }
})
