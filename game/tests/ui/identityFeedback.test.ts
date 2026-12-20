import test from 'node:test'
import assert from 'node:assert/strict'
import { boardEvents } from '../../logEvents.ts'
import type { View } from '../../types.ts'
import { add, agenda, exercise, fixture, identity, install, pass, pick, start, step } from '../rulings/corpRulingsHelpers.ts'
import traditional from '../../data/languages/zh-Hant.json' with { type: 'json' }
import { language } from '../../ui/i18n/translator.ts'
import { statusChange, summarizeChanges } from '../../ui/table/changeSummary.ts'
import { identityCues } from '../../ui/table/identityFeedback.ts'

const built = 'weyland_consortium_built_to_last'
const precision = 'haas_bioroid_precision_design'
const vic = 'virtual_intelligence_p_i_you_can_call_me_vic'

function cues(before: View, after: View) {
  return identityCues(before, after, boardEvents(before, after), summarizeChanges(before, after).rows, language('en'))
}

test('Only an actual Built to Last payout links the identity to the pool, even on a facedown advance', () => {
  const g = fixture(true)
  identity(g, built)
  const card = install(g, 'offworld_office', 'new')
  start(g)
  const before = g.frame()
  step(g, 'advance', card)
  const first = g.frame()
  step(g, 'advance', card)
  const second = g.frame()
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
    const g = fixture()
    const id = identity(g, vic)
    g.active = 'runner'
    g.runner.tags = tags
    start(g)
    const before = g.frame()
    step(g, 'ability', id)
    const after = g.frame()
    for (const side of ['corp', 'runner'] as const) {
      const [cue] = cues(before[side], after[side])
      assert.equal(cue.id, vic)
      assert.ok(after[side].log.includes('runner draws 1 card · ' + id.card.title))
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
  for (const choice of ['faceup', 'facedown', 'decline']) {
    const take = choice !== 'decline'
    const g = fixture(true)
    const id = identity(g, precision)
    const project = agenda(g, 'project_ingatan')
    const archive = add(g, 'hedge_fund', 'discard')
    archive.faceup = choice === 'faceup'
    const old = archive.uid
    start(g)
    step(g, 'score', project)
    const waiting = g.frame()
    const a = g.project('corp').actions.find(a => take ? a.card === old : a.mode === 'decline')!
    g.apply('corp', a.key)
    const done = g.frame()
    for (const seat of ['corp', 'runner', 'spectator', 'omni'] as const) {
      const events = boardEvents(waiting[seat]!, done[seat]!)
      const after = cues(waiting[seat]!, done[seat]!)
      const returns = done[seat]!.logMessages!.filter(line => line.raw.includes(id.card.title))
      assert.equal(returns.length, Number(take))
      if (!take) {
        assert.deepEqual(after, [])
        assert.ok(!events.some(e => e.kind === 'recover'))
        continue
      }
      const ownerView = seat === 'corp' || seat === 'omni'
      const visible = ownerView || choice === 'faceup'
      assert.equal(returns[0].raw, id.card.title + ' · Returned ' +
        (visible ? archive.card.title : 'a facedown card') + ' from Archives to HQ')
      assert.equal(zh.translate(returns[0].message), '哈斯生化: 精密設計 · 將' +
        (visible ? '對沖基金' : '一張面朝下的牌') + '從檔案庫移回總部')
      const event = events.find(e => e.kind === 'recover')!
      const { at, offset, action, ...data } = event
      assert.equal(at, waiting[seat]!.logCount! + 1)
      assert.ok(action?.kind === 'ability' && action.id === precision && action.uid === id.uid)
      assert.deepEqual(returns[0].action, action)
      assert.deepEqual(data, { kind: 'recover', side: 'corp', source: precision,
        cause: { kind: 'card', id: precision, uid: id.uid }, ...(ownerView && { handUid: archive.uid }) })
      assert.deepEqual(after[0].landings, [{ side: 'corp', zone: 'hand', label: 'Archives → HQ' }])
      const rows = summarizeChanges(waiting[seat]!, done[seat]!).rows
      assert.equal(rows.filter(r => r.label.includes('HQ')).length, 1)
      assert.ok(!JSON.stringify(after).includes(old))
      assert.ok(!JSON.stringify(after).includes(archive.uid))
    }
  }
})

test('Editorial Division follows the selected card to HQ without linking a private slot or repeating the shuffle', () => {
  for (const search of [true, false]) {
    const g = fixture(true)
    const id = identity(g, 'editorial_division_ad_nihilum')
    const op = add(g, 'public_trail', 'deck')
    const before = g.frame()
    exercise(g.badPublicity(1), d => search ? pick(d, 'Yes', op) : pass(d))
    const after = g.frame()
    for (const seat of ['corp', 'runner', 'spectator'] as const) {
      const result = cues(before[seat]!, after[seat]!)
      assert.deepEqual(result.map(c => [c.id, c.landings]), search ? [
        [id.id, [{ side: 'corp', zone: 'hand', label: 'R&D → HQ' }]],
      ] : [])
    }
  }
})

test('Esa’s sabotage still points to Archives after the draw and Corp decision', () => {
  const g = fixture(true)
  const id = identity(g, 'esa_afontov_eco_insurrectionist')
  g.flags.coreDamage = 1
  let waiting = g.frame()
  exercise(g.emit('damage'), d => {
    if (d.side === 'runner') return pick(d, 'Yes')
    waiting = g.frame()
    return pass(d)
  })
  const done = g.frame()
  for (const seat of ['corp', 'runner', 'spectator'] as const) {
    const result = cues(waiting[seat]!, done[seat]!)
    assert.deepEqual(result.map(c => [c.id, c.landings]), [
      [id.id, [{ side: 'corp', zone: 'discard', label: 'Sabotage 2' }]],
    ])
  }
})

test('Flipping Earth Station marks its portrait. A run tax only links to the Corp when it alone imposed the fee', () => {
  const g = fixture()
  const id = identity(g, 'earth_station_sea_headquarters')
  const server = install(g, 'nico_campaign', 'new').server!
  start(g)
  const before = g.project('runner')
  step(g, 'ability', id)
  const flipped = g.project('runner')
  assert.deepEqual(cues(before, flipped).map(c => [c.id, c.landings]), [[id.id, []]])
  g.runner.credits = 12
  exercise(g.makeRun(server))
  const result = cues(flipped, g.project('runner'))[0]
  assert.equal(result.side, 'corp')
  assert.deepEqual(result.landings, [{ side: 'runner', zone: 'credits', label: '−6₡' }])
})

test('A nested install keeps the identity as its public source and leaves a new facedown slot anonymous', () => {
  const g = fixture(true)
  const id = identity(g, 'poetri_luxury_brands_all_the_rage')
  const card = add(g, 'nico_campaign')
  const before = g.project('runner')
  exercise(g.controlled('corp', () => g.install(card, 'new'), id))
  const after = g.project('runner')
  const event = boardEvents(before, after).find(e => e.kind === 'install')!
  assert.equal(event.id, undefined)
  assert.equal(event.source, id.id)
  assert.deepEqual(cues(before, after)[0].landings, [
    { side: 'corp', zone: 'card', slot: card.uid, label: 'Install' },
  ])
  const old = after
  exercise(g.install(add(g, 'spin_doctor'), 'new'))
  assert.deepEqual(cues(old, g.project('runner')), [])
})
