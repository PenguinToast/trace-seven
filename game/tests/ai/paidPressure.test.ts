import assert from 'node:assert/strict'
import test from 'node:test'
import { decide } from '../../ai.ts'
import { registry } from '../../registry.ts'
import type { Flow } from '../../engine/api.ts'
import { add, fixture, put, rez, run } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

// Resolve the card up to its real payment prompt. Keep the grip hidden
// and supply both lists separately, just as in an open-list match.
function accepts(g: ReturnType<typeof fixture>, effect: Flow, runner: Record<string, number> = { sure_gamble: 8 }) {
  const prompt = effect.next()
  assert.ok(!prompt.done)
  const v = decisionView(g, prompt.value)
  v.decklist = {}
  for (const t of [...g.corp.deck, ...g.corp.hand, ...g.corp.discard, ...g.runner.scored, ...g.servers.flatMap(s => [...s.root, ...s.ice])])
    v.decklist[t.id] = (v.decklist[t.id] ?? 0) + 1
  const result = decide(v, 'hard', {}, runner)
  assert.ok(!result.genericYes)
  assert.equal(result.action.pickPurpose, 'optional')
  return result.action.answer
}

test('Behold needs pressure worth buying given the remaining lists and time to clear', () => {
  function tag(payoff: 'hand' | 'deck' | 'spent' | 'none', clicks: number, engine = false) {
    const g = fixture()
    if (payoff !== 'none') add(g, 'end_of_the_line', payoff === 'spent' ? 'discard' : payoff)
    if (clicks) put(g, 'daily_casts')
    const trap = add(g, 'behold')
    run(g)
    g.runner.clicks = clicks
    g.runner.credits = 4
    g.corp.credits = 6
    return accepts(g, registry[trap.id].access!(g, trap), engine ? { manuel_lattes_de_moura: 3 } : { daily_casts: 3 })
  }
  assert.equal(tag('none', 0), false)
  assert.equal(tag('deck', 0), true)
  assert.equal(tag('spent', 0), false)
  assert.equal(tag('hand', 0, true), true)
  assert.equal(tag('none', 2), true)
  assert.equal(tag('none', 2, true), false)
})

test('A charged run shield can blank Byte, but a lethal hit outranks a scoring reserve', () => {
  function trigger(grip: number, shield: number) {
    const g = fixture()
    if (shield) put(g, 'airbladex_jsrf_ed').counters.power = shield
    put(g, 'offworld_office', 'new').counters.advancement = 1
    for (let i = 0; i < grip; i++) add(g, 'sure_gamble')
    const trap = add(g, 'byte')
    run(g)
    g.runner.clicks = 0
    g.corp.credits = 4
    return accepts(g, registry[trap.id].access!(g, trap))
  }
  assert.equal(trigger(2, 0), true)
  assert.equal(trigger(3, 0), false)
  assert.equal(trigger(2, 3), false)
})

test('Oppo uses tags already given, bank after payment and real targets for the follow-up', () => {
  function boost(tool: string, bank: number, existing: number, hardware = false, pile: 'hand' | 'deck' | 'discard' = 'hand') {
    const g = fixture()
    g.active = 'corp'
    g.addToScore(add(g, 'send_a_message'), 'runner')
    g.check()
    if (hardware) put(g, 'solidarity_badge')
    add(g, tool, pile)
    const op = add(g, 'oppo_research')
    g.runner.tags = existing
    g.runner.credits = 4
    g.corp.credits = bank
    return accepts(g, registry[op.id].play!(g, op))
  }
  assert.equal(boost('end_of_the_line', 6, 0), true)
  assert.equal(boost('end_of_the_line', 5, 0), false)
  assert.equal(boost('end_of_the_line', 6, 4), false)
  assert.equal(boost('mindscaping', 7, 1, false, 'deck'), true)
  assert.equal(boost('mindscaping', 7, 1, false, 'discard'), false)
  assert.equal(boost('mindscaping', 7, 3, false, 'deck'), false)
  assert.equal(boost('retribution', 7, 0), false)
  assert.equal(boost('retribution', 7, 0, true), true)
})

test('Nonequivalent Exchange keeps its first payout when the second funds a complete clear', () => {
  function share(credits: number, badge: boolean) {
    const g = fixture()
    g.active = 'corp'
    if (badge) put(g, 'solidarity_badge').counters.power = 1
    g.runner.tags = 3
    g.runner.credits = credits
    const op = add(g, 'nonequivalent_exchange')
    return accepts(g, registry[op.id].play!(g, op))
  }
  assert.equal(share(4, false), false)
  assert.equal(share(4, true), true)
  assert.equal(share(6, false), true)
})

test('Decline shared income that lets the Runner draw, install a fracter and steal', () => {
  function share(credits: number) {
    const g = fixture()
    g.active = 'corp'
    const ice = rez(g, 'palisade', 'new')
    put(g, 'project_ingatan', ice.server)
    g.runner.credits = credits
    add(g, 'marjanah', 'deck')
    const op = add(g, 'nonequivalent_exchange')
    return accepts(g, registry[op.id].play!(g, op), { marjanah: 1, sure_gamble: 8 })
  }
  assert.equal(share(3), false)
  assert.equal(share(10), true)
})

test('Hard counts the full HQ payment before using a tag to trash a resource', () => {
  const g = fixture(undefined, 'sebastiao_souza_pessoa_activist_organizer')
  put(g, 'manuel_lattes_de_moura')
  g.active = 'corp'
  g.corp.clicks = 1
  g.corp.deck.splice(5)
  g.runner.tags = 1
  g.addToScore(add(g, 'send_a_message'), 'runner')
  g.check()
  add(g, 'send_a_message')
  add(g, 'seamless_launch')
  function decision() {
    g['current'] = { side: 'corp', phase: 'action', options: g['basics']('corp') }
    const v = g.project('corp')
    const trash = v.actions.find(a => a.kind === 'trash-resource')!
    assert.equal(trash.trashFromHQ, 2)
    assert.equal(g.project('runner').actions.length, 0)
    return decide(v, 'hard', {}, { manuel_lattes_de_moura: 1 }).action === trash
  }
  assert.equal(decision(), false)
  add(g, 'seamless_launch')
  assert.equal(decision(), true)
})
