import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { decks } from '../../catalog.ts'
import { registry } from '../../registry.ts'
import type { ReplayInput } from '../../engine/replay.ts'
import type { Action, Side } from '../../types.ts'
import { add, agenda, fixture, install, live } from '../rulings/corpRulingsHelpers.ts'

type Step = { side: Side; input: ReplayInput }

function act(game: Match, match: string | ((a: Action) => boolean)): Step {
  const { side, actions } = game.project('omni')
  const action = actions.find((a) => (typeof match === 'string' ? a.kind === match : match(a)))
  assert.ok(action)
  return { side, input: game.record(side, action.key) }
}

function place(game: Match, id: string, server?: string) {
  const seat = server ? game.corp : game.runner
  const p = [...seat.hand, ...seat.deck].find((card) => card.id === id)!
  if (p.zone === 'deck') game.move(p, 'hand')
  assert.ok(game.install(p, server, Infinity).next().done)
  if (server) assert.ok(game.rez(p, Infinity).next().done)
}

function lastClick(game: Match) {
  game.active = 'runner'
  act(game, 'keep')
  act(game, 'keep')
  while (game.runner.clicks) act(game, 'credit')
}

test('An explicit discard pass covers the same draw and tag options, including after a reload', () => {
  function position() {
    const g = fixture()
    lastClick(g)
    install(g, 'stoneship_chart_room')
    install(g, 'no_free_lunch')
    g.runner.tags = 1
    g.move(g.runner.hand[0], 'deck')
    add(g, 'hypoxia')
    act(g, 'end-turn')
    assert.equal(g.project('runner').window, 'end-window')
    return g
  }
  const g = position(), restored = position()
  const pass = act(g, 'continue')
  restored.resume(pass.side, pass.input)
  assert.equal(restored.recoveryDigest(), g.recoveryDigest())
  for (const game of [g, restored]) {
    assert.equal(game.project('corp').phase, 'action')
    act(game, 'credit')
    assert.equal(game.project('corp').phase, 'action')
    act(game, a => a.kind === 'play' && a.id === 'hypoxia')
    assert.equal(game.project('runner').window, 'response')
    assert.ok(game.project('runner').actions.some(a => a.abilityMode === 'draw'))
  }

  // Older recordings explicitly opened that first response.
  const old = position()
  old.resume(pass.side, { ...pass.input, route: [
    ['corp/end-window', false], ['corp/start-window', false], ['runner/start-window', false],
    ['reset/corp', true], ['split/corp', true], ['corp/response', false], ['runner/response', true],
  ] })
  assert.equal(old.project('runner').window, 'response')
})

test('A skipped discard, a manual stop or an unrelated install still gets the first Corp response', () => {
  for (const mode of ['skip', 'always', 'able', 'hold', 'install']) {
    const g = fixture()
    lastClick(g)
    install(g, 'stoneship_chart_room')
    if (mode === 'install') install(g, 'self_modifying_code')
    if (mode === 'skip') g.apply('runner', 'stop/end-window/pass')
    act(g, 'end-turn')
    if (mode === 'always' || mode === 'able') g.apply('runner', 'stop/response/' + mode)
    if (mode !== 'skip') act(g, 'continue')
    if (mode === 'install') {
      assert.equal(g.project('runner').window, 'start-window')
      act(g, 'continue')
    }
    if (mode === 'hold') {
      assert.equal(g.project('corp').phase, 'action')
      g.apply('runner', 'hold')
    }
    assert.equal(g.actingSeat, 'runner', mode)
    assert.equal(g.project('runner').window, 'response', mode)
  }
})

test('Stoneship still answers early damage and a score enabling Neurospike before the first click', () => {
  function position(score: boolean) {
    const g = fixture()
    lastClick(g)
    install(g, 'stoneship_chart_room')
    while (g.runner.hand.length > 1) g.move(g.runner.hand[0], 'deck')
    if (score) {
      agenda(g, 'luminal_transubstantiation')
      add(g, 'neurospike')
    } else install(g, 'reaper_function', 'new')
    act(g, 'end-turn')
    return g
  }
  for (const timing of ['rez', 'early score', 'late score']) {
    const score = timing !== 'rez'
    const original = position(score), g = position(score)
    const before = act(original, 'continue')
    g.resume(before.side, before.input)
    assert.equal(g.recoveryDigest(), original.recoveryDigest())
    assert.equal(g.project('corp').window, 'start-window')
    if (timing === 'late score') act(g, 'continue')
    act(g, score ? 'score' : 'rez')
    assert.equal(g.actingSeat, 'runner')
    assert.equal(g.project('runner').window, score ? 'response' : 'start-window')
    act(g, a => a.abilityMode === 'draw')
    act(g, a => score ? a.id === 'neurospike' : a.label === 'Yes')
    assert.equal(g.winner, undefined)
    assert.equal(g.runner.hand.length, 1)
  }
})

test('An open credit click breaks a pass only at the public damage threshold, regardless of HQ', () => {
  for (const id of ['end_of_the_line', 'hedge_fund']) {
    const g = fixture()
    lastClick(g)
    install(g, 'stoneship_chart_room')
    g.runner.tags = 1
    while (g.runner.hand.length > 3) g.move(g.runner.hand[0], 'deck')
    g.corp.credits = 1
    add(g, id)
    act(g, 'end-turn')
    g.apply('corp', 'stop/response/always')
    act(g, 'continue')
    for (let credits = 1; credits < 3; credits++) {
      assert.equal(g.project('corp').window, 'response')
      act(g, 'continue')
      assert.equal(g.project('corp').phase, 'action')
      act(g, 'credit')
    }
    act(g, 'continue')
    assert.equal(g.actingSeat, 'runner')
    assert.equal(g.project('runner').window, 'response')
    act(g, a => a.abilityMode === 'draw')
    if (id === 'end_of_the_line') {
      act(g, 'continue') // Corp still has Always after the Runner responds.
      act(g, a => a.kind === 'play' && a.id === id)
      assert.equal(g.runner.hand.length, 1)
    }
  }
})

test('New draw value, power, funds or tag counts reopen an otherwise identical response', () => {
  for (const id of ['the_class_act', 'amanuensis', 'nihilo_agent', 'nico_campaign']) {
    const g = fixture()
    lastClick(g)
    const draw = id === 'the_class_act' || id === 'nico_campaign'
    install(g, draw ? 'stoneship_chart_room' : 'no_free_lunch')
    g.runner.tags = id === 'nihilo_agent' ? 2 : 1
    if (id === 'the_class_act') {
      install(g, id).installed = g.serial - 1
      g.flags['draw:runner'] = 1
    } else if (id === 'amanuensis') install(g, id)
    else {
      live(g, id, 'new')
      if (id === 'nico_campaign') g.corp.credits = 0
    }
    act(g, 'end-turn')
    act(g, 'continue')
    assert.equal(g.actingSeat, 'runner', id)
    assert.equal(g.project('runner').window, 'response', id)
    act(g, a => a.abilityMode === (draw ? 'draw' : 'remove-tag'))
    if (id === 'the_class_act' || id === 'amanuensis') assert.equal(g.project('runner').focus?.id, id)
    if (id === 'nihilo_agent') assert.equal(g.runner.tags, 0)
    if (id === 'nico_campaign') assert.equal(g.corp.credits, 3)
  }
})

test('A saved response pass survives a credit click but expires after Hypoxia changes lethal damage', () => {
  function position() {
    const g = fixture()
    install(g, 'stoneship_chart_room')
    g.runner.tags = 1
    g.move(g.runner.hand[0], 'deck')
    add(g, 'hypoxia')
    add(g, 'end_of_the_line')
    return g
  }
  const g = position()
  const prior = [act(g, 'keep'), act(g, 'keep'), act(g, 'continue'), act(g, 'credit')]
  assert.equal(g.project('corp').phase, 'action')
  const h = position()
  for (const { side, input } of prior) h.resume(side, input)
  assert.equal(h.recoveryDigest(), g.recoveryDigest())
  for (const game of [g, h]) {
    act(game, a => a.kind === 'play' && a.id === 'hypoxia')
    assert.equal(game.runner.hand.length, 3)
    assert.equal(game.project('runner').window, 'response')
    act(game, a => a.id === 'stoneship_chart_room' && a.label.includes('draw 2'))
    act(game, a => a.kind === 'play' && a.id === 'end_of_the_line')
    assert.equal(game.winner, undefined)
    assert.equal(game.runner.hand.length, 1)
  }
})

function buffered(active: Side) {
  const game = new Match('replay timing', decks['starter-corp'], {
    ...decks['starter-runner'],
    cards: { buffer_drive: 1, sure_gamble: 10 },
  })
  game.active = active
  place(game, 'buffer_drive')
  game.move(game.runner.hand[0], 'discard')
  return game
}

test('Historic run passes and combined action menus survive Smart changes, then new plays use the new policy', () => {
  const before = registry.buffer_drive.smartStop
  try {
    for (const side of ['corp', 'runner'] as const) {
      registry.buffer_drive.smartStop = () => false
      const original = buffered(side)
      const past = [act(original, 'keep'), act(original, 'keep')]
      if (side === 'runner') past.push(act(original, (a) => a.kind === 'run' && a.server === 'rd'))
      const restored = buffered(side)
      registry.buffer_drive.smartStop = () => true
      for (const { side, input } of past) restored.resume(side, input)
      assert.deepEqual(restored.frame(), original.frame())
      act(restored, side === 'runner' ? 'continue' : 'credit')
      const d = restored.project('runner')
      assert.equal(d.window, side === 'runner' ? 'approach-server' : 'response')
      assert.ok(d.actions.some((a) => a.id === 'buffer_drive'))
      assert.ok(d.actions.every((a) => Object.getOwnPropertySymbols(a).length === 0))
    }
  } finally {
    registry.buffer_drive.smartStop = before
  }
})

test('A pending key keeps its original action even if the menu order changes', () => {
  const game = buffered('corp')
  const initial = game.menu()
  assert.throws(() => game.restoreMenu([initial[0], initial[0]]), /menu/)
  game.restoreMenu([...initial].reverse())
  assert.equal(game.project('corp').actions[0].kind, 'mulligan')
  const input = game.record('corp', '0.0')
  const restored = buffered('corp')
  restored.resume('corp', input)
  assert.deepEqual(restored.frame(), game.frame())
  assert.throws(() => game.record('runner', '0.0'), /stale/)
  const hold = game.record('runner', 'hold')
  restored.resume('runner', hold)
  assert.deepEqual(restored.frame(), game.frame())
})

test('Saved simultaneous payouts keep their original order and pending menu across Smart changes', () => {
  function campaigns() {
    const g = new Match('campaign payouts', {
      ...decks['starter-corp'], cards: { nico_campaign: 2, hedge_fund: 12 },
    }, decks['starter-runner'])
    place(g, 'nico_campaign', 'new')
    place(g, 'nico_campaign', 'new')
    act(g, 'keep')
    return g
  }
  const effect = registry.nico_campaign.on!.turnStart
  const hint = effect.order
  try {
    for (const automatic of [true, false]) {
      effect.order = automatic ? hint : undefined
      const original = campaigns()
      const { side, input } = act(original, 'keep')
      assert.equal(original.project('corp').phase, automatic ? 'action' : 'choice')
      assert.equal(input.route.some(([site]) => site === 'order'), automatic)
      const restored = campaigns()
      effect.order = automatic ? undefined : hint
      restored.resume(side, input)
      const expected = original.frame()
      // A newly classified payout gets a quote in the restored menu.
      // Both original copy keys and every other field must still match.
      if (!automatic) for (const view of [expected.corp, expected.omni!]) {
        for (const action of view.actions) action.triggerIncome = 3
      }
      assert.deepEqual(restored.frame(), expected)
      if (!automatic) {
        const next = act(original, o => o.card === original.installed('corp')[1].uid)
        restored.restoreMenu(restored.menu().reverse())
        restored.resume(next.side, next.input)
        assert.deepEqual(restored.frame(), original.frame())
      }
      assert.deepEqual(restored.installed('corp').map(p => p.counters.credit), [6, 6])
    }
  } finally {
    effect.order = hint
  }
})

test('An automatic Buffer Drive pick must recover the same copy from the heap on replay', () => {
  const game = buffered('runner')
  const opening = [act(game, 'keep'), act(game, 'keep')]
  const target = game.runner.discard[0]
  const recover = act(game, (a) => a.id === 'buffer_drive')
  assert.equal(game.runner.deck[0], target)

  const restored = buffered('runner')
  for (const { side, input } of opening) restored.resume(side, input)
  const substitute = restored.runner.hand[0]
  assert.equal(substitute.id, target.id)
  restored.move(restored.runner.discard[0], 'hand')
  restored.move(substitute, 'discard')
  assert.throws(() => restored.resume(recover.side, recover.input), /timing/)
  assert.equal(substitute.zone, 'discard')
})

test('A saved decline skips repeated Shackleton responses even if the new prompts have different wording', () => {
  function deal() {
    const g = new Match(
      'quick',
      { ...decks['starter-corp'], cards: { shackleton_grid: 1, pharos: 1, hedge_fund: 12 } },
      { ...decks['starter-runner'], cards: { cleaver: 1, overclock: 10 } },
    )
    g.active = 'runner'
    place(g, 'shackleton_grid', 'rd')
    place(g, 'pharos', 'rd')
    place(g, 'cleaver')
    return g
  }
  const g = deal()
  const past = [
    act(g, 'keep'),
    act(g, 'keep'),
    act(g, 'play'),
    act(g, (a) => a.label === 'R&D'),
    act(g, (a) => a.dynamic === 'auto-pump-and-break'),
    act(g, (a) => a.label === 'No'),
  ]
  const restored = deal()
  let asks = 0
  restored.yes = (side, msg, focus) => {
    const prompt = typeof msg === 'string' ? msg : msg.prompt
    return Match.prototype.yes.call(restored, side, prompt + ' ' + ++asks, focus)
  }
  for (const { side, input } of past) restored.resume(side, input)
  assert.ok(asks > 1)
  assert.ok(restored.run?.subs.every((s) => s.broken))
  assert.deepEqual(restored.frame(), g.frame())
})

test('Replay rejects missing or misaligned timing decisions', () => {
  const g = buffered('runner')
  const first = act(g, 'keep'),
    second = act(g, 'keep')
  assert.ok(second.input.route.length)
  for (const route of [second.input.route.slice(1), second.input.route.concat(second.input.route)]) {
    const restored = buffered('runner')
    restored.resume(first.side, first.input)
    assert.throws(() => restored.resume(second.side, { ...second.input, route }), /timing/)
  }
})

test('Privileged Access skips a forced second effect in Smart but preserves both optional installs and a saved manual stop', () => {
  function offer() {
    const g = new Match('two installs', decks['starter-corp'], {
      ...decks['starter-runner'], cards: { privileged_access: 1, daily_casts: 1, unity: 1, sure_gamble: 10 },
    })
    g.active = 'runner'
    g.runner.extraPoints = 3
    g.runner.credits = 10
    for (const p of [...g.runner.deck, ...g.runner.hand]) {
      if (p.id === 'privileged_access') g.move(p, 'hand')
      if (['daily_casts', 'unity'].includes(p.id)) g.move(p, 'discard')
    }
    act(g, 'keep')
    act(g, 'keep')
    act(g, a => a.id === 'privileged_access')
    act(g, 'continue')
    act(g, a => a.mode === 'install-a-resource')
    return g
  }
  for (const manual of [false, true]) {
    const g = offer(), restored = offer()
    g.manualWindows.runner = manual
    const { side, input } = act(g, a => a.mode === 'decline')
    restored.resume(side, input)
    assert.deepEqual(restored.menu(), g.menu())
    if (manual) act(restored, a => a.mode === 'install-a-program')
    assert.ok(restored.project('runner').actions.some(a => a.mode === 'decline'))
    act(restored, a => a.id === 'unity')
    assert.ok(restored.runner.discard.some(p => p.id === 'daily_casts'))
    assert.ok(restored.rig.some(p => p.id === 'unity'))
  }
})
