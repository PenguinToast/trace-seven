import { labeled, msg } from '../../engine/messages.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { Match } from '../../engine.ts'
import { fixture, install } from '../rulings/corpRulingsHelpers.ts'
import { createRun } from '../../engine/state.ts'
import { responseKey } from '../../engine/priority.ts'

test('schema 4 mulligans and automatic start windows still reach their original positions', () => {
  // Fixed deck lists and semantic inputs. If this breaks, check compatibility
  // with persisted steps before changing the digest format or this fixture.
  const g = new Match('schema-3-sample', {
    name: 'Pinned', side: 'corp', identity: 'haas_bioroid_precision_design',
    cards: { hedge_fund: 6, palisade: 6 }, format: 'open',
  }, {
    name: 'Pinned', side: 'runner', identity: 'barry_baz_wong_tri_maf_veteran',
    cards: { sure_gamble: 6, cleaver: 6 }, format: 'open',
  })
  assert.equal(g.recoveryDigest(), '2:c88f89ce0f319de5ef6cc01365fe75cdb4fc956058dec02f1d527c73d1d34dba')
  g.resume('corp', {
    choice: '["corp","mulligan",null,null,"mulligan",null,null,null,null,null,null]', route: [],
  })
  assert.equal(g.recoveryDigest(), '2:89c0d5148216780b5ae78e97b832ac73d43c95ff53ea427a13038d05184bdddf')
  g.resume('runner', {
    choice: '["runner","mulligan",null,null,"keep",null,null,null,null,null,null]',
    route: [['corp/start-window', false], ['runner/start-window', false], ['reset/corp', false], ['split/corp', false]],
  })
  assert.equal(g.recoveryDigest(), '2:955524f76d6316a71c74ade93c288662e46bf74981d9c03a85356514eae2a99f')
})

test('fresh rule state participates by default, even under names used for display in a seat view', () => {
  const g = fixture()
  const initial = g.recoveryDigest()
  const next = Object.assign(g, { extraWindow: { flags: { label: 1 } } })
  assert.notEqual(next.recoveryDigest(), initial)
  const pending = next.recoveryDigest()
  next.extraWindow.flags.label++
  assert.notEqual(next.recoveryDigest(), pending)
  const changed = g.recoveryDigest()
  g.uid()
  assert.notEqual(g.recoveryDigest(), changed)
})

test('recovery distinguishes a reinstalled card from the last ice encountered and respects hidden deck order', () => {
  const g = fixture()
  const ice = install(g, 'palisade', 'hq')
  g.run = createRun('hq', { lastEncountered: ice.marks })
  const encountered = g.recoveryDigest()
  ice.marks = { ...ice.marks }
  assert.notEqual(g.recoveryDigest(), encountered)
  const reinstalled = g.recoveryDigest()
  g.corp.deck.reverse()
  assert.notEqual(g.recoveryDigest(), reinstalled)
})

test('a remembered priority pass follows ability targets and ignores rewording and menu order', () => {
  const g = fixture()
  const pass = (label: string, target: string, reverse = false) => {
    const options = [
      { kind: 'ability', card: 'ability-source', target, ...labeled(msg(label)) },
      { kind: 'ability', card: 'other-source', ...labeled(msg('Charge')) },
    ]
    return responseKey(g, 'runner', reverse ? options.reverse() : options)
  }
  assert.equal(pass('Break', 'ice1'), pass('Break this subroutine', 'ice1', true))
  assert.notEqual(pass('Break', 'ice1'), pass('Break', 'ice2'))
})
