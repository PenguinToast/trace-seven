import { test } from 'node:test'
import assert from 'node:assert/strict'
import { cards, deckStats, validate } from '../../catalog.ts'
import { library as decks, canPair } from '../../lists.ts'
import { getChapter, chapterCount, scenarioFor, type Flags } from '../../story/index.ts'
import { selectSetup } from '../../story/setup.ts'
import { Match } from '../../engine.ts'

test('Every story route has legal decks, enough copies for its scripted board and a stable journal', () => {
  const routes: Flags[] = []
  function visit(n: number, flags: Flags) {
    const c = getChapter(n, flags)
    const home = decks[c.deck]
    const away = decks[c.enemyDeck]
    assert.equal(home.side, c.side)
    assert.notEqual(home.side, away.side)
    assert.ok(canPair(home, away), c.title)
    assert.deepEqual([validate(home), validate(away)], [[], []])
    // Keep every scripted opening possible without adding cards to either deck.
    const [corp, runner] = c.side === 'corp' ? [home, away] : [away, home]
    const scenario = scenarioFor(c)
    const v = new Match('route', corp, runner, scenario).project(c.side)
    assert.equal(v.corp.goal, 7, c.title)
    assert.equal(v.runner.goal, 7, c.title)
    if (n === 8 || n === 9) {
      assert.equal(c.side, n === 8 ? 'runner' : 'corp')
      assert.equal(v.mission, undefined, c.title)
      assert.deepEqual(v, new Match('route', corp, runner).project(c.side))
    } else assert.equal(v.mission?.id, c.mission)
    const setup = scenario ? selectSetup(scenario, corp, runner, () => 0) : {}
    const stock = { ...corp.cards, ...runner.cards }
    for (const id of [
      ...(setup.corp?.hand ?? []),
      ...(setup.corp?.discard ?? []),
      ...(setup.runner?.hand ?? []),
      ...(setup.runner?.discard ?? []),
      ...(setup.servers ?? []).flatMap((s) => [...(s.ice ?? []), ...(s.root ?? [])]),
    ])
      assert.ok(stock[id]-- > 0, c.title + ' needs ' + id)
    if (c.choice) {
      const { key, options } = c.choice
      assert.ok(!flags[key])
      for (const opt of options) {
        const next = { ...flags, [key]: opt.value }
        for (let i = 1; i <= n; i++) assert.deepEqual(getChapter(i, next), getChapter(i, flags))
        if (opt.deck) assert.equal(getChapter(n + 1, next).deck, opt.deck)
        visit(n + 1, next)
      }
    } else if (n < chapterCount) visit(n + 1, flags)
    else routes.push(flags)
  }
  visit(1, {})
  assert.equal(routes.length, 32)
  assert.equal(new Set(routes.map((f) => JSON.stringify(getChapter(10, f).closing))).size, 16)
  assert.notEqual(getChapter(8, { body: 'clinic' }).enemyDeck, getChapter(8, { body: 'studio' }).enemyDeck)
  assert.equal(getChapter(10, { tape: 'commission' }).side, 'corp')
  assert.equal(getChapter(10, { tape: 'erase' }).side, 'runner')
})

test('Flatlining a crew member changes the aftermath without changing the setup or the choices', () => {
  for (const n of [7, 9]) {
    const { closing, winLine, ...chapter } = getChapter(n, {}, 'Mission complete')
    const { closing: injury, winLine: response, ...rest } = getChapter(n, {}, 'Flatline')
    assert.notDeepEqual(injury, closing)
    assert.notDeepEqual(response, winLine)
    assert.deepEqual(rest, chapter)
  }
})

test('Both transfer routes refer a flatlined broker for care without interrupting Luz’s move', () => {
  for (const custody of ['vault', 'decoy']) {
    const { winLine, ...move } = getChapter(5, { custody })
    const { winLine: response, ...after } = getChapter(5, { custody }, 'Flatline')
    assert.ok(response.readout)
    assert.equal(winLine.readout, undefined)
    assert.deepEqual(after, move)
  }
})

test('Fixed lists, influence, point thresholds, factions and bans survive deck edits', () => {
  const starter = structuredClone(decks['starter-runner'])
  starter.cards.mayfly--
  assert.match(validate(starter).join(), /exact NSG list/)
  starter.format = 'open'
  assert.match(validate(starter).join(), /Catalyst.*ineligible/)
  const runner = structuredClone(decks.conduit)
  runner.cards.conduit++
  assert.match(validate(runner).join(), /influence/)
  runner.format = 'standard'
  runner.cards.cleaver = 1
  assert.match(validate(runner).join(), /Cleaver is ineligible/)
  const corp = structuredClone(decks.built)
  assert.equal(deckStats(corp).required, 18)
  corp.cards.tithe++
  corp.cards.longevity_serum = 1
  corp.cards.urtica_cipher = 3
  assert.equal(deckStats(corp).required, 20)
  assert.match(validate(corp).join(), /Longevity Serum is faction-only/)
  corp.identity = 'ampere_cybernetics_for_anyone'
  corp.format = 'open'
  const err = validate(corp).join()
  assert.match(err, /quantity of 1 to 1/)
  assert.doesNotMatch(err, /faction-only/)
  corp.identity = decks.built.identity
  corp.format = 'startup'
  const triple = Object.values(cards).find(
    (c) => c.formats.includes('startup') && c.points === 3 && c.id !== 'send_a_message',
  )!
  corp.cards[triple.id] = 3
  assert.match(validate(corp).join(), /Startup allows at most four/)
})
