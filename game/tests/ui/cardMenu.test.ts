import assert from 'node:assert/strict'
import test from 'node:test'
import { labeled, msg } from '../../engine/messages.ts'
import { board, cardMenu } from '../../ui/table/board.ts'
import { commandLabels } from '../../ui/table/commandLabels.ts'
import { upfrontPair } from '../../ui/table/upfrontPair.ts'
import { panelAbilitySources, simpleConfirmation } from '../../ui/table/abilitySources.ts'
import { add, fixture, identity, install, live, scored, start, step } from '../rulings/corpRulingsHelpers.ts'

test('Conduit owns both answers after a successful run, but only Yes places a counter', () => {
  for (const yes of [false, true]) {
    const g = fixture()
    g.active = 'runner'
    const source = install(g, 'conduit')
    add(g, 'hedge_fund', 'deck')
    start(g)
    g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
    step(g, 'continue')
    g.apply('runner', g.project('runner').actions.find(a => a.access === 'leave')!.key)
    const v = g.project('runner')
    const sources = panelAbilitySources(v, v.actions)
    assert(simpleConfirmation(v.actions))
    for (const a of v.actions) assert.equal(sources.get(a)?.uid, source.uid)
    g.apply('runner', v.actions.find(a => a.answer === yes)!.key)
    assert.equal(source.counters.virus ?? 0, Number(yes))
  }
})

test('A bypass and its decline stay on the same program even when declining skips several copies', () => {
  for (const copies of [1, 2]) {
    const g = fixture()
    g.active = 'runner'
    const source = install(g, 'malandragem')
    if (copies > 1) install(g, source.id)
    live(g, 'palisade', 'rd')
    start(g)
    g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
    const v = g.project('runner')
    const sources = panelAbilitySources(v, v.actions)
    assert.deepEqual(v.actions.map(a => a.mode), copies === 1 ? ['decline', 'spend'] : ['spend', 'skip-encounter'])
    assert(!simpleConfirmation(v.actions))
    for (const a of v.actions) assert.equal(sources.get(a)?.uid, source.uid)
    g.apply('runner', v.actions.find(a => a.mode !== 'spend')!.key)
    assert.equal(source.counters.power, 2)
  }
})

test('Planogram commits the chosen count and first effect, even through an optional draw', () => {
  function planogram(tags: number) {
    const g = fixture()
    identity(g, 'the_zwicky_group_invisible_hands')
    g.runner.tags = tags
    const operation = add(g, 'predictive_planogram')
    start(g)
    step(g, 'play', operation)
    const v = g.project('corp')
    return { g, pair: upfrontPair(v.focus?.id, v.actions.slice().reverse()) }
  }
  assert.equal(planogram(0).pair, undefined)
  for (const count of ['one', 'both'] as const) for (const first of ['gain', 'draw']) {
    const { g, pair } = planogram(1)
    const row = pair?.choices.find(r => r.one.mode === first)
    assert.ok(row)
    const hand = g.corp.hand.length, credits = g.corp.credits
    g.apply('corp', row[count].key)
    const earns = count === 'both' || first === 'gain'
    if (earns) {
      // Zwicky interrupts the gain. The three Planogram cards should
      // already be in HQ only if the Corp chose to draw first.
      const decline = g.project('corp').actions.find(a => a.pickPurpose === 'draw' && a.answer === false)
      assert.ok(decline)
      assert.equal(g.corp.hand.length - hand, first === 'draw' ? 3 : 0)
      g.apply('corp', decline.key)
    }
    assert.equal(g.corp.credits - credits, earns ? 3 : 0)
    assert.equal(g.corp.hand.length - hand, count === 'both' || first === 'draw' ? 3 : 0)
  }
})

test('Roughneck spends the quoted clicks even when the Corp declines to remove bad publicity', () => {
  const g = fixture()
  const source = live(g, 'roughneck_repair_squad')
  g.corp.badPub = 1
  start(g)
  const v = g.project('corp')
  const chosen = v.servers.flatMap(s => s.root).find(f => f.uid === source.uid)!
  const list = board(v, v.actions, chosen).primary
  assert.equal(list.length, 1)
  const [play] = list
  const { option } = commandLabels(v, list, chosen)(play)
  assert.equal(option?.verb, 'Gain 6₡')
  assert.equal(option?.detail, 'You may remove 1 bad publicity.')
  assert.equal(play.clickCost, undefined)
  const clicks = g.corp.clicks
  g.apply('corp', play.key)
  assert.equal(clicks - g.corp.clicks, 3)
  assert.equal(option?.cost, `${clicks - g.corp.clicks}[click]`)
  g.apply('corp', g.project('corp').actions.find(a => a.answer === false)!.key)
  assert.equal(g.corp.badPub, 1)
})

test('Basalt quotes both costs and can recover the card just trashed from R&D', () => {
  const g = fixture()
  const source = scored(g, 'the_basalt_spire', 2)
  add(g, 'hedge_fund', 'discard')
  start(g)
  const v = g.project('corp')
  const chosen = v.corp.scored.find(f => f.uid === source.uid)!
  const list = board(v, v.actions, chosen).primary
  const [play] = list
  const { option } = commandLabels(v, list, chosen)(play)
  assert.equal(option?.cost, '1 agenda counter + Trash the top card of R&D')
  const top = g.corp.deck[0]
  g.apply('corp', play.key)
  assert.equal(source.counters.agenda, 1)
  assert.equal(top.zone, 'discard')
  g.apply('corp', g.project('corp').actions.find(a => a.card === top.uid)!.key)
  assert.equal(top.zone, 'hand')
})

test('Working Prototype quotes the payment and return it can resolve, even with no visible resource', () => {
  for (const target of ['none', 'facedown', 'faceup']) {
    const g = fixture()
    const source = live(g, 'working_prototype')
    source.counters.power = 5
    const resource = target === 'none' ? undefined : install(g, 'no_free_lunch')
    if (resource) resource.faceup = target === 'faceup'
    start(g)
    const v = g.project('corp')
    const chosen = v.servers.flatMap(s => s.root).find(f => f.uid === source.uid)!
    const list = board(v, v.actions, chosen).primary
    const play = list.find(a => a.abilityMode === 'return-resource')!
    const { option } = commandLabels(v, list, chosen)(play)
    assert.ok(option)
    assert.equal(option.detail, target === 'faceup'
      ? 'Put an installed resource on top of the Runner’s stack.' : 'No installed resource to return')
    assert.equal(play.label, ['Spend 1[click] + 5 power counters', option.verb, option.detail].join(' · '))
    const { credits, clicks } = g.corp
    g.apply('corp', play.key)
    assert.equal(option.verb, `Gain ${g.corp.credits - credits}₡`)
    assert.equal(option.cost, `${clicks - g.corp.clicks}[click] + ${5 - source.counters.power} power`)
    assert.equal(g.project('corp').phase, 'action')
    if (target === 'faceup') assert.equal(g.runner.deck[0], resource)
    if (target === 'facedown') assert.equal(resource!.zone, 'installed')
  }
})

test('A hosted install totals a single quoted price but leaves a choice of prices open', () => {
  for (const several of [false, true]) {
    const g = fixture()
    g.active = 'runner'
    start(g)
    g.runner.credits = 12
    const cafe = install(g, 'paules_cafe')
    g.host(cafe, add(g, 'cleaver'))
    if (several) g.host(cafe, add(g, 'leech'))
    add(g, 'leech')
    step(g, 'credit')
    const v = g.project('runner')
    const chosen = v.rig.find(f => f.uid === cafe.uid)!
    const list = board(v, v.actions, chosen).primary
    const play = list.find(a => a.abilityMode === 'install')!
    const { option, spoken } = commandLabels(v, list, chosen)(play)
    assert.ok(option?.cost)
    assert.equal(option.cost, several ? '1₡ + install cost' : 'Pay 4₡ total')
    assert.ok(spoken.includes(option.cost))
    if (!several) assert.match(spoken, /Cleaver.*1₡.*3₡/)
    // A translated or rewritten command cannot change its quote. Conversely,
    // a caption alone must never cause the UI to calculate a price.
    const labels = commandLabels(v, list, chosen)
    assert.deepEqual(labels({ ...play, ...labeled(msg('Install')) }).option, option)
    assert.equal(labels({ ...play, terms: undefined }).option?.cost, undefined)
    assert.ok(!g.project('corp').actions.some(a => a.card === cafe.uid))
    play.terms!.cost = msg('Install')
    const fresh = g.project('runner').actions.find(a => a.key === play.key)!
    assert.equal(labels(fresh).option?.cost, option.cost)
  }
})

test('Only the one-effect version of a Smart timing question uses the single-choice menu', () => {
  for (const one of [false, true]) {
    const g = fixture(true)
    g.active = 'runner'
    start(g)
    g.runner.clicks = 1
    live(g, 'wall_to_wall')
    if (one) live(g, 'spin_doctor')
    g.apply('runner', 'stop/start-window/always')
    step(g, 'credit')
    step(g, 'end-turn')
    const v = g.project('corp')
    assert.equal(v.earlyChoice?.id, 'wall_to_wall')
    assert.equal(cardMenu(v, v.actions), one ? 'effects' : undefined)
    const answer = v.actions.find(a => a.earlyAnswer)!
    const pass = v.actions.find(a => a.kind === 'continue')!
    assert.equal(cardMenu(v, [answer, pass]), undefined)
  }
})
