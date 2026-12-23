// Offline TS oracle for tests/server/frozenPositions.test.ts. From game/rust
// run node --experimental-strip-types live/tests/recovery/isolated.mjs.
// These fixtures begin mid-resolution. Only use samples where replaying the
// current play reopens the exact decision on an unchanged board. A question
// after a side effect, a previous choice, a trigger or a payment needs its own
// continuation. The lists are reviewed inputs, never filtered by test results.
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync, writeFileSync } from 'node:fs'
import { brotliDecompressSync } from 'node:zlib'
import { applyUninterrupted, decision, inputId, openBoundary, position } from '../../../../tests/recovery/continuation.mjs'
import { answerQuestion } from '../../../../engine/effects.ts'

const isolated = [
  438, 444, 464, 466, 470, 588, 593, 602, 609, 615, 618, 623,
  632, 637, 641, 643, 646, 653, 661, 687, 691, 702, 709, 715,
  786, 797, 803, 807, 819, 823, 826, 834, 838, 842, 847, 851,
  864, 877, 894, 915, 918, 964, 980, 986, 988, 999, 1000, 1178,
  1185, 1192, 1193, 1198, 1205, 1206, 1214, 1224, 1228, 1236, 1239, 1261,
  1265, 1266, 1282, 1295, 1296, 1326, 1335, 1342, 1349, 1352, 1359, 1362,
  1368, 1371, 1398, 1399, 1404, 1408, 1409, 1418, 1430, 1441, 1507, 1510,
  1511, 1528, 1530, 1533, 1535, 1543, 1552, 1563, 1750, 1755, 1757, 1758,
  1760, 1761, 1767, 1771, 1796,
]
const cold = [
  59, 83, 93, 94, 97, 103, 107, 110, 117, 119, 127, 131,
  135, 142, 147, 149, 153, 165, 770, 771, 777, 1118, 1123, 1124,
  1125, 1136,
]

const sample = name => readFileSync(new URL('../../../../tests/recovery/' + name, import.meta.url))
const fixtures = JSON.parse(brotliDecompressSync(sample('positions.br')))
const cases = JSON.parse(sample('cases.json'))
const legacy = JSON.parse(sample('menuOrder.json'))
const hash = value => createHash('sha256').update(JSON.stringify(value)).digest('base64url')

// Preserve distinct physical copies. No text or signed keys identify choices.
const menu = d => d.options.map(({ kind, id, server, mode, answer, card, access, amount, amountOffer }) =>
  ({ kind, id, server, mode, answer, card, access, amount: amountOffer?.value ?? amount }))
const piece = p => {
  const data = ['advancement', 'credit', 'virus', 'agenda', 'power'].map(k => p.counters[k] ?? 0)
  return p.rezzed || data.some(Boolean) || p.host ? [p.id, p.rezzed, ...data, p.host?.id ?? null] : p.id
}
const pile = zone => zone.map(piece)
function material(g) {
  const r = g.run
  const state = {
    active: g.active, turn: g.turn, serial: g.serial, cursor: g.randomIndex, winner: g.winner ?? null,
    badPub: g.corp.badPub, tags: g.runner.tags, core: g.runner.core, rig: pile(g.rig),
    run: r ? [r.server, r.position, r.credits] : null,
    servers: g.servers.map(s => [s.id, pile(s.ice), pile(s.root)]),
  }
  for (const seat of ['runner', 'corp']) {
    const p = g[seat]
    state[seat] = [p.identity.id, p.credits, p.clicks, p.points]
    for (const k of ['deck', 'hand', 'discard', 'scored', 'other']) {
      const cards = pile(p[k])
      state[seat + '.' + k] = k === 'deck' ? hash(cards) : cards
    }
  }
  return state
}

// Check the full unmodified TS digest before reducing the answer to changes
// against a known initial state. Rust checks every unchanged field as well.
function header(index, g) {
  const { expected, ids } = cases[index]
  assert.deepEqual(ids, [ids[0], '@play'])
  assert.equal(position(g), expected.before)
  const rows = Object.entries(material(g)).sort(([a], [b]) => a < b ? -1 : a > b ? 1 : 0)
  return { index, owner: ids[0], before: expected.before, material: hash(rows), actor: g.current.side, actions: menu(g.current) }
}

function changes(before, g, next) {
  const delta = Object.fromEntries(Object.entries(material(g)).filter(([k, v]) => JSON.stringify(before[k]) !== JSON.stringify(v)))
  return { delta, ...(next && { next: [next.side, next.phase, next.phase === 'action' ? null : menu(next)] }) }
}

function branch(index) {
  const sample = fixtures[index]
  const { expected } = cases[index]
  const paths = sample.paths.map((path, b) => {
    const { game } = openBoundary(sample)
    return path.map((token, t) => {
      const before = material(game)
      const pick = game.menu().findIndex((_, k) => inputId(game, k) === token)
      assert.ok(pick >= 0)
      applyUninterrupted(game, game.wireKey(pick))
      const receipt = expected.answers[b][t]
      assert.equal(position(game), receipt)
      return { token, receipt, pick, ...changes(before, game, game.winner ? null : game.current) }
    })
  })
  return { ...header(index, openBoundary(sample).game), paths }
}

function capture(index) {
  const sample = fixtures[index]
  const { expected, ids } = cases[index]
  const g = decision(sample)
  const before = material(g)
  // The archived rank addresses an offer in the historical semantic set.
  // Resolve it once here. Rust locates it again by option fields only.
  const sorted = g.menu().slice().sort()
  const key = hash([ids[0], sorted, g.servers.map(s => s.ice.map(p => p.uid))]).slice(0, 22)
  const ranks = legacy[key]?.map(j => sorted[j]) ?? sorted
  const answers = Object.entries(expected.answers).map(([rank, receipt]) => {
    const fork = decision(sample)
    const pick = fork.menu().indexOf(ranks[rank])
    assert.ok(pick >= 0)
    const res = answerQuestion(fork.current, pick)
    const next = res.done ? null : res.value
    if (next) fork.current = next
    const outcome = position(fork, next)
    assert.deepEqual(res.done && res.value !== undefined ? { outcome, result: res.value } : outcome, receipt)
    return { rank: Number(rank), receipt, pick, ...changes(before, fork, next) }
  })
  return { ...header(index, g), answers }
}

for (const [name, records] of [['isolated', isolated.map(capture)], ['plays', cold.map(branch)]]) {
  const rows = records.map(r => '  ' + JSON.stringify(r))
  writeFileSync(new URL(name + '.json', import.meta.url), '[\n' + rows.join(',\n') + '\n]\n')
}
