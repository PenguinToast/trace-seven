import assert from 'node:assert/strict'
import test from 'node:test'
import { library } from '../../lists.ts'
import { copyName, resolveDraft } from '../../ui/deckDraft.ts'

test('Profile updates cannot move a room draft to another side or list or overwrite a divergent edit', () => {
  const d = { ...library['spar-anarch'], format: 'history:standard-elevation:standard_ban_list_25_10' }
  const draft = { key: 'saved', d, base: d }
  const rename = { ...d, name: 'Another name' }
  assert.deepEqual(resolveDraft(draft, rename, true), { deck: rename, dirty: false, conflict: false })
  for (const changed of [{ ...d, format: 'standard' }, { ...library['spar-hb'], format: d.format }]) {
    assert.deepEqual(resolveDraft(draft, changed, true), { deck: d, dirty: true, conflict: true })
    assert.equal(resolveDraft(draft, changed).deck, changed)
  }
  assert.deepEqual(resolveDraft({ ...draft, d: rename }, undefined, true),
    { deck: rename, dirty: true, conflict: true })
})

test('Duplicating a copy suggests an unused name that fits the deck and account limits', () => {
  const original = { ...library['spar-hb'], name: 'a'.repeat(112) + '🌱 Garden' }
  const first = { ...original, name: copyName(original, { original }) }
  const second = { ...original, name: copyName(first, { original, first }) }
  // The first suffix cuts through the emoji. Drop the entire character.
  assert.equal(first.name, 'a'.repeat(112) + ' (copy)')
  assert.equal(second.name, 'a'.repeat(111) + ' (copy 2)')
  const fits = { ...original, name: 'a'.repeat(111) + '🌱 Garden' }
  assert.equal(copyName(fits, { fits }), 'a'.repeat(111) + '🌱 (copy)')
})

test('Copying translates preset names only, preserving user titles and numbering localized copies', () => {
  const deck = library['spar-anarch']
  const t = (key: string) => key === deck.name ? '拆遷隊' : key === 'copy' ? '副本' : key
  const first = { ...deck, name: copyName(deck, library, t, 'spar-anarch') }
  assert.equal(first.name, '拆遷隊 (副本)')
  assert.equal(copyName(first, { first }, t), '拆遷隊 (副本 2)')
  assert.equal(copyName(deck, { custom: deck }, t, 'custom'), deck.name + ' (副本)')
})
