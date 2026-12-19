import assert from 'node:assert/strict'
import test from 'node:test'
import { positionAt } from '../../engine/effects.ts'
import { board, add, exercise, install, pick, scored, use, yes } from '../rulings/legacyBoardHelpers.ts'
import { decline, amount, answerFor } from './rigChoiceHelpers.ts'

test('Reclaim must install a valid heap target after paying both trash costs', () => {
  for (const legacy of [false, true]) {
    const g = board()
    if (legacy) Object.assign(g, { cardPoolVersion: 5 })
    const reclaim = install(g, 'reclaim')
    const paid = add(g, 'corroder'), hardware = add(g, 'plascrete_carapace', 'discard')
    const location = add(g, 'wyldside', 'discard')
    use(g, reclaim, d => {
      if (positionAt(d).choice.choose !== 'install-card') return pick(d, paid)
      const cards = d.options.map(o => o.card)
      assert.ok(cards.includes(paid.uid) && cards.includes(hardware.uid))
      assert.ok(!cards.includes(location.uid))
      assert.equal(d.options.some(o => o.mode === 'decline'), legacy)
      return legacy ? decline(d) : pick(d, paid)
    })
    assert.equal(paid.zone, legacy ? 'discard' : 'installed')
    assert.equal(g.runner.credits, legacy ? 30 : 28)
    assert.equal(g.runner.clicks, 3)
    assert.equal(reclaim.zone, 'discard')
    assert.equal(hardware.zone, 'discard')
  }
})

test('Reclaim can pay its costs even if no eligible card remains affordable', () => {
  const g = board(), p = install(g, 'reclaim'), t = add(g, 'corroder')
  g.runner.credits = 0
  use(g, p)
  assert.equal(p.zone, 'discard')
  assert.equal(t.zone, 'discard')
  assert.equal(g.runner.clicks, 3)
})

test('Failing a qualified stack search shuffles without undoing its cost', () => {
  for (const id of ['artist_colony', 'crypt', 'rosetta_2_0', 'tyson_observatory']) {
    const g = board(), p = install(g, id)
    const old = install(g, 'corroder')
    g.addToScore(add(g, 'hostile_takeover'), 'runner')
    if (id === 'crypt') p.counters.virus = 3
    const target = add(g, id === 'crypt' ? 'imp' : id === 'tyson_observatory' ? 'rabbit_hole' : 'yog_0', 'deck')
    const uid = target.uid
    const answer = answerFor(p, d => {
      if (positionAt(d).choice.choose === 'remove') return pick(d, old)
      return decline(d)
    })
    use(g, p, answer.choose)
    answer.check()
    assert.equal(target.zone, 'deck')
    assert.notEqual(target.uid, uid, 'shuffled stack')
    assert.equal(g.runner.hand.length, 0)
    assert.equal(g.runner.credits, 30)
    if (id === 'crypt') assert.equal(p.zone, 'discard')
    if (id === 'artist_colony') assert.equal(g.runner.scored.length, 0)
    if (id === 'rosetta_2_0') assert.equal(old.marks.removed, 1)
    if (id === 'tyson_observatory') assert.equal(g.runner.clicks, 2)
  }
})

test('A Replicator or Paige Piper search can shuffle without moving even a matching copy', () => {
  for (const id of ['paige_piper', 'replicator']) {
    const g = board(), p = install(g, id)
    g.flags = {}
    const t = add(g, 'plascrete_carapace'), copy = add(g, t.id, 'deck'), uid = copy.uid
    const answer = answerFor(p, d => {
      if (id === 'paige_piper') return amount(0)(d)
      return positionAt(d).choice.choose === 'search' ? yes(d) : decline(d)
    })
    exercise(g.install(t), answer.choose)
    answer.check()
    assert.equal(copy.zone, 'deck')
    assert.notEqual(copy.uid, uid)
    assert.equal(t.zone, 'installed')
    assert.equal(g.runner.credits, 27)
  }
})

test('Refusing the Logos, Paige Piper or Rabbit Hole search preserves the stack order', () => {
  for (const id of ['logos', 'paige_piper', 'rabbit_hole']) {
    const g = board(), p = id === 'logos' ? install(g, id) : add(g, id)
    add(g, id, 'deck')
    const before = g.runner.deck.map(t => t.uid)
    const answer = answerFor(p)
    exercise(id === 'logos' ? g.emit('score', scored(g, 'project_atlas')) : g.install(p), answer.choose)
    answer.check()
    assert.deepEqual(g.runner.deck.map(t => t.uid), before)
    assert.equal(p.zone, 'installed')
  }
})

test('The Supplier and Ásmund can keep a hosted card at turn start', () => {
  for (const id of ['the_supplier', 'asmund_pudlat']) {
    const g = board(), p = add(g, id)
    const t = id === 'the_supplier' ? add(g, 'plascrete_carapace') : add(g, 'imp', 'deck')
    exercise(g.install(p, undefined, Infinity), d => pick(d, t))
    if (id === 'the_supplier') use(g, p, d => pick(d, t))
    assert.equal(t.host?.uid, p.uid)
    assert.ok(!g.runner.hand.includes(t) && !g.runner.deck.includes(t))
    const answer = answerFor(p)
    exercise(g.emit('turnStart'), answer.choose)
    answer.check()
    assert.equal(t.host, p)
    assert.notEqual(t.zone, 'installed')
    assert.equal(g.runner.credits, 30)
  }
})

test('Madani may host no programs when spending its click', () => {
  const g = board(), p = install(g, 'madani'), t = add(g, 'corroder'), answer = answerFor(p)
  use(g, p, answer.choose)
  answer.check()
  assert.equal(t.zone, 'hand')
  assert.equal(g.hosted(p).length, 0)
  assert.equal(g.runner.clicks, 3)
})

test('Prognostic Q-Loop can leave a revealed, affordable program atop the stack', () => {
  const g = board(), p = install(g, 'prognostic_q_loop'), t = add(g, 'corroder', 'deck')
  const answer = answerFor(p)
  use(g, p, answer.choose)
  answer.check()
  assert.equal(p.marks.used, g.serial)
  assert.equal(g.runner.credits, 29)
  assert.equal(g.runner.deck[0], t)
})

test('Gachapon still removes the remaining three cards when no card is installed', () => {
  const g = board(), p = install(g, 'gachapon')
  const six = Array.from({ length: 6 }, () => add(g, 'corroder', 'deck'))
  use(g, p, decline)
  assert.equal(six.filter(t => t.zone === 'deck').length, 3)
  assert.equal(six.filter(t => t.marks.removed).length, 3)
  assert.equal(g.runner.credits, 30)
  assert.equal(p.zone, 'discard')
})

test('The Back may recover zero cards but still removes itself', () => {
  const g = board(), p = install(g, 'the_back'), t = add(g, 'clone_chip', 'discard')
  p.counters.power = 1
  const answer = answerFor(p)
  use(g, p, answer.choose)
  answer.check()
  assert.equal(p.marks.removed, 1)
  assert.equal(t.zone, 'discard')
})

test('The Wizard’s Chest can install either a program or a resource or shuffle everything back', () => {
  for (const id of ['corroder', 'wyldside']) for (const take of [false, true]) {
    const g = board(), p = install(g, 'the_wizards_chest')
    for (const site of ['hq', 'rd', 'archives']) g.flags['success:' + site] = 1
    const t = add(g, id, 'deck'), other = add(g, id, 'deck'), event = add(g, 'sure_gamble', 'deck')
    const uid = other.uid
    use(g, p, d => positionAt(d).choice.choose === 'card-type'
      ? pick(d, new RegExp(t.card.type, 'i'))
      : take ? pick(d, t) : decline(d))
    assert.equal(t.zone, take ? 'installed' : 'deck')
    assert.equal(other.zone, 'deck')
    assert.notEqual(other.uid, uid)
    assert.equal(event.zone, 'deck')
    assert.equal(p.zone, 'discard')
    assert.equal(g.runner.credits, 30)
  }
})
