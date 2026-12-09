import test from 'node:test'
import assert from 'node:assert/strict'
import {
  readBindings, rebind, serverShortcut, shortcutDefaults, shortcutForKey, shortcutKey,
} from '../../ui/table/shortcuts.ts'

test('Table shortcuts follow the typed character and leave browser and navigation keys alone', () => {
  const plain = { key: 'd', ctrlKey: false, metaKey: false, altKey: false, shiftKey: false }
  assert.equal(shortcutKey(plain), 'D')
  assert.equal(shortcutKey({ ...plain, key: 'D' }), 'D')
  assert.equal(shortcutKey({ ...plain, key: 'D', shiftKey: true }), 'Shift+D')
  for (const key of ['?', '1']) {
    assert.equal(shortcutKey({ ...plain, key }), key)
    assert.equal(shortcutKey({ ...plain, key, shiftKey: true }), key)
  }
  for (const modifier of ['ctrlKey', 'metaKey', 'altKey'])
    assert.equal(shortcutKey({ ...plain, [modifier]: true }), undefined)
  for (const key of ['/', ' ', 'Tab', 'F5', 'Enter', 'Escape', 'ArrowUp', 'Dead'])
    assert.equal(shortcutKey({ ...plain, key }), undefined)
})

test('Saved shortcuts support swaps and clears without ever dispatching ambiguous or reserved keys', () => {
  const edits = { credit: 'D', draw: 'C', pass: 'Shift+P', slot1: '', slot2: '' }
  assert.deepEqual(readBindings(edits), { ...shortcutDefaults, ...edits })
  assert.deepEqual(readBindings({ ...edits, log: 'Ctrl+L', hold: 'Enter', end: false }), { ...shortcutDefaults, ...edits })
  assert.deepEqual(readBindings({ credit: 'D' }), shortcutDefaults)
  assert.deepEqual(readBindings({ credit: 'Shift+F', draw: 'Shift+F' }), shortcutDefaults)
  assert.deepEqual(readBindings(null), shortcutDefaults)
})

test('Server prefixes isolate destination keys and preserve remote numbers across gaps', () => {
  const keys = readBindings({ hq: 'C', slot5: 'Shift+V' })
  assert.equal(shortcutForKey(keys, 'C', false), 'credit')
  assert.equal(shortcutForKey(keys, 'C', true), 'hq')
  assert.equal(shortcutForKey(keys, 'H', true), undefined)
  assert.equal(shortcutForKey(keys, 'N', false), undefined)
  assert.equal(shortcutForKey(keys, 'P', true), undefined)
  assert.equal(shortcutForKey(keys, '', true), undefined)
  for (const server of [true, false]) {
    assert.equal(shortcutForKey(keys, '?', server), 'hints')
    assert.equal(shortcutForKey(keys, 'Shift+V', server), 'slot5')
  }
  assert.deepEqual(['rd', 'archives', 'remote5', 'remote10', 'new'].map(serverShortcut),
    ['rd', 'archives', 'slot5', 'slot10', 'new'])
  for (const id of ['remote0', 'remote11', 'remote02', 'central', 'slot1'])
    assert.equal(serverShortcut(id), undefined)
})

test('Rebinding offers a swap only when both keys stay unambiguous in both scopes', () => {
  // H also denotes HQ inside the server sequence.
  const keys = { ...shortcutDefaults, hold: 'H' }
  assert.deepEqual(rebind(keys, 'hq', 'C'), { bindings: { ...keys, hq: 'C' } })
  assert.deepEqual(rebind(keys, 'hq', ''), { bindings: { ...keys, hq: '' } })
  const swap = { ...keys, hq: 'D', rd: 'H' }
  assert.deepEqual(rebind(keys, 'hq', 'D'), { conflict: 'rd', swap })
  assert.deepEqual(readBindings(swap), swap)
  assert.deepEqual(rebind(keys, 'slot1', 'H'), { conflict: 'hold' })
  assert.deepEqual(rebind(keys, 'hq', '1'), { conflict: 'slot1' })
  assert.deepEqual(rebind(keys, 'hints', 'N'), { conflict: 'new', swap: { ...keys, hints: 'N', new: '?' } })
  assert.deepEqual(readBindings({ ...keys, hq: '1' }), shortcutDefaults)
  assert.deepEqual(readBindings({ ...keys, hints: 'N' }), shortcutDefaults)
})

test('New shortcuts yield to saved keys without displacing swaps or resurrecting cleared bindings', () => {
  const saved = { credit: 'Q', draw: 'Shift+W', log: '', hold: 'H', pass: 'P', end: 'E', jack: 'U', board: 'A', actions: 'B' }
  const keys = readBindings(saved)
  assert.deepEqual(keys, { ...shortcutDefaults, ...saved, prepare: '', approachPass: '', purge: '', removeTag: '' })
  assert.equal(shortcutForKey(keys, 'P', false), 'pass')
  assert.equal(shortcutForKey(keys, 'U', false), 'jack')
  assert.equal(shortcutForKey(keys, 'Q', false), 'credit')
  assert.equal(shortcutForKey(keys, 'Shift+W', false), 'draw')
  assert.deepEqual(readBindings(keys), keys)
})
