import { examples } from './examples.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { labeled, msg } from '../../engine/messages.ts'
import { board, cardMenu } from '../../ui/table/board.ts'
import { commandLabels } from '../../ui/table/commandLabels.ts'
import { upfrontPair } from '../../ui/table/upfrontPair.ts'
import { panelAbilitySources, simpleConfirmation } from '../../ui/table/abilitySources.ts'

const samples = examples('cardMenu')

test('Conduit owns both answers after a successful run', () => {
  const source = { uid: 'sUaCutnJ_P4ii2', id: 'conduit' }
  const v = samples.view('conduit-owns-both-answers-after/runner')
  const sources = panelAbilitySources(v, v.actions)
  assert(simpleConfirmation(v.actions))
  for (const a of v.actions) assert.equal(sources.get(a)?.uid, source.uid)
})

test('A bypass and its decline stay on the same program even when declining skips several copies', () => {
  for (const copies of [1, 2]) {
    const source = { uid: 'sUaCutnJ_P4ii2', id: 'malandragem' }
    const v = samples.view('bypass-and-its-decline-stay/runner', copies - 1)
    const sources = panelAbilitySources(v, v.actions)
    assert.deepEqual(v.actions.map(a => a.mode), copies === 1 ? ['decline', 'spend'] : ['spend', 'skip-encounter'])
    assert(!simpleConfirmation(v.actions))
    for (const a of v.actions) assert.equal(sources.get(a)?.uid, source.uid)
  }
})

test('Planogram commits the chosen count and first effect, even through an optional draw', () => {
  function planogram(index: number) {
    const v = samples.view('planogram-commits-the-chosen-count/corp', index)
    return { v, pair: upfrontPair(v.focus?.id, v.actions.slice().reverse()) }
  }
  assert.equal(planogram(0).pair, undefined)
  const options = [['one', 'gain'], ['one', 'draw'], ['both', 'gain'], ['both', 'draw']] as const
  let interrupt = 0
  for (const [index, [count, first]] of options.entries()) {
    const { v, pair } = planogram(index + 1)
    const row = pair?.choices.find(r => r.one.mode === first)
    assert.ok(row)
    const mode = count === 'one' ? first : first === 'gain' ? 'gain-draw' : 'draw-gain'
    assert.equal(row[count].key, v.actions.find(a => a.mode === mode)?.key)
    const earns = count === 'both' || first === 'gain'
    if (earns) {
      // Zwicky interrupts the gain. The three Planogram cards should
      // already be in HQ only if the Corp chose to draw first.
      const interrupted = samples.view('planogram-commits-the-chosen-count/decline', interrupt++)
      assert.ok(interrupted.actions.some(a => a.pickPurpose === 'draw' && a.answer === false))
      assert.equal(interrupted.corp.hand.length - v.corp.hand.length, first === 'draw' ? 3 : 0)
      assert.equal(interrupted.corp.credits - v.corp.credits, 3)
    }
  }
})

test('Roughneck quotes three clicks and keeps the bad publicity removal optional', () => {
  const source = { uid: '86UT8AlWwvFZes', id: 'roughneck_repair_squad', server: 'remote1' }
  const v = samples.view('roughneck-spends-the-quoted-clicks/corp')
  const chosen = v.servers.flatMap(s => s.root).find(f => f.uid === source.uid)!
  const list = board(v, v.actions, chosen).primary
  assert.equal(list.length, 1)
  const [play] = list
  const { option } = commandLabels(v, list, chosen)(play)
  assert.equal(option?.verb, 'Gain 6₡')
  assert.equal(option?.detail, 'You may remove 1 bad publicity.')
  assert.equal(play.clickCost, undefined)
  assert.equal(option?.cost, '3[click]')
})

test('Basalt quotes the agenda counter and the top card of R&D separately', () => {
  const source = { uid: 'sUaCutnJ_P4ii2', id: 'the_basalt_spire' }
  const v = samples.view('basalt-quotes-both-costs-and/corp')
  const chosen = v.corp.scored.find(f => f.uid === source.uid)!
  const list = board(v, v.actions, chosen).primary
  const [play] = list
  const { option } = commandLabels(v, list, chosen)(play)
  assert.equal(option?.cost, '1 agenda counter + Trash the top card of R&D')
})

test('Working Prototype quotes the payment and return it can resolve, even with no visible resource', () => {
  for (const [index, target] of ['none', 'facedown', 'faceup'].entries()) {
    const source = { uid: '86UT8AlWwvFZes', id: 'working_prototype', server: 'remote1' }
    const v = samples.view('working-prototype-quotes-the-payment/corp', index)
    const chosen = v.servers.flatMap(s => s.root).find(f => f.uid === source.uid)!
    const list = board(v, v.actions, chosen).primary
    const play = list.find(a => a.abilityMode === 'return-resource')!
    const { option } = commandLabels(v, list, chosen)(play)
    assert.ok(option)
    assert.equal(option.detail, target === 'faceup'
      ? 'Put an installed resource on top of the Runner’s stack.' : 'No installed resource to return')
    assert.equal(play.label, ['Spend 1[click] + 5 power counters', option.verb, option.detail].join(' · '))
    const after = samples.view('working-prototype-quotes-the-payment/corp2', index)
    assert.equal(after.phase, 'action')
    assert.equal(option.verb, 'Gain ' + (after.corp.credits - v.corp.credits) + '₡')
    assert.equal(option.cost, '1[click] + 5 power')
    assert.equal(v.corp.clicks - after.corp.clicks, 1)
    assert.equal(after.rig.length, Number(target === 'facedown'))
  }
})

test('A hosted install totals a single quoted price but leaves a choice of prices open', () => {
  for (const [index, several] of [false, true].entries()) {
    const cafe = { uid: 'sUaCutnJ_P4ii2', id: 'paules_cafe' }
    const v = samples.view('hosted-install-totals-single-quoted/runner', index)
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
    assert.ok(!samples.view('hosted-install-totals-single-quoted/corp', index).actions.some(a => a.card === cafe.uid))
    play.terms!.cost = msg('Install')
    const fresh = samples.view('hosted-install-totals-single-quoted/fresh', index).actions.find(a => a.key === play.key)!
    assert.equal(labels(fresh).option?.cost, option.cost)
  }
})

test('Only the one-effect version of a Smart timing question uses the single-choice menu', () => {
  for (const [index, one] of [false, true].entries()) {
    const v = samples.view('only-the-one-effect-version/corp', index)
    assert.equal(v.earlyChoice?.id, 'wall_to_wall')
    assert.equal(cardMenu(v, v.actions), one ? 'effects' : undefined)
    const answer = v.actions.find(a => a.earlyAnswer)!
    const pass = v.actions.find(a => a.kind === 'continue')!
    assert.equal(cardMenu(v, [answer, pass]), undefined)
  }
})
