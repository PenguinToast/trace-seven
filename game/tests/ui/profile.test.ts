import test from 'node:test'
import assert from 'node:assert/strict'
import { language } from '../../ui/i18n/translator.ts'
import zhPack from '../../data/languages/zh-Hant.json' with { type: 'json' }
import { library } from '../../lists.ts'
import { editDeckLabel, labelColor, type DeckPreferences } from '../../deckOrganization.ts'
import { fresh } from '../../ui/campaign/save.ts'
import type { Library } from '../../ui/deckPicker.tsx'
import { reconcile } from '../../ui/profile.ts'

const corp = library['spar-hb']
const runner = library['spar-anarch']

test('Returning a card to its pool art preserves independent printing edits from the other device', () => {
  const base = { user: 'player', version: 1, data: { printings: { sure_gamble: '01050' } } }
  const remote = { ...base, version: 2, data: { printings: { sure_gamble: '30030', hedge_fund: '01110' } } }
  const data = { printings: { diesel: '01034' } }
  const merged = reconcile({ base, data }, remote)
  assert.deepEqual(merged.conflicts, [])
  assert.deepEqual(merged.data.printings, { diesel: '01034', hedge_fund: '01110' })
  assert.deepEqual(reconcile({ base, data: {} }, remote).data.printings, remote.data.printings)
})

test('Simultaneous setup choices in different modes merge without changing or blocking the saved decks', () => {
  const current = { current: 'standard' } as const
  const exact = { exact: 'standard' }
  const base = { user: 'player', version: 1, data: { deckChoice: current, skirmishChoice: current } }
  const data = { ...base.data, deckChoice: exact }
  const remote = { ...base, version: 2, data: { ...base.data, custom: { runner }, skirmishChoice: null } }
  const result = reconcile({ base, data }, remote)
  assert.deepEqual(result.conflicts, [])
  assert.deepEqual(result.data.deckChoice, exact)
  assert.equal(result.data.skirmishChoice, null)
  assert.deepEqual(result.data.custom, { runner })
})

test('Deck labels merge by membership while favorite, archive and recent choices sync independently', () => {
  const id = 'c'.repeat(64), custom = { [id]: runner }
  const base = { user: 'player', version: 1, data: { custom,
    deckOrganization: { [id]: { favorite: true, recent: 100, labels: ['Test', 'League'] } } } }
  const data = { custom, deckOrganization: { [id]: { recent: 300, labels: ['League', 'Paris'] } } }
  const remote = { ...base, version: 2, data: { custom,
    deckOrganization: { [id]: { favorite: true, archived: true, recent: 200, labels: ['Test', 'Friends'] } } } }
  const merged = reconcile({ base, data }, remote)
  assert.deepEqual(merged.conflicts, [])
  assert.deepEqual(merged.data.deckOrganization, { [id]: { recent: 300, archived: true, labels: ['Friends', 'Paris'] } })
  assert.deepEqual(reconcile({ base, data: { custom } }, remote).data.deckOrganization, remote.data.deckOrganization)
  const deleted = reconcile({ base, data: { custom: {} } }, remote)
  assert.deepEqual(deleted.conflicts, [])
  assert.deepEqual(deleted.data.deckOrganization, {})
})

test('A global label edit preserves deck preferences, rejects collisions and updates every spelling', () => {
  const id = 'f'.repeat(64)
  const flags = { archived: true, favorite: true, recent: 700 }
  const prefs: DeckPreferences = { deckOrganization: {
    [id]: { ...flags, labels: ['League'] },
    'spar-anarch': { labels: ['ＬＥＡＧＵＥ'] },
    'spar-hb': { labels: ['Test', 'league'] },
  } }
  // Existing labels keep their original colors, including supplementary code points.
  assert.equal(labelColor('League'), 'yellow')
  assert.equal(labelColor('東京 👩‍🚀'), 'pink')
  assert.equal(editDeckLabel(prefs, 'League', 'ＴＥＳＴ', 'pink'), prefs)
  assert.equal(editDeckLabel(prefs, 'missing', 'New', 'pink'), prefs)
  const upper = editDeckLabel(prefs, 'league', 'LEAGUE', 'blue')
  assert.ok(Object.values(upper.deckOrganization!).every(m => m.labels?.includes('LEAGUE')))
  assert.equal(labelColor('Ｌｅａｇｕｅ', upper.deckLabelColors), 'blue')
  const renamed = editDeckLabel(upper, 'League', 'Friends', 'pink')
  assert.deepEqual(renamed.deckLabelColors, { ':friends': 'pink' })
  assert.deepEqual(renamed.deckOrganization?.[id], { ...flags, labels: ['Friends'] })
  assert.deepEqual(renamed.deckOrganization?.['spar-hb'].labels, ['Test', 'Friends'])
  const reset = editDeckLabel(renamed, 'Friends', 'Friends', labelColor('Friends'))
  assert.deepEqual(reset.deckLabelColors, {})
  assert.deepEqual(editDeckLabel(renamed, 'Friends', null, 'pink'), {
    deckOrganization: { [id]: flags, 'spar-hb': { labels: ['Test'] } }, deckLabelColors: {},
  })
})

test('Label colors sync independently, including explicit resets and removal of the final membership', () => {
  const org = { 'spar-anarch': { labels: ['League', 'Test', 'Friends'] } }
  const original: DeckPreferences = {
    deckOrganization: org, deckLabelColors: { ':league': 'purple', ':test': 'mint' },
  }
  const base = { user: 'player', version: 1, data: original }
  const data = editDeckLabel(original, 'League', 'League', 'yellow')
  const updated = editDeckLabel(editDeckLabel(original, 'Test', null, 'mint'), 'Friends', 'Friends', 'orange')
  const remote = { ...base, version: 2, data: updated }
  const merged = reconcile({ base, data }, remote)
  assert.deepEqual(merged.conflicts, [])
  assert.deepEqual(merged.data.deckOrganization, updated.deckOrganization)
  assert.deepEqual(merged.data.deckLabelColors, { ':friends': 'orange' })
  assert.deepEqual(reconcile({ base, data: {} }, remote).data.deckLabelColors, updated.deckLabelColors)
})

test('Profile sync combines deck deletions, new decks and campaign progress across devices', () => {
  const campaign = fresh()
  const base = { user: 'player', version: 1, data: { custom: { corp, runner, old: corp }, campaign } }
  const data = { custom: { runner, copy: runner }, campaign }
  const next = { ...campaign, line: 3 }
  const remote = { ...base, version: 2, data: { custom: { corp, new: corp }, campaign: next } }
  const result = reconcile({ base, data }, remote)
  assert.deepEqual(result.conflicts, [])
  assert.deepEqual(result.data, { custom: { copy: runner, new: corp }, campaign: next })
})

test('Changing decks in one tab preserves a replay sharing opt-out in another', () => {
  const base = { user: 'player', version: 1, data: {} }
  const decks = { custom: { runner } }
  const privacy = { autoShareReplay: false }
  for (const [here, there] of [[decks, privacy], [privacy, decks]]) {
    const result = reconcile({ base, data: here }, { ...base, version: 2, data: there })
    assert.deepEqual(result.conflicts, [])
    assert.equal(result.data.autoShareReplay, false)
    assert.deepEqual(result.data.custom, decks.custom)
  }
})

test('Deleting a deck while another device edits it requires a choice in either direction', () => {
  const base = { user: 'player', version: 1, data: { custom: { corp } } }
  const edited: Library = { corp: { ...corp, name: 'North Tower' } }
  const deleted: Library = {}
  for (const deletedHere of [true, false]) {
    const data = { custom: deletedHere ? deleted : edited }
    const remote = { ...base, version: 2, data: { custom: { runner, ...(deletedHere ? edited : deleted) } } }
    const keepRemote = reconcile({ base, data }, remote)
    const keepLocal = reconcile({ base, data }, remote, true)
    assert.equal(keepRemote.conflicts.length, 1)
    assert.equal(keepRemote.conflicts[0][deletedHere ? 'local' : 'remote'], 'Deleted · ' + corp.name)
    assert.match(keepRemote.conflicts[0][deletedHere ? 'remote' : 'local'], /North Tower/)
    assert.deepEqual(keepRemote.data.custom, remote.data.custom)
    assert.deepEqual(keepLocal.data.custom, { ...data.custom, runner })
  }
})

test('Conflict summaries localize the saved cards and story without changing deck names or save data', () => {
  const zh = language('zh-Hant', zhPack)
  const campaign = fresh()
  const base = { user: 'player', version: 1, data: { custom: { corp }, campaign } }
  const edited = { ...corp, name: 'Opening · Hedge Fund' }
  const data = { custom: { corp: edited }, campaign: { ...campaign, line: 2 } }
  const remote = { ...base, version: 2, data: { custom: {}, campaign: { ...campaign, line: 5 } } }
  const result = reconcile({ base, data }, remote, true, zh)
  assert.equal(result.conflicts[0].local, [edited.name, zh.name('Haas-Bioroid: Precision Design'), '標準賽制', '制高點', '26.08'].join(' · '))
  assert.equal(result.conflicts[0].remote, zh.t('Deleted') + ' · ' + corp.name)
  assert.equal(result.conflicts[1].local, '第1章 · 開場 · 第3句臺詞')
  assert.equal(result.conflicts[1].remote, '第1章 · 開場 · 第6句臺詞')
  assert.deepEqual(result.data, data)
})

test('Card back conflicts can be resolved without losing either device’s other edits', () => {
  const base = { user: 'player', version: 1, data: { cardBack: 'Trace' as const } }
  const data = { custom: { runner }, cardBack: 'Classic' as const }
  const campaign = fresh()
  const remote = { ...base, version: 2, data: { campaign, cardBack: 'Orbit' as const } }
  const result = reconcile({ base, data }, remote)
  assert.deepEqual(result.conflicts, [{ local: 'Card back · Classic', remote: 'Card back · Orbit' }])
  assert.deepEqual(result.data, { ...data, campaign, cardBack: 'Orbit' })
  assert.deepEqual(reconcile({ base, data }, remote, true).data, { ...data, campaign })
  const pending = reconcile({ base, data: { custom: { runner } } }, remote)
  assert.deepEqual(pending.conflicts, [])
  assert.deepEqual(pending.data, result.data)
})

test('Style ownership and independent printing edits survive either choice of a conflicting save', () => {
  const a = 'overdrive_switchboard', b = 'overdrive_probe', c = 'overdrive_index'
  const base = { user: 'player', version: 1, data: {
    cardStyles: { unlocked: [a], equipped: [a] }, cardBack: 'Trace' as const,
  } }
  const data = { cardStyles: { unlocked: [a, b], equipped: [b] }, cardBack: 'Classic' as const }
  const remote = { ...base, version: 2, data: {
    cardStyles: { unlocked: [a, c], equipped: [a, c] }, cardBack: 'Orbit' as const,
  } }
  for (const keepLocal of [false, true]) {
    const result = reconcile({ base, data }, remote, keepLocal)
    assert.equal(result.conflicts.length, 1)
    assert.equal(result.data.cardBack, keepLocal ? 'Classic' : 'Orbit')
    assert.deepEqual(new Set(result.data.cardStyles!.unlocked), new Set([a, b, c]))
    assert.deepEqual(new Set(result.data.cardStyles!.equipped), new Set([b, c]))
  }
  // A previously opened tab saves a deck with no knowledge of styles.
  const earlier = reconcile({ base, data: { custom: { runner } } }, remote)
  assert.deepEqual(earlier.data.cardStyles, remote.data.cardStyles)
})

test('Profile artwork merges per choice, including edits from tabs that predate personalization', () => {
  const base = { user: 'player', version: 1, data: { portrait: 'Koi', playmat: 'Plain' as const } }
  const remote = { ...base, version: 2, data: { ...base.data, portrait: 'Orbit', banner: 'Dawn' as const } }
  const result = reconcile({ base, data: { playmat: 'Default' } }, remote)
  assert.deepEqual(result.conflicts, [])
  assert.equal(result.data.portrait, 'Orbit')
  assert.equal(result.data.banner, 'Dawn')
  assert.equal(result.data.playmat, 'Default')
  const conflict = reconcile({ base, data: { portrait: 'Vault' } }, remote, true)
  assert.equal(conflict.conflicts.length, 1)
  assert.equal(conflict.data.portrait, 'Vault')
  assert.equal(conflict.data.banner, 'Dawn')
})

test('Animation sync keeps independent edits and distinguishes a reset from an older client', () => {
  const base = { user: 'player', version: 1, data: { cardAnimations: { sure_gamble: 'Chip toss' } } } as const
  const remote = { ...base, version: 2, data: { cardAnimations: {
    sure_gamble: 'Chip toss', hedge_fund: 'Vault lock',
  } } } as const
  const reset = { base, data: { cardAnimations: {} } }
  const result = reconcile(reset, remote)
  assert.deepEqual(result.conflicts, [])
  assert.deepEqual(result.data.cardAnimations, { hedge_fund: 'Vault lock' })
  assert.deepEqual(reconcile({ base, data: {} }, remote).data.cardAnimations, remote.data.cardAnimations)

  const other = { ...remote, data: { cardAnimations: { ...remote.data.cardAnimations, sure_gamble: 'High cards' } } } as const
  const conflict = reconcile(reset, other, true)
  assert.deepEqual(conflict.conflicts, [{ local: 'Sure Gamble · Standard reveal', remote: 'Sure Gamble · High cards' }])
  assert.deepEqual(conflict.data.cardAnimations, { hedge_fund: 'Vault lock' })
  assert.deepEqual(reconcile(reset, other).data.cardAnimations, other.data.cardAnimations)
})
