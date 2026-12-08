import assert from 'node:assert/strict'
import test from 'node:test'
import { choose, type Memory } from '../../ai.ts'
import { Match } from '../../engine.ts'
import { library } from '../../lists.ts'
import { fire, next, play, run, type Answer } from '../rulings/rigCases.ts'

// Draw the position from registered copies so both lists and the unseen counts agree.
function position(corp: typeof library[string], runner = library['adv-criminal']) {
  const g = new Match('research', corp, runner)
  function clear() {
    for (const p of g.corp.hand.slice()) g.move(p, 'deck')
  }
  clear()
  function take(id: string) {
    const p = g.corp.deck.find(t => t.id === id)
    assert.ok(p, id)
    g.move(p, 'hand')
    return p
  }
  function top(...ids: string[]) {
    for (const p of ids.map(take).reverse()) g.move(p, 'deck')
  }
  function activate(id: string, server = 'new') {
    const p = take(id)
    play(g.install(p, server, Infinity))
    play(g.rez(p, Infinity))
    return p
  }
  const memory: Memory = {}
  const pilot: Answer = d => {
    if (d.side !== 'corp') return next(d)
    const previous = g['current']
    g['current'] = d
    const view = g.project('corp')
    g['current'] = previous
    const key = choose(view, 'hard', memory, runner.cards)
    return view.actions.findIndex(a => a.key === key)
  }
  return { g, clear, take, top, activate, pilot }
}

test('AU Co. keeps income through agenda flood only when Spin Doctor can cover a winning Archives steal', () => {
  for (const safe of [false, true]) {
    const { g, clear, take, top, activate, pilot } = position(library['adv-jinteki'])
    if (safe) {
      activate('spin_doctor')
      clear() // Return the Doctor’s draws before arranging HQ.
    }
    g.runner.extraPoints = g.goal - 3
    g.check()
    g.corp.identity.counters.power = 2
    g.corp.credits = 2
    take('see_how_they_run')
    take('longevity_serum')
    top('fujii_asset_retrieval', 'nico_campaign', 'fujii_asset_retrieval', 'palisade')
    play(g['beginTurn']('corp', g.corp), pilot)
    assert.deepEqual(g.corp.discard.map(t => t.id), [safe ? 'fujii_asset_retrieval' : 'nico_campaign'])
    assert.equal(g.corp.hand.some(t => t.id === 'nico_campaign'), safe)
  }
})

test('Federal Fundraising leaves a blank over an agenda unless the Runner can reach past it', () => {
  for (const event of ['eye_for_an_eye', 'trick_shot']) {
    const deck = library['adv-anarch']
    const { g, take, top, activate, pilot } = position(library['adv-nbn'],
      { ...deck, cards: { ...deck.cards, finality: 0, [event]: 3 } })
    if (!g.runner.hand.length) play(g.draw('runner', 5))
    g.runner.credits = 10
    activate('federal_fundraising')
    g.corp.credits = 0
    take('kingmaking')
    take('tomorrows_headline')
    top('kingmaking', 'palisade', 'predictive_planogram')
    play(g['beginTurn']('corp', g.corp), pilot)
    const added = g.corp.hand.slice(2).map(t => t.id)
    if (event === 'eye_for_an_eye') {
      assert.deepEqual(added, ['predictive_planogram'])
      assert.deepEqual(g.corp.deck.slice(0, 2).map(t => t.id), ['palisade', 'kingmaking'])
    } else {
      assert.deepEqual(added.sort(), ['kingmaking', 'predictive_planogram'])
      assert.equal(g.corp.deck[0].id, 'palisade')
    }
  }
})

test('Knowledge Seeker puts both agendas below the two accesses on an R&D run', () => {
  const deck = library['adv-nbn']
  const { g, top, activate, pilot } = position({ ...deck, cards: { ...deck.cards, knowledge_seeker: 1 } })
  const ice = activate('knowledge_seeker', 'rd')
  top('kingmaking', 'tomorrows_headline', 'palisade', 'hedge_fund')
  g.active = 'runner'
  const attack = run(g, ice)
  attack.phase = 'encounter-ice'
  attack.extra = 1
  fire(g, ice, 1, pilot)
  assert.deepEqual(g.corp.deck.slice(0, 2).map(t => t.id).sort(), ['hedge_fund', 'palisade'])
})

test('AU Co. keeps both damage operations over an exposed agenda only for a funded flatline', () => {
  for (const [tags, bank, lethal] of [[1, 6, false], [2, 4, false], [2, 6, true]] as const) {
    const deck = library['adv-jinteki']
    const { g, top, pilot } = position({ ...deck, cards: { ...deck.cards, end_of_the_line: 2 } })
    if (!g.runner.hand.length) play(g.draw('runner', 5))
    g.runner.tags = tags
    g.corp.credits = bank
    g.corp.identity.counters.power = 2
    top('end_of_the_line', 'fujii_asset_retrieval', 'end_of_the_line', 'palisade')
    play(g['beginTurn']('corp', g.corp), pilot)
    assert.equal(g.corp.discard[0].id, lethal ? 'fujii_asset_retrieval' : 'end_of_the_line')
  }
})
