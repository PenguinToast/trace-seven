// Run with node --experimental-strip-types rust/live/tests/recovery/choices.mjs.
// The archive stores a digest of each option, not its Rust identity. Resolve
// each digest using the frozen TypeScript decision and check every original
// cold fork before exporting *only* the selected action and final balances.
// No menu key, save image or unverified answer is exported.
import { strict as assert } from 'node:assert'
import { readFileSync, writeFileSync } from 'node:fs'
import { brotliDecompressSync } from 'node:zlib'
import { complete, inputId, observe } from '../../../../tests/recovery/continuation.mjs'

import { expandArchive, readStored } from '../../../../server/boardStorage.ts'
import { restoreOffer } from '../../../../server/recording.ts'

const sample = name => readFileSync(new URL('../../../../tests/recovery/' + name, import.meta.url))
const fixtures = JSON.parse(brotliDecompressSync(sample('positions.br')))
const cases = JSON.parse(sample('cases.json'))
const names = ['smc', 'psi', 'tributary', 'tyr', 'trace', 'installs', 'warehouse']
const selected = ({ kind, server, mode, answer, id, access, card, pickPurpose }) =>
  ({ kind, server, mode, answer, id, access, card, pickPurpose })
const totals = g => {
  const ledger = p => [p.credits, p.clicks, p.points, p.hand.length, p.deck.length, p.discard.length]
  return { corp: ledger(g.corp), runner: ledger(g.runner), rig: g.rig.map(p => p.id),
    installed: g.servers.flatMap(s => [...s.ice, ...s.root].map(p => [s.id, p.id])) }
}
const result = {}
for (const [i, name] of names.entries()) {
  const fixture = fixtures[i]
  const { expected, ids } = cases[i]
  assert.equal(expected.line, name)
  assert.deepEqual(observe(fixture, ids), expected)
  // Verification above checked every immutable fork including all after-hashes.
  // Re-open those same saved offers to recover the actions behind the tokens.
  const { seed, lists, job, intel, spectators, cardPoolVersion } = fixture.match
  const seat = cards => ({ deck: { cards } })
  const match = { id: 'offline-check', branch: 0, seed, cardPoolVersion,
    seats: { corp: seat(lists.corp), runner: seat(lists.runner) },
    heist: job && { job }, setup: { heistIntel: intel }, room: spectators, spectators }
  const hq = {}
  let base, game
  const lines = fixture.inputs.map((token, j) => {
    const stored = readStored(Buffer.from(fixture.frames[j], 'base64'))
    base = expandArchive(stored, j, base)
    game = restoreOffer(base, match, stored)
    const seen = game.project('runner').corp.hand.flatMap((card, slot) => card.id ? [[slot, card.id]] : [])
    if (seen.length) hq[j] = seen
    const actor = game.actingSeat
    const index = game.menu().findIndex((_, k) => inputId(game, k) === token)
    assert.ok(index >= 0)
    const actions = game.project(actor).actions
    const pick = selected(actions[index])
    assert.equal(actions.filter(a => JSON.stringify(selected(a)) === JSON.stringify(pick)).length, 1)
    if (j + 1 === fixture.inputs.length) game.apply(actor, game.wireKey(index))
    return [token, expected.answers[j], pick]
  })
  assert.ok(complete(game))
  result[name] = { before: expected.before, lines, hq, final: totals(game) }
}
const lines = ['{']
for (const [i, name] of names.entries()) {
  const item = result[name]
  lines.push('  "' + name + '": {', '    "before": ' + JSON.stringify(item.before) + ',',
    '    "hq": ' + JSON.stringify(item.hq) + ',', '    "lines": [', item.lines.map(line => '      ' + JSON.stringify(line)).join(',\n'),
    '    ],', '    "final": ' + JSON.stringify(item.final), '  }' + (i + 1 === names.length ? '' : ','))
}
writeFileSync(new URL('choices.json', import.meta.url), [...lines, '}', ''].join('\n'))
