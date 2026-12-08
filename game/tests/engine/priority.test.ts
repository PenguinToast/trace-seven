import { msg } from '../../engine/messages.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { cards, decks } from '../../catalog.ts'
import type { Piece, Flow } from '../../engine/api.ts'
import type { Side } from '../../types.ts'
import { stops, type Stop } from '../../engine/timing.ts'

const fixture = () => new Match('windows', decks['starter-corp'], decks['starter-runner'])
function finish(flow: Flow) {
  let n = flow.next()
  while (!n.done)
    n = flow.next(
      Math.max(
        0,
        n.value.options.findIndex((a) => a.label === 'Decline'),
      ),
    )
}
let seq = 0
function place(m: Match, id: string, location?: string) {
  const card = cards[id]
  const p: Piece = {
    id,
    uid: String(++seq),
    zone: 'hand',
    faceup: false,
    rezzed: false,
    counters: {},
    marks: {},
    installed: -1,
    owner: card.side,
    card,
  }
  m[p.owner].hand.push(p)
  finish(m.install(p, location, Infinity))
  return p
}
const decision = (m: Match) => m.project(m.project('corp').decision)
function act(m: Match, kind: string, id?: string) {
  const { actions, side, phase } = decision(m)
  const action = actions.find((a) => a.kind === kind && (!id || a.id === id))
  assert.ok(action, side + ' / ' + phase + ' missing ' + kind)
  m.apply(side, action.key)
}

test('CR 9.2.7 · Smart remembers passing on Self-modifying Code, but Hold restores priority between Corp clicks', () => {
  const m = fixture()
  const smc = place(m, 'self_modifying_code')
  act(m, 'keep')
  act(m, 'keep')
  act(m, 'continue') // 5.6.1b
  assert.equal(decision(m).phase, 'action')
  assert.ok(m.project('runner').responses?.some(a => a.card === smc.uid))
  act(m, 'credit')
  assert.equal(decision(m).phase, 'action')
  m.apply('runner', 'hold')
  assert.equal(decision(m).phase, 'response')
  assert.equal(decision(m).side, 'runner')
  assert.equal(m.corp.clicks, 2)
  assert.equal(m.frame().reversible, true)
  act(m, 'ability', smc.id)
  assert.equal(smc.zone, 'discard')
  assert.equal(m.runner.credits, 3)
  assert.ok(decision(m).actions.some((a) => a.kind === 'select'))
})

test('A hold separates a combined menu now, rejects stale actions and never reopens a closed window', () => {
  const m = fixture()
  act(m, 'keep')
  act(m, 'keep')
  const old = decision(m).actions[0].key
  m.apply('runner', 'hold')
  assert.equal(decision(m).phase, 'response')
  assert.equal(decision(m).side, 'runner')
  assert.throws(() => m.apply('corp', old))
  act(m, 'continue')
  m.apply('runner', 'hold')
  assert.equal(decision(m).phase, 'action')
  act(m, 'credit')
  assert.equal(decision(m).phase, 'response')
})

test('CR 5.6, 5.7 · Corp may score before the mandatory draw or after the last click, never in discard or on Runner turn', () => {
  const m = fixture()
  const agenda = place(m, 'offworld_office', 'new')
  agenda.counters.advancement = 4
  m.apply('corp', 'windows')
  act(m, 'keep')
  act(m, 'keep')
  const seen = new Set<string>()
  for (let i = 0; i < 50; i++) {
    const d = decision(m)
    if (d.phase === 'action') {
      assert.ok(!d.actions.some((a) => a.kind === 'score'))
      if (d.active === 'runner') break
      act(m, m.corp.clicks ? 'credit' : 'end-turn')
    } else if (d.window) {
      const legal = d.active === 'corp' && d.window !== 'end-window'
      assert.equal(
        d.actions.some((a) => a.kind === 'score'),
        legal,
      )
      seen.add([d.active, d.window, m.corp.clicks].join('/'))
      act(m, 'continue')
    } else m.apply(d.side, d.actions[0].key)
  }
  for (const k of [
    'corp/start-window/3',
    'corp/response/0',
    'corp/end-window/0',
    'runner/start-window/0',
    'runner/response/0',
  ])
    assert.ok(seen.has(k), k)
})

test('CR 1.10.5 · recurring credits refill after the early window and before turn triggers', () => {
  const m = fixture()
  const grid = place(m, 'mahkota_langit_grid', 'rd')
  finish(m.rez(grid, Infinity))
  grid.counters.credit = 0
  m.apply('corp', 'windows')
  act(m, 'keep')
  act(m, 'keep')
  assert.equal(grid.counters.credit, 0)
  act(m, 'continue')
  assert.equal(decision(m).window, 'response')
  assert.equal(grid.counters.credit, 2)
})

for (const window of [
  'initiation',
  'approach-ice',
  'encounter-ice',
  'movement',
  'inward',
  'approach-server',
] as Stop[]) {
  test('CR 6.9, 9.2.7 · both seats activate and retain priority at ' + stops[window], () => {
    const m = fixture()
    m.active = 'runner'
    m.runner.credits = 40
    const spin = place(m, 'spin_doctor', 'new')
    finish(m.rez(spin, Infinity))
    const dormant = place(m, 'nico_campaign', 'new')
    const unrelated = place(m, 'palisade', 'hq')
    const ready = place(m, 'offworld_office', 'new')
    ready.counters.advancement = 5
    place(m, 'tithe', 'rd')
    const outer = place(m, 'rime', 'rd')
    finish(m.rez(outer, Infinity))
    const smc = place(m, 'self_modifying_code')
    // Check the complete set of legal plays even at windows Smart skips.
    for (const side of ['runner', 'corp'] as const) m.apply(side, 'stop/' + window + '/able')
    const actions: Side[] = []
    const game = m.makeRun('rd')
    let next = game.next()
    let retained = false
    while (!next.done) {
      const d = next.value
      let idx = d.options.findIndex((a) => a.kind === 'continue')
      if (d.window) {
        assert.ok(!d.options.some((a) => a.kind === 'score' || a.card === unrelated.uid || a.kind === 'play'))
        if (d.side === 'corp')
          assert.equal(
            d.options.some((a) => a.card === dormant.uid),
            !['movement', 'encounter-ice'].includes(d.window),
          )
        if (d.window === window) {
          const p = d.side === 'runner' ? smc : spin
          actions.push(d.side)
          if (p.zone === 'installed') {
            idx = d.options.findIndex((a) => a.card === p.uid)
            assert.ok(idx >= 0, d.side + ' has a paid ability at ' + d.window)
            // Keep even empty priority prompts visible to verify the handoff.
            m.apply(d.side, 'stop/' + window + '/always')
          } else if (actions.length === 5) {
            retained = true
            break
          }
        }
      }
      next = game.next(
        idx >= 0
          ? idx
          : Math.max(
              0,
              d.options.findIndex((a) => a.label === 'Decline'),
            ),
      )
    }
    assert.ok(retained)
    assert.deepEqual(actions, ['runner', 'runner', 'corp', 'corp', 'runner'])
    assert.equal(spin.zone, 'other')
    assert.equal(smc.zone, 'discard')
  })
}

test('Smart skips stack setup alone but keeps both cards playable at encounters and Buffer Drive after damage', () => {
  const m = fixture()
  m.active = 'runner'
  const buffer = place(m, 'buffer_drive')
  const share = place(m, 'read_write_share')
  m.host(share, m.runner.hand[0], false)
  m.move(m.runner.hand[0], 'discard')
  place(m, 'cleaver')
  finish(m.rez(place(m, 'tithe', 'rd'), Infinity))
  finish(m.rez(place(m, 'palisade', 'rd'), Infinity))
  const run = m.makeRun('rd')
  const windows: Stop[] = []
  let jacks = 0,
    recovered = false
  let n = run.next()
  while (!n.done) {
    const d = n.value
    let i = d.options.findIndex((o) => o.kind === 'continue')
    if (d.side === 'runner' && d.window) {
      windows.push(d.window)
      for (const p of [buffer, share]) assert.ok(d.options.some((o) => o.card === p.uid && !o.secondary))
      if (d.window === 'encounter-ice' && m.run!.ice!.id === 'palisade' && !m.run!.subs[0].broken) {
        i = d.options.findIndex((o) => o.dynamic === 'auto-pump-and-break')
        assert.ok(i >= 0)
      }
    }
    if (d.options.some((o) => o.kind === 'jack-out')) jacks++
    if (d.focus === buffer && d.options.some(o => o.pickPurpose === 'recover')) recovered = true
    n = run.next(Math.max(i, 0))
  }
  assert.deepEqual(windows, ['encounter-ice', 'encounter-ice'])
  assert.equal(jacks, 2)
  assert.ok(recovered)
})

test('Hold and explicit stops still let Buffer Drive recover a card before reaching an open server', () => {
  for (const command of ['hold', 'stop/approach-server/able', 'stop/approach-server/always', 'windows']) {
    const m = fixture()
    m.active = 'runner'
    const buffer = place(m, 'buffer_drive')
    const target = m.runner.hand[0]
    m.move(target, 'discard')
    const run = m.makeRun('rd')
    const jack = run.next().value!
    assert.ok(jack.options.some((o) => o.kind === 'jack-out'))
    m.apply('runner', command)
    const before = run.next(0).value!
    assert.equal(before.window, 'approach-server')
    const use = before.options.findIndex((o) => o.card === buffer.uid && !o.secondary)
    assert.ok(use >= 0)
    const pick = run.next(use).value!
    const card = pick.options.findIndex((o) => o.card === target.uid)
    assert.ok(card >= 0)
    run.next(card)
    assert.equal(m.runner.deck[0], target)
    assert.equal(buffer.zone, 'other')
  }
})

test('Pass policies are private, never skip jack out and can be overridden once', () => {
  const m = fixture()
  m.active = 'runner'
  place(m, 'self_modifying_code')
  for (const id of Object.keys(stops)) m.apply('runner', 'stop/' + id + '/pass')
  assert.deepEqual(m.project('corp').stops, {})
  assert.throws(() => m.apply('runner', 'stop/__proto__/always'))
  m.apply('runner', 'hold')
  const flow = m.makeRun('rd')
  const first = flow.next().value!
  assert.equal(first.window, 'initiation')
  assert.ok(first.options.some((a) => a.id === 'self_modifying_code'))
  const jack = flow.next(first.options.findIndex((a) => a.kind === 'continue')).value!
  assert.equal(jack.window, undefined)
  assert.ok(jack.options.some((a) => a.kind === 'jack-out'))
  assert.equal(flow.next(1).done, true)
})

test('NRDB 432 836 · CR 9.2.9 interrupt priority returns to a seat that declined when the opponent prevents part of a damage packet', () => {
  for (const active of ['corp', 'runner'] as const) {
    const m = fixture()
    m.active = active
    const shield = place(m, 'airbladex_jsrf_ed')
    const condenser = place(m, 'prana_condenser', 'new')
    finish(m.rez(condenser, Infinity))
    m.makeRun('rd').next()
    const grip = m.runner.hand.slice()
    const damage = m.damage(3)
    let next = damage.next()
    const seen: Side[] = []
    while (!next.done) {
      const side = next.value.side
      const pass = !seen.length
      seen.push(side)
      next = damage.next(side === 'corp' ? (pass ? 1 : 0) : pass ? 0 : 2)
    }
    assert.deepEqual(seen, active === 'corp' ? ['corp', 'runner', 'corp'] : ['runner', 'corp', 'runner'])
    assert.deepEqual(m.runner.hand, grip)
    assert.equal(shield.counters.power, 1)
    assert.equal(condenser.counters.power, 1)
  }
})

test('CR 3.9.5 · off-encounter pump costs are paid, and GameDragon alone extends the boost', () => {
  for (const retained of [true, false]) {
    const m = fixture()
    m.active = 'runner'
    const b = place(m, 'cleaver')
    if (retained) {
      const dragon = place(m, 'gamedragon_pro')
      dragon.host = b
    }
    m.apply('runner', 'hold')
    const before = m.strength(b)
    const run = m.makeRun('hq')
    const menu = run.next().value!
    assert.equal(menu.window, 'initiation')
    const i = menu.options.findIndex((a) => a.id === 'cleaver')
    assert.match(menu.options[i].label, retained ? /this run/ : /expires immediately/)
    run.next(i)
    assert.equal(m.runner.credits, 3)
    assert.equal(m.strength(b), before + Number(retained))
  }
})

test('Audrey highlights a useful pump, then a break, then moves on without another pass', () => {
  const m = fixture()
  m.active = 'runner'
  const b = place(m, 'audrey_v2')
  b.counters.virus = 1
  const ice = place(m, 'palisade', 'rd')
  finish(m.rez(ice, Infinity))
  const run = m.makeRun('rd')
  const encounter = run.next().value!
  assert.equal(encounter.window, 'encounter-ice')
  const pump = encounter.options.findIndex((a) => a.card === b.uid && a.dynamic === 'pump' && !a.secondary)
  assert.ok(pump >= 0)
  const pick = run.next(pump).value!
  const chosen = pick.options.findIndex((a) => a.card === m.runner.hand[0].uid)
  assert.ok(chosen >= 0)
  const strong = run.next(chosen).value!
  assert.ok(strong.options.some((a) => a.card === b.uid && a.dynamic === 'pump' && a.secondary))
  const use = strong.options.findIndex((a) => a.card === b.uid && !a.secondary)
  assert.ok(use >= 0)
  const jack = run.next(use).value!
  assert.equal(b.counters.virus, 0)
  assert.ok(jack.options.some((a) => a.kind === 'jack-out'))
})

test('Unusable pumps remain legal. Alternate interfaces and break restrictions change their prominence', () => {
  for (const [id, iceId, ready, useful] of [
    ['audrey_v2', 'pharos', false, false],
    ['audrey_v2', 'semak_samun', true, false],
    ['lobisomem', 'pharos', true, true],
    ['lobisomem', 'pharos', false, false],
    ['matryoshka', 'pharos', false, false],
    ['tunnel_vision', 'pharos', false, false],
    ['hyperbaric', 'pharos', true, false],
  ] as const) {
    const m = fixture()
    m.active = 'runner'
    const b = place(m, id)
    b.counters.virus = b.counters.power = +ready
    finish(m.rez(place(m, iceId, 'rd'), Infinity))
    const encounter = m.makeRun('rd').next().value!
    assert.equal(encounter.window, 'encounter-ice', id)
    const pump = encounter.options.find((a) => a.card === b.uid && a.dynamic === 'pump')
    assert.ok(pump, id)
    assert.equal(!pump.secondary, useful, id)
  }
})

test('Audrey never signals Strike Fund in the grip, but Hold can cash it in before access', () => {
  const m = fixture()
  m.active = 'runner'
  const b = place(m, 'audrey_v2')
  const fund = m.runner.hand[0]
  fund.id = 'strike_fund'
  fund.card = cards[fund.id]
  const credits = m.runner.credits
  const run = m.makeRun('rd')
  assert.ok(run.next().value!.options.some((a) => a.kind === 'jack-out'))
  m.apply('runner', 'hold')
  const before = run.next(0).value!
  assert.equal(before.window, 'approach-server')
  const pump = before.options.findIndex((a) => a.card === b.uid && a.dynamic === 'pump')
  assert.match(before.options[pump].label, /expires immediately/)
  const pick = run.next(pump).value!
  const reward = run.next(pick.options.findIndex((a) => a.card === fund.uid)).value!
  run.next(reward.options.findIndex((a) => a.label === 'Yes'))
  assert.equal(m.runner.credits, credits + 2)
  assert.equal(m.strength(b), 0)
})

test('GameDragon retains boosts without asking to prepay on the way to or past ice', () => {
  const m = fixture()
  m.active = 'runner'
  const b = place(m, 'cleaver')
  place(m, 'gamedragon_pro').host = b
  finish(m.rez(place(m, 'palisade', 'rd'), Infinity))
  const run = m.makeRun('rd')
  const d = run.next().value!
  assert.equal(d.window, 'encounter-ice')
  const jack = run.next(d.options.findIndex((a) => a.dynamic === 'auto-pump-and-break')).value!
  assert.ok(jack.options.some((a) => a.kind === 'jack-out'))
})

test('A faceup agenda needs no bluff stop. Facedown agendas and unaffordable assets get the same stop', () => {
  for (const id of ['sacrifice_zone_expansion', 'offworld_office', 'nico_campaign']) {
    const m = fixture()
    m.active = 'runner'
    const root = place(m, id, 'new')
    m.corp.credits = 0
    const run = m.makeRun(root.server!)
    assert.ok(run.next().value!.options.some((a) => a.kind === 'jack-out'))
    const decision = run.next(0).value!
    assert.equal(decision.window === 'approach-server', id !== 'sacrifice_zone_expansion')
  }
})

test('Botulus cannot offer to spend a counter on a subroutine only fracters can break', () => {
  const m = fixture()
  m.active = 'runner'
  const ice = place(m, 'semak_samun', 'rd')
  finish(m.rez(ice, Infinity))
  const bot = place(m, 'botulus')
  bot.counters.virus = 1
  m.apply('runner', 'stop/encounter-ice/always')
  const d = m.makeRun('rd').next().value!
  assert.equal(d.window, 'encounter-ice')
  assert.equal(bot.host, ice)
  assert.ok(!d.options.some((a) => a.card === bot.uid))
})

test('A mismatched pump stays legal but secondary, and a fully broken ice never threatens more subroutines', () => {
  const m = fixture()
  m.active = 'runner'
  m.runner.credits = 20
  const ice = place(m, 'palisade', 'rd')
  finish(m.rez(ice, Infinity))
  place(m, 'unity')
  place(m, 'cleaver')
  m.apply('runner', 'stop/encounter-ice/always')
  const run = m.makeRun('rd')
  const encounter = run.next().value!
  assert.equal(encounter.window, 'encounter-ice')
  const mismatched = encounter.options.find((a) => a.id === 'unity')
  assert.ok(mismatched?.secondary)
  const i = encounter.options.findIndex((a) => a.id === 'cleaver' && a.kind === 'dynamic-ability')
  assert.ok(i >= 0)
  const after = run.next(i).value!
  assert.deepEqual(
    after.options.filter((a) => !a.secondary).map((a) => a.label),
    ['Continue past ice'],
  )
  assert.ok(m.run!.subs.every((s) => s.broken))
})

test('Only the acting Corp sees which asset an agenda install will trash', () => {
  const m = fixture()
  const asset = place(m, 'nico_campaign', 'new')
  const agenda = place(m, 'offworld_office', 'new')
  m.move(agenda, 'hand')
  act(m, 'keep')
  act(m, 'keep')
  if (decision(m).window === 'start-window') act(m, 'continue')
  const action = decision(m).actions.find((a) => a.card === agenda.uid && a.server === asset.server)!
  assert.deepEqual(action.replaces, ['Nico Campaign'])
  assert.ok(!JSON.stringify(m.project('runner')).includes('Nico Campaign'))
  m.apply('corp', action.key)
  assert.equal(asset.zone, 'discard')
  assert.equal(agenda.zone, 'installed')
  assert.equal(m.frame().reversible, true)
})

test('If able allows cross-server rezzing on an opposing turn and auto-passes after the last legal play', () => {
  const m = fixture()
  m.active = 'runner'
  const asset = place(m, 'nico_campaign', 'new')
  m.apply('corp', 'stop/initiation/able')
  const run = m.makeRun('hq')
  const d = run.next().value!
  assert.equal(d.side, 'corp')
  assert.equal(d.window, 'initiation')
  const i = d.options.findIndex((o) => o.kind === 'rez' && o.card === asset.uid)
  assert.ok(i >= 0)
  const next = run.next(i).value!
  assert.equal(asset.rezzed, true)
  assert.equal(next.phase, 'movement')
  assert.ok(next.options.some((o) => o.kind === 'jack-out'))
})

for (const manual of [true, false])
  test(
    'Shackleton during quick break · ' +
      (manual ? 'If able allows waiting for later payments' : 'Smart skips repeated declines'),
    () => {
      const m = fixture()
      m.active = 'runner'
      m.runner.credits = 2
      finish(m.rez(place(m, 'shackleton_grid', 'rd'), Infinity))
      finish(m.rez(place(m, 'pharos', 'rd'), Infinity))
      place(m, 'cleaver')
      // The display can show the changing balance without affecting the Smart stop.
      const ask = m.yes.bind(m)
      m.yes = (side, q, focus, purpose) => ask(side, !('prompt' in q) ? q : {
        ...q, prompt: msg('{0} Remaining run credits: {1}', q.prompt, String(m.run?.credits)),
      }, focus, purpose)
      if (manual) m.apply('corp', 'stop/encounter-ice/able')
      const run = m.makeRun('rd', undefined, { credits: 4 })
      let n = run.next()
      while (!n.done && n.value.phase !== 'encounter-ice')
        n = run.next(
          Math.max(
            0,
            n.value.options.findIndex((o) => o.kind === 'continue'),
          ),
        )
      assert.ok(!n.done)
      const index = n.value.options.findIndex((o) => o.dynamic === 'auto-pump-and-break')
      assert.notEqual(index, -1)
      n = run.next(index)
      for (const remaining of manual ? [2, 0] : [2]) {
        assert.ok(!n.done && n.value.side === 'corp')
        assert.match(n.value.prompt!, /meat damage/)
        assert.equal(m.run!.credits, remaining)
        n = run.next(n.value.options.findIndex((o) => o.answer === false))
      }
      assert.equal(m.runner.credits, 0)
      assert.equal(m.run!.flags.broken, 3)
    },
  )
