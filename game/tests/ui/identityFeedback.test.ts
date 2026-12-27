import { examples } from './examples.ts'
import { cards } from '../../catalog.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { boardEvents } from '../../logEvents.ts'
import type { View } from '../../types.ts'
import traditional from '../../data/languages/zh-Hant.json' with { type: 'json' }
import { language } from '../../ui/i18n/translator.ts'
import { statusChange, summarizeChanges } from '../../ui/table/changeSummary.ts'
import { identityCues } from '../../ui/table/identityFeedback.ts'

const samples = examples('identityFeedback')
const built = 'weyland_consortium_built_to_last'
const precision = 'haas_bioroid_precision_design'
const vic = 'virtual_intelligence_p_i_you_can_call_me_vic'

function cues(before: View, after: View) {
  return identityCues(before, after, boardEvents(before, after), summarizeChanges(before, after).rows, language('en'))
}

test('Only an actual Built to Last payout links the identity to the pool, even on a facedown advance', () => {
  const before = samples.frame('only-actual-built-last-payout/before')
  const first = samples.frame('only-actual-built-last-payout/first')
  const second = samples.frame('only-actual-built-last-payout/second')
  for (const seat of ['corp', 'runner', 'spectator'] as const) {
    const result = cues(before[seat]!, first[seat]!)
    assert.deepEqual(result, [{
      side: 'corp', id: built, name: 'Built to Last',
      landings: [{ side: 'corp', zone: 'credits', label: '+2₡' }],
    }])
    assert.deepEqual(cues(first[seat]!, second[seat]!), [])
    const copy = { ...first[seat]!, resources: first[seat]!.resources!.map(({ identity, ...rest }) => rest) }
    assert.deepEqual(cues(before[seat]!, copy), [], 'An old label alone is not attribution')
  }
})

test('Vic identifies the actual draw and tag removal without relabeling the cost as an effect', () => {
  const zh = language('zh-Hant', traditional)
  for (const tags of [0, 1]) {
    const id = { uid: 'sUaCutnJ_P4ii2', id: 'virtual_intelligence_p_i_you_can_call_me_vic' }
    const before = samples.frame('vic-identifies-the-actual-draw/before', tags)
    const after = samples.frame('vic-identifies-the-actual-draw/after', tags)
    for (const side of ['corp', 'runner'] as const) {
      const [cue] = cues(before[side], after[side])
      assert.equal(cue.id, vic)
      assert.ok(after[side].log.includes('Runner draws 1 card · ' + cards[id.id].title))
      assert.deepEqual(cue.landings.map(v => v.label), tags ? ['−1 tag', 'Draw 1'] : ['Draw 1'])
      assert.equal(after[side].resources!.find(d => d.reason === 'paid')?.amount, -1)
      const a = before[side], b = after[side]
      const [localized] = identityCues(a, b, boardEvents(a, b), summarizeChanges(a, b).rows, zh)
      assert.deepEqual(localized.landings.map(v => v.label), tags ? ['−1枚鎖定標記', '抽1張牌'] : ['抽1張牌'])
      assert.equal(statusChange(a, b, 'tags', zh.translate)?.label, tags ? '已清除最後一枚鎖定標記' : undefined)
    }
  }
})

test('Precision Design logs only an accepted return and uses the Archives visibility at that moment', () => {
  const zh = language('zh-Hant', traditional)
  for (const [index, choice] of ['faceup', 'facedown', 'decline'].entries()) {
    const take = choice !== 'decline'
    const id = { uid: 'sUaCutnJ_P4ii2', id: 'haas_bioroid_precision_design' }
    const archive = { uid: '-zgnpsCwyWYB3F', id: 'hedge_fund' }
    const old = archive.uid
    const waiting = samples.frame('precision-design-logs-only-accepted/waiting', index)
    const a = samples.view('precision-design-logs-only-accepted/corp', index).actions.find(a => take ? a.card === old : a.mode === 'decline')!
    assert.ok(a)
    const done = samples.frame('precision-design-logs-only-accepted/done', index)
    const newHandle = done.corp.corp.hand.at(-1)?.uid
    if (take) assert.notEqual(newHandle, old)
    for (const seat of ['corp', 'runner', 'spectator', 'omni'] as const) {
      const events = boardEvents(waiting[seat]!, done[seat]!)
      const after = cues(waiting[seat]!, done[seat]!)
      const returns = done[seat]!.logMessages!.filter(line => line.raw.includes(cards[id.id].title))
      assert.equal(returns.length, Number(take))
      if (!take) {
        assert.deepEqual(after, [])
        assert.ok(!events.some(e => e.kind === 'recover'))
        continue
      }
      const ownerView = seat === 'corp' || seat === 'omni'
      const visible = ownerView || choice === 'faceup'
      assert.equal(returns[0].raw, cards[id.id].title + ' · Returned ' +
        (visible ? cards[archive.id].title : 'a facedown card') + ' from Archives to HQ')
      assert.equal(zh.translate(returns[0].message), '哈斯生化: 精密設計 · 將' +
        (visible ? '對沖基金' : '一張面朝下的牌') + '從檔案庫移回總部')
      const event = events.find(e => e.kind === 'recover')!
      const { at, offset, action, ...data } = event
      assert.equal(at, waiting[seat]!.logCount! + 1)
      assert.ok(action?.kind === 'ability' && action.id === precision && action.uid === id.uid)
      assert.deepEqual(returns[0].action, action)
      assert.deepEqual(data, { kind: 'recover', side: 'corp', source: precision,
        cause: { kind: 'card', id: precision, uid: id.uid }, ...(ownerView && { handUid: newHandle }) })
      assert.deepEqual(after[0].landings, [{ side: 'corp', zone: 'hand', label: 'Archives → HQ' }])
      const rows = summarizeChanges(waiting[seat]!, done[seat]!).rows
      assert.equal(rows.filter(r => r.label.includes('HQ')).length, 1)
      assert.ok(!JSON.stringify(after).includes(old))
      assert.ok(!JSON.stringify(after).includes(newHandle!))
    }
  }
})

test('Editorial Division follows the selected card to HQ without linking a private slot or repeating the shuffle', () => {
  for (const search of [true, false]) {
    const id = { uid: 'sUaCutnJ_P4ii2', id: 'editorial_division_ad_nihilum' }
    const before = samples.frame('editorial-division-follows-the-selected/before')
    const after = samples.frame('editorial-division-follows-the-selected/after', search ? 0 : 1)
    for (const seat of ['corp', 'runner', 'spectator'] as const) {
      const result = cues(before[seat]!, after[seat]!)
      assert.deepEqual(result.map(c => [c.id, c.landings]), search ? [
        [id.id, [{ side: 'corp', zone: 'hand', label: 'R&D → HQ' }]],
      ] : [])
    }
  }
})

test('Esa’s sabotage still points to Archives after the draw and Corp decision', () => {
  const id = { uid: 'sUaCutnJ_P4ii2', id: 'esa_afontov_eco_insurrectionist' }
  const initial = samples.frame('esa-sabotage-still-points-archives/waiting')
  const done = samples.frame('esa-sabotage-still-points-archives/done')
  for (const seat of ['corp', 'runner', 'spectator'] as const) {
    const before = initial[seat], after = done[seat]
    // The Runner has drawn already. Only the Corp's sabotage answer is new.
    const waiting = { ...before, runner: after.runner, events: after.events!.slice(0, -1),
      eventCount: after.eventCount! - 1, log: after.log.slice(0, -1),
      logMessages: after.logMessages!.slice(0, -1), logCount: after.logCount! - 1 }
    const result = cues(waiting, after)
    assert.deepEqual(result.map(c => [c.id, c.landings]), [
      [id.id, [{ side: 'corp', zone: 'discard', label: 'Sabotage 2' }]],
    ])
  }
})

test('Flipping Earth Station marks its portrait. A run tax only links to the Corp when it alone imposed the fee', () => {
  const id = { uid: 'sUaCutnJ_P4ii2', id: 'earth_station_sea_headquarters' }
  const before = samples.view('flipping-earth-station-marks-its/before')
  const flipped = samples.view('flipping-earth-station-marks-its/flipped')
  assert.deepEqual(cues(before, flipped).map(c => [c.id, c.landings]), [[id.id, []]])
  const result = cues(flipped, samples.view('flipping-earth-station-marks-its/result'))[0]
  assert.equal(result.side, 'corp')
  assert.deepEqual(result.landings, [{ side: 'runner', zone: 'credits', label: '−6₡' }])
})

test('A nested install keeps the identity as its public source and leaves a new facedown slot anonymous', () => {
  const id = { uid: 'sUaCutnJ_P4ii2', id: 'poetri_luxury_brands_all_the_rage' }
  const before = samples.view('nested-install-keeps-the-identity/before')
  const after = samples.view('nested-install-keeps-the-identity/after')
  const event = boardEvents(before, after).find(e => e.kind === 'install')!
  assert.equal(event.id, undefined)
  assert.equal(event.source, id.id)
  const slot = after.servers.flatMap(s => s.root).find(c => c.uid === event.uid)!
  assert.equal(slot.id, undefined)
  assert.deepEqual(cues(before, after)[0].landings, [
    { side: 'corp', zone: 'card', slot: slot.uid, label: 'Install' },
  ])
  const old = after
  assert.deepEqual(cues(old, samples.view('nested-install-keeps-the-identity/runner')), [])
})
