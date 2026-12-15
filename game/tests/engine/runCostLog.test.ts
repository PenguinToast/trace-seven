import assert from 'node:assert/strict'
import test from 'node:test'
import { cardMention, cardName, english } from '../../engine/messages.ts'
import { basics } from '../../engine/actions.ts'
import { fixture } from '../rulings/corpRulingsHelpers.ts'
import { add, next, play, put, rez } from '../rulings/rigCases.ts'

function position() {
  const g = fixture(true)
  g.active = 'runner'
  g.runner.clicks = 4
  g.runner.hand = []
  g.corp.hand = []
  return g
}

test('Stacked click tolls have one receipt, and a declined run pays neither toll', () => {
  const g = position()
  const cold = rez(g, 'cold_site_server')
  cold.counters.power = 1
  rez(g, 'cold_site_server').counters.power = 2
  rez(g, 'cold_site_server', 'rd').counters.power = 4
  const run = basics(g, 'runner', []).find(o => o.kind === 'run' && o.server === 'hq')!
  const extra = run.costExplanation!
  assert.deepEqual(cardMention(extra, cold.card), cardName(cold))
  assert.match(english(extra), /3\[click\] \+ 3₡/)
  const event = add(g, 'overclock')
  play(g.play(event), d => {
    if (d.options[0].pickPurpose === 'run') {
      const i = d.options.findIndex(o => o.mode === 'hq')
      assert.deepEqual(d.options[i].costExplanation, extra)
      return i
    }
    assert.deepEqual(cardMention(d.promptMessage, cold.card), cardName(cold))
    return d.options.findIndex(o => o.answer === false)
  })
  const decline = 'Runner declines to pay 3 credits and 3 clicks to run HQ · Cold Site Server'
  const receipt = g.project('runner').logMessages?.find(e => e.raw === decline)
  assert.deepEqual(cardMention(receipt?.message, cold.card), cardName(cold))
  assert.equal(g.flags.runs, undefined)
  play(g.makeRun('hq'))
  for (const seat of ['corp', 'runner', 'spectator'] as const) {
    const { log } = g.project(seat)
    assert.deepEqual(log.filter(line => line.includes(' · Cold Site Server')), [
      ...(seat === 'runner' ? [decline] : []),
      'runner pays 3 credits to run · Cold Site Server',
      'runner spends 3 clicks · Cold Site Server',
    ])
    assert.equal(log.some(line => line.includes('declines to pay')), seat === 'runner')
  }
})

test('Manegarm names the actual stop or the interrupted effect, never both', () => {
  for (const prevent of [true, false]) {
    const g = position()
    rez(g, 'manegarm_skunkworks', 'rd')
    const charm = put(g, 'lucky_charm')
    g.flags['success:hq'] = 1
    play(g.makeRun('rd'), d => d.focus === charm ? d.options.findIndex(o => o.answer === prevent) : next(d))
    assert.equal(!!g.flags['success:rd'], prevent)
    const { log } = g.project('spectator')
    assert.equal(log.includes('Manegarm Skunkworks ends the run'), !prevent)
    assert.equal(log.includes('Lucky Charm · Prevented Manegarm Skunkworks from ending the run'), prevent)
  }
})

test('Anoetic Void keeps its HQ costs facedown and preserves both trash animations', () => {
  const g = position()
  rez(g, 'anoetic_void')
  add(g, 'urtica_cipher')
  add(g, 'offworld_office')
  play(g.makeRun('hq'), d => d.options.some(o => o.answer) ? d.options.findIndex(o => o.answer) : next(d))
  for (const seat of ['runner', 'spectator'] as const) {
    const { log, events, logMessages } = g.project(seat)
    assert.equal(log.filter(line => line === 'Trashed a facedown card · From HQ · Anoetic Void').length, 2)
    assert.doesNotMatch(JSON.stringify(logMessages), /Urtica Cipher|Offworld Office|urtica_cipher|offworld_office/)
    assert.equal(log.at(-1), 'Anoetic Void ends the run')
    assert.ok(!log.some(line => /Urtica Cipher|Offworld Office/.test(line)))
    const trash = events!.filter(e => e.kind === 'trash')
    assert.equal(trash.length, 2)
    assert.ok(trash.every(e => !e.id && !e.uid))
  }
})

test('Daniela charges exactly once for a steal, an access tool or a trash outside access', () => {
  for (const action of ['steal', 'tool', 'outside']) {
    const g = position()
    const tax = rez(g, 'daniela_jorge_inacio', 'rd')
    if (action === 'tool') {
      put(g, 'carnivore')
      add(g, 'sure_gamble')
      add(g, 'sure_gamble')
    }
    const hidden = [add(g, 'carmen'), add(g, 'cleaver')]
    g.random = () => 0
    if (action === 'outside') play(g.trashMany([tax], 'runner'))
    else if (action === 'steal') play(g.access(add(g, 'offworld_office', 'deck')))
    else play(g.access(tax), d => d.phase === 'access' ? d.options.findIndex(o => o.accessSource === 'carnivore') : next(d))
    assert.deepEqual(g.runner.deck.slice(-2), hidden.reverse())
    const { log } = g.project('spectator')
    assert.deepEqual(log.filter(line => line.includes('bottom of the stack')), [
      'Runner puts 2 random cards from grip on the bottom of the stack · Daniela Jorge Inácio',
    ])
    assert.ok(!log.some(line => /Carmen|Cleaver/.test(line)))
    if (action === 'tool') assert.equal(log.filter(line => line === 'Trashed Sure Gamble · From grip · Carnivore').length, 2)
  }
})

test('Lampades always spends a power counter, even if the accessed card costs zero', () => {
  for (const id of ['cerebral_overwriter', 'regolith_mining_license']) {
    const g = position()
    const lamp = put(g, 'lampades')
    put(g, 'penumbral_toolkit')
    const card = add(g, id, 'deck')
    play(g.makeRun('rd'), d => d.phase === 'access' ? d.options.findIndex(o => o.accessSource === lamp.id) : next(d))
    assert.equal(card.zone, 'discard')
    assert.equal(lamp.counters.power, 2)
    const credits = card.card.cost ? ' and 2 stealth credits' : ''
    const { log } = g.project('spectator')
    assert.deepEqual(log.filter(line => line.includes(' · Lampades')), [
      'Runner spends 1 power counter' + credits + ' · Lampades',
      'Trashed ' + card.card.title + ' · Lampades',
    ])
  }
})

test('Unaffordable and declined steals record different reasons without giving away R&D', () => {
  for (const credits of [4, 5]) {
    const g = position()
    g.runner.credits = credits
    const agenda = add(g, 'bellona', 'deck')
    play(g.access(agenda), d => d.options.findIndex(o => o.access === 'leave'))
    assert.equal(g.runner.credits, credits)
    assert.equal(agenda.zone, 'deck')
    const reason = credits === 4 ? /Bellona.*Can’t steal.*5₡/ : /declines to pay to steal Bellona/
    assert.ok(g.project('runner').log.some(line => reason.test(line)))
    for (const seat of ['corp', 'spectator'] as const)
      assert.ok(!g.project(seat).log.some(line => /Bellona|steal/.test(line)))
  }
})
