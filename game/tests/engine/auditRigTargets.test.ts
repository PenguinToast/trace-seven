import assert from 'node:assert/strict'
import test from 'node:test'
import { reopen } from './restore.ts'
import { cardAbilities, responseWindow } from '../../engine/actions.ts'
import { positionAt } from '../../engine/effects.ts'
import { priorityStop } from '../../engine/priority.ts'
import { registry } from '../../registry.ts'
import { add, board, exercise, fixture, install, pass, pick, run, start, step, use } from '../rulings/legacyBoardHelpers.ts'

test('Severnius grants another access for each complete pair of trashed cards', () => {
  for (const n of [2, 3, 4, 5]) {
    const g = board(), p = install(g, 'severnius_stim_implant')
    for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
    for (let i = 0; i < 3; i++) add(g, 'hostile_takeover', 'deck')
    use(g, p, d => d.phase === 'choice' ? pick(d, String(n), 'R&D') : pass(d))
    assert.equal(g.runner.hand.length, 5 - n)
    assert.equal(g.runner.scored.length, n < 4 ? 2 : 3)
    assert.equal(g.runner.clicks, 3)
  }
})

test('Only the click is a Severnius cost. A short grip is trashed in full before the run', () => {
  for (const n of [0, 1]) {
    const g = board(), p = install(g, 'severnius_stim_implant')
    if (n) add(g, 'sure_gamble')
    const left = add(g, 'project_atlas', 'deck'), first = add(g, 'hostile_takeover', 'deck')
    use(g, p, d => {
      if (positionAt(d).choice.choose !== 'server') return pass(d)
      assert.equal(g.runner.hand.length, 0)
      assert.equal(g.runner.discard.length, n)
      return pick(d, 'R&D')
    })
    assert.equal(g.runner.clicks, 3)
    assert.deepEqual(g.runner.scored, [first])
    assert.equal(g.corp.deck[0], left)
  }
})

test('Severnius retains its original two-card minimum in older saves', () => {
  const g = board(), p = install(g, 'severnius_stim_implant')
  Object.assign(g, { cardPoolVersion: 6 })
  add(g, 'sure_gamble')
  assert.ok(!registry[p.id].abilities!(g, p, 'runner', 'action').some(o => o.exec))
  add(g, 'sure_gamble')
  use(g, p, pass)
  assert.equal(g.runner.hand.length, 0)
  assert.ok(g.flags.success)
})

test('Street Peddler installs Aniccam before trashing any remaining hosted events', () => {
  for (const legacy of [false, true]) {
    const g = board()
    if (legacy) Object.assign(g, { cardPoolVersion: 6 })
    const drawn = add(g, 'wildcat_strike', 'deck')
    const event = add(g, 'sure_gamble', 'deck'), second = add(g, 'daily_casts', 'deck')
    const console = add(g, 'aniccam', 'deck'), p = install(g, 'street_peddler')
    use(g, p, d => {
      if (positionAt(d).choice.choose !== 'install-hosted') return pass(d)
      assert.equal(p.zone, legacy ? 'installed' : 'discard')
      for (const t of [console, event, second]) {
        assert.equal(t.zone, legacy ? 'hosted' : 'other')
        assert.equal(t.faceup, false)
        assert.ok(!g.project('corp').runner.other.some(c => c.id === t.id))
      }
      return pick(d, console)
    })
    assert.equal(console.zone, 'installed')
    assert.equal(g.runner.credits, 28)
    assert.equal(event.zone, 'discard')
    assert.equal(second.zone, 'discard')
    assert.equal(drawn.zone, legacy ? 'deck' : 'hand')
  }
})

test('A Peddler hosting three events can be trashed deliberately without a Smart pause', () => {
  const g = board()
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble', 'deck')
  const p = install(g, 'street_peddler')
  g.active = 'corp'
  const options = cardAbilities(g, 'runner', responseWindow).filter(o => o.id === p.id)
  assert.ok(priorityStop(g, 'runner', 'able', 'response', options, false))
  assert.ok(!priorityStop(g, 'runner', 'smart', 'response', options, false))
  exercise(options[0].exec!(), pass)
  assert.equal(g.runner.discard.length, 4)
  assert.equal(p.zone, 'discard')
  assert.equal(g.runner.clicks, 4)
})

test('Reclaim installs hardware or a virtual resource from the heap, paying full cost', () => {
  for (const id of ['the_twinning', 'plascrete_carapace']) {
    const g = board(), p = install(g, 'reclaim')
    const cost = add(g, 'corroder'), target = add(g, id, 'discard')
    use(g, p, d => pick(d, target, cost))
    assert.equal(cost.zone, 'discard')
    assert.equal(target.zone, 'installed')
    assert.equal(g.runner.credits, 27)
  }
})

test('Street Peddler may install a program or resource for one credit less', () => {
  for (const id of ['daily_casts', 'corroder']) {
    const g = board(), t = add(g, id, 'deck'), hardware = add(g, 'plascrete_carapace', 'deck')
    const p = install(g, 'street_peddler')
    use(g, p, d => pick(d, t))
    assert.equal(hardware.zone, 'discard')
    assert.equal(t.zone, 'installed')
    assert.equal(g.runner.credits, 31 - t.card.cost!)
  }
})

test('The Artist and Paule’s Café can discount hardware with a program also in the grip', () => {
  for (const id of ['the_artist', 'paules_cafe']) {
    const g = board(), p = install(g, id)
    install(g, 'mr_li')
    const t = add(g, 'plascrete_carapace'), program = add(g, 'corroder')
    if (id === 'paules_cafe') {
      use(g, p, d => pick(d, t))
      assert.equal(t.host, p)
    }
    use(g, p, d => pick(d, t), 1)
    assert.equal(t.zone, 'installed')
    assert.equal(t.counters.power, 4)
    assert.equal(program.zone, 'hand')
    assert.equal(g.runner.credits, id === 'paules_cafe' ? 27 : 28)
  }
})

test('Security Chip boosting a normal breaker does not extend the boost to Cloud breakers', () => {
  const g = board(), p = install(g, 'security_chip')
  const a = install(g, 'gs_shrike_m2'), b = install(g, 'corroder')
  run(g)
  const first = g.strength(a), second = g.strength(b)
  use(g, p, d => pick(d, b, a))
  assert.equal(g.strength(a), first)
  assert.ok(g.strength(b) > second)
  assert.equal(p.zone, 'discard')
})

test('Assimilator can select either a facedown event or hardware, leaving the other untouched', () => {
  for (const trash of [true, false]) {
    const g = board(), p = install(g, 'assimilator')
    const event = add(g, 'sure_gamble'), hardware = add(g, 'plascrete_carapace')
    exercise(g.installFacedown([event, hardware], p))
    use(g, p, d => pick(d, trash ? event : hardware))
    assert.equal(event.zone, trash ? 'discard' : 'installed')
    assert.equal(!!hardware.faceup, !trash)
    assert.equal(hardware.zone, 'installed')
    assert.ok(!hardware.counters.power, 'turning it faceup is not installing it')
    assert.equal(g.runner.credits, 30)
    assert.equal(g.runner.clicks, 2)
  }
})

test('Reopening Street Peddler during the choice and a later install trigger keeps leftovers private', () => {
  let g = fixture()
  g.active = 'runner'
  install(g, 'paige_piper')
  add(g, 'sure_gamble', 'deck')
  add(g, 'aniccam', 'deck')
  add(g, 'corroder', 'deck')
  const p = install(g, 'street_peddler')
  start(g)
  step(g, 'ability', p)
  g = reopen(g)
  const card = g.project('runner').actions.find(a => a.id === 'aniccam')
  assert.ok(card)
  g.apply('runner', card.key)
  g = reopen(g)
  assert.equal(g.runner.discard.length, 1)
  assert.ok(g.project('corp').runner.other.every(c => !c.id))
  const skip = g.project('runner').actions.find(a => a.label === 'Decline')
  assert.ok(skip)
  const before = g.runner.hand.length
  g.apply('runner', skip.key)
  assert.ok(g.rig.some(p => p.id === 'aniccam'))
  assert.equal(g.runner.discard.length, 3)
  assert.equal(g.runner.hand.length, before + 1)
})

test('Capstone draws a card only when the chosen title is already installed', () => {
  for (const matched of [true, false]) {
    const g = board(), p = install(g, 'capstone'), copy = add(g, 'capstone')
    const other = add(g, 'plascrete_carapace'), top = add(g, 'sure_gamble', 'deck')
    const chosen = matched ? copy : other
    use(g, p, d => d.options.some(o => o.card === chosen.uid) ? pick(d, chosen) : pass(d))
    assert.equal(chosen.zone, 'discard')
    assert.equal((matched ? other : copy).zone, 'hand')
    assert.equal(top.zone, matched ? 'hand' : 'deck')
    assert.equal(g.runner.clicks, 3)
  }
})
