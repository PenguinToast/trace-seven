// Offline TS oracle for tests/server/frozenPositions.test.ts. From game/rust
// run node --experimental-strip-types live/tests/recovery/isolated.mjs.
// For interrupted questions, replaying the current instruction must
// reopen the exact question on an unchanged board. The inline cases in
// synchronous.mjs instead resume after the already committed effects.
// They must settle without a new question and change a checked game fact.
// Triggers and paid abilities use the saved physical subject. Cold runs
// cover their interrupted encounter and all branches to the next action or
// victory. Nested decisions requiring other earlier effects remain separate.
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync, writeFileSync } from 'node:fs'
import { brotliDecompressSync } from 'node:zlib'
import { applyUninterrupted, decision, inputId, openBoundary, position } from '../../../../tests/recovery/continuation.mjs'
import { cardTypeLabels } from '../../../../engine/cards/shared/typeChoices.ts'
import { choiceValue } from '../../../../engine/api.ts'
import { answerQuestion } from '../../../../engine/effects.ts'
import { pointTotal } from '../../../../engine/playerStats.ts'
import { cashouts, continuations as inline, synchronous } from './synchronous.mjs'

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

// The saved subject is a physical piece. Only restore its own printed
// ability or a single trigger. The visibility set also verifies public marks,
// private deck looks and reveals missed by the board balances alone.
const visibility = new Set([636, 640, 690, 783, 836, 845, 885, 1400, 1484, 1751, 1753, 1764, 1765, 1781])
const interruptions = [
  ...visibility,
  381, 414, 610, 821, 827, 879, 936, 941, 1245, 1274, 1283, 1299,
  1300, 1308, 1317, 1322, 1361, 1370, 1377, 1385, 1407, 1426, 1427, 1440,
  1447, 1462, 1496, 1520,
  16, 47, 63, 70, 90, 357, 358, 362, 366, 371, 373, 406,
  453, 468, 591, 611, 613, 620, 644, 649, 652, 657, 660, 663,
  669, 673, 675, 678, 688, 696, 711, 788, 805, 822, 856, 858,
  865, 868, 871, 883, 887, 890, 891, 899, 933, 939, 945, 947,
  962, 990, 1164, 1166, 1169, 1170, 1173, 1175, 1186, 1187, 1203, 1204,
  1230, 1237, 1275, 1289, 1292, 1298, 1320, 1339, 1347, 1354, 1386, 1394,
  1445, 1467, 1499, 1521, 1536, 1555, 1557, 1752, 1754, 1773, 1778, 1782,
]

const sample = name => readFileSync(new URL('../../../../tests/recovery/' + name, import.meta.url))
const fixtures = JSON.parse(brotliDecompressSync(sample('positions.br')))
const cases = JSON.parse(sample('cases.json'))
const legacy = JSON.parse(sample('menuOrder.json'))
const hash = value => createHash('sha256').update(JSON.stringify(value)).digest('base64url')

// Preserve distinct physical copies. No text or signed keys identify choices.
function menu(d) {
  const options = d.options.map(({ kind, id, server, mode, answer, card, access, amount, amountOffer }) =>
    ({ kind, id, server, mode, answer, card, access, amount: amountOffer?.value ?? amount }))
  // Different internal choices can intentionally have the same wire fields.
  // Preserve the decision value in those cases, independently of its label.
  const seen = new Map()
  for (const [i, option] of options.entries()) {
    if (option.kind !== 'choice') continue
    const shape = JSON.stringify(option)
    if (seen.has(shape)) {
      const prior = seen.get(shape)
      options[prior].value = d.options[prior][choiceValue]
      option.value = d.options[i][choiceValue]
    } else seen.set(shape, i)
  }
  return options
}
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
  assert.ok([
    '', '@trigger', '@play', '@subroutine', '@encounter,@trigger', '@action-phase,@trigger', '@damage,@damage-prevention',
    '@access-card,@trigger', '@play,@run,@trigger', '@run,@trigger', '@turn-end,@trigger', '@turn-start,@trigger',
    '@play,@trigger', '@rez',
  ].includes(ids.slice(1).join()))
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
      const offsets = visibility.has(index) && ['corp', 'runner'].map(side =>
        game.transcript.project(side).events?.at(-1)?.at ?? -1)
      const pick = game.menu().findIndex((_, k) => inputId(game, k) === token)
      assert.ok(pick >= 0)
      applyUninterrupted(game, game.wireKey(pick))
      const receipt = expected.answers[b][t]
      assert.equal(position(game), receipt)
      return { token, receipt, pick, ...changes(before, game, game.winner ? null : game.current),
        ...(offsets && { information: information(game, offsets) }) }
    })
  })
  return { ...header(index, openBoundary(sample).game), paths }
}

// These v0 runs omit expiring boosts at movement. First replay the
// unmodified archive (including its receipts), then take the same signed
// input IDs with current timing. Only the additional pump is permitted.
// Keep the current menu in the oracle so Rust must also offer it.
function currentRun(index) {
  const sample = fixtures[index]
  const record = branch(index)
  let added = 0
  for (const path of record.paths) {
    const { game } = openBoundary(sample)
    assert.equal(game.timingVersion, 0)
    game.timingVersion = 11
    for (const step of path) {
      const before = material(game)
      const offsets = visibility.has(index) && ['corp', 'runner'].map(side =>
        game.transcript.project(side).events?.at(-1)?.at ?? -1)
      const pick = game.menu().findIndex((_, i) => inputId(game, i) === step.token)
      assert.equal(pick, step.pick)
      applyUninterrupted(game, game.wireKey(pick))
      const now = changes(before, game, game.winner ? null : game.current)
      assert.deepEqual(now.delta, step.delta)
      if (now.next?.[1] === 'movement' && now.next[2].length === step.next[2].length + 1) {
        const extra = game.current.options.at(-1)
        assert.equal(extra.id, 'cleaver')
        assert.equal(extra.kind, 'ability')
        assert.equal(extra.dynamic, 'pump')
        assert.equal(extra.creditCost, 2)
        step.next[2].push(now.next[2].at(-1))
        added++
      }
      assert.deepEqual(now.next, step.next)
      // Break and pump activations share both the print and physical copy.
      // Require their individual prices and distinguish the exact option.
      if (step.next?.[2] && ['movement', 'encounter-ice'].includes(step.next[1])) {
        for (const [n, option] of game.current.options.entries()) {
          const { dynamic, creditCost } = option
          Object.assign(step.next[2][n], { dynamic, creditCost })
        }
      }
    }
  }
  assert.ok(added > 0)
  return record
}

// Public declarations and visible hosted cards are read independently in
// each seat. The board may keep a host face down while showing its program.
function information(g, offsets) {
  const seats = ['corp', 'runner'].map((side, seat) => {
    const v = g.project(side, false, false)
    const choices = (v.choices ?? []).map(({ source, id, card, server, valueMessage }) =>
      ({ source, id, card, server, valueMessage }))
    const hosted = v.servers.flatMap(s => s.ice.flatMap(p =>
      (p.hosted ?? []).map(q => [p.uid, p.id ?? null, q.uid, q.id ?? null])))
    const updates = (v.events ?? []).filter(e => e.at > offsets[seat])
    const looks = updates.filter(e => e.kind === 'look').flatMap(e => e.ids.map(id => [e.deck, id]))
    const revealed = updates.filter(e => e.kind === 'reveal').flatMap(e => e.ids)
    return { choices, hosted, looks, revealed }
  })
  return { seats, suppressed: g.rig.filter(p => p.marks.suppressHost).map(p => p.uid) }
}

// The source leaving play alone cannot prove the intended ice was marked.
function printedMark(index, target, g) {
  if (index === 811) {
    const [source] = g.delayed
    assert.equal(source.id, 'social_engineering')
    assert.equal(source.marks[target], 1)
    assert.equal(source.marks.untilEndOfTurn, 1)
    return { mark: 'rez_observers', target, source: source.uid }
  }
  if (![656, 1199].includes(index)) return {}
  const p = g.servers.flatMap(s => [...s.root, ...s.ice]).find(card => card.uid === target)
  assert.ok(p)
  if (index === 656) {
    for (const type of ['sentry', 'code gate', 'barrier']) {
      assert.equal(p.marks['subtypeTurn:' + type], g.serial)
    }
    return { mark: 'primary_types', target }
  }
  assert.equal(p.marks.noRezThrough, g.serial)
  return { mark: 'no_rez', target }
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
    const offsets = visibility.has(index) && ['corp', 'runner'].map(side =>
      fork.transcript.project(side).events?.at(-1)?.at ?? -1)
    const target = fork.current.options[pick].card
    const res = answerQuestion(fork.current, pick)
    const next = res.done ? null : res.value
    if (next) fork.current = next
    const outcome = position(fork, next)
    assert.deepEqual(res.done && res.value !== undefined ? { outcome, result: res.value } : outcome, receipt)
    const settlement = changes(before, fork, next)
    if (ids[1] === '@rez') {
      // These isolated setup functions put agendas directly in the score
      // area. The cached total is not refreshed until a win checkpoint.
      // Keep the original digest above, and compare the actual point total.
      if (settlement.delta.corp) settlement.delta.corp[3] = pointTotal(fork, fork.corp)
      const forfeited = g.corp.scored.filter(p => fork.corp.other.some(q => p.uid === q.uid))
      if (forfeited.length) settlement.forfeited = forfeited.map(p => p.uid)
    }
    return { rank: Number(rank), receipt, pick, ...settlement,
      ...printedMark(index, target, fork),
      ...(offsets && { information: information(fork, offsets) }) }
  })
  return { ...header(index, g), answers, ...(ids[1] === '@rez' && { points: pointTotal(g, g.corp) }) }
}


function interruption(index) {
  const { ids, expected } = cases[index]
  const source = decision(fixtures[index])
  assert.ok(!source.run)
  assert.equal(source.decisionState().selection.p.id, ids[0].split('/')[0])
  const record = expected.covered ? branch(index) : capture(index)
  // The harness compares complete board consequences of standalone
  // decisions. A return value consumed by a parent needs its own adapter.
  for (const answer of record.answers ?? []) assert.equal(typeof answer.receipt, 'string')
  if (record.answers) assert.ok(record.answers.some(a => a.information || a.next || Object.keys(a.delta).length))
  if (record.actions.length > 100) {
    // The same naming menu has thousands of buttons. Bind its complete
    // semantic set and index the sampled answers by sorted print ID.
    const names = record.actions.map(({ id }) => id).sort()
    assert.equal(new Set(names).size, names.length)
    for (const action of record.actions) assert.deepEqual(JSON.parse(JSON.stringify(action)), { kind: 'choice', id: action.id })
    for (const a of record.answers) a.pick = names.indexOf(record.actions[a.pick].id)
    record.actions = { names: hash(names) }
  }
  return record
}

const encounters = [
  141, 160, 162, 163, 166, 175, 178, 179, 182, 188, 200, 209,
  215, 216, 220, 223, 235, 237, 245, 252, 253, 259, 260, 261,
  274, 282, 283, 293, 295, 297, 305, 313, 321, 584, 775, 1149,
  1150, 1722, 1723, 1724, 1725,
]
function encounter(i) {
  const record = branch(i)
  const { game } = openBoundary(fixtures[i])
  const { ice, server, position, credits, subs } = game.run
  record.encounter = { run: [server, position, credits], ice: ice.uid, rows: subs.map(s => [!!s.broken, !!s.fired]) }
  return record
}
// Score triggers resume through the next action. For isolated damage or
// an externally fired subroutine, compare only the instruction itself.
// A result returned to a parent needs its own adapter.
const standalone = [
  22, 26, 29, 37, 38, 40, 41, 44, 50, 71, 75, 79,
  348, 352, 581, 597, 599, 624, 659, 664, 677, 697, 699, 712,
  779, 907, 911, 919, 924, 953, 977, 979, 992, 995, 1003, 1004,
  1006, 1007, 1010, 1012, 1020, 1022, 1023, 1152, 1481, 1491, 1517, 1526,
  1531, 1537, 1565, 1567, 1791,
]
function instruction(index) {
  const { expected, ids } = cases[index]
  if (expected.covered) return branch(index)
  const record = capture(index)
  for (const answer of record.answers) assert.equal(typeof answer.receipt, 'string')
  assert.ok(record.answers.some(a => a.next || Object.keys(a.delta).length))
  if (ids[1] === '@subroutine') record.standalone = { run: material(decision(fixtures[index])).run }
  return record
}

// Only restore a turn or access through its own public engine entry point.
// For runs, retain the source, ice and exact row statuses before answering.
const continuations = [
  31, 48, 51, 52, 54, 55, 64, 67, 72, 78, 80, 86,
  87, 100, 101, 116, 302, 345, 363, 374, 379, 397, 399, 403,
  418, 431, 604, 631, 633, 639, 676, 680, 706, 790, 813, 825,
  828, 852, 855, 863, 895, 900, 948, 954, 970, 976, 1137, 1202,
  1225, 1279, 1291, 1318, 1340, 1727, 1737, 1786,
]
function continuation(index) {
  const record = instruction(index)
  const g = decision(fixtures[index])
  if (g.run) {
    const { phase, source, ice, subs } = g.run
    record.route = { run: material(g).run, phase, source: source?.uid, ice: ice?.uid,
      rows: subs.map(r => [!!r.broken, !!r.fired]) }
  }
  return record
}

// The second set starts after an earlier instruction has already changed
// the board. Use the paid source as it stands and queue only the remainder:
// Early Bird gained its click, Bribery paid the chosen price, Spot the Prey
// exposed a card, Genotyping trashed two, and Audacity trashed HQ.
const paid = [
  ...[656, 1009, 1199].map(interruption),
  ...[[810, 1], [812, 0], [1223, 1], [1366, 2], [1524, 1]].map(([index, completed]) =>
    ({ ...interruption(index), completed })
  ),
]

// Older offers sometimes used two named branches for what the current
// native callback represents as a boolean. These are explicit semantic
// translations, including decisions where the positive branch is second.
const booleanBranches = new Map([
  [33, ['publicity', 'tag']], [98, ['publicity', 'shuffle']],
  [122, ['lose-click', 'gain-click']], [136, ['virtual', 'connection']],
  [616, ['gain', 'expose']], [785, ['odd', 'even']], [963, ['credits', 'badPub']],
  [972, ['damage', 'trash']], [1334, ['gain', 'draw']], [1801, ['hardware', 'virtual']],
])
const allTypes = new Set([108, 154, 155, 377, 791, 1372])
const semantic = [
  30, 33, 95, 98, 108, 109, 122, 136, 154, 155, 372, 377, 589, 616,
  662, 785, 791, 794, 802, 806, 811, 849, 897, 963, 1001, 1122, 1128,
  1143, 1181, 1210, 1334, 1372, 1376, 1378, 1388, 1421, 1489, 1542, 1720, 1801,
]
function bindChoices(index) {
  visibility.add(index)
  const row = continuation(index)
  const branches = booleanBranches.get(index)
  function bind(options) {
    if (!options) return
    for (const o of options) {
      if (o.kind !== 'choice') continue
      if (index === 1143 || index === 1181) {
        o.value = o.answer ?? o.mode
        delete o.answer
        delete o.mode
      } else if (o.value === 'yes' || o.value === 'no') o.value = o.value === 'yes'
      else if (branches?.includes(o.value)) o.value = o.value === branches[0]
      else if (index === 806 && o.value === 'remove') o.value = 'remove-tag'
      else if (index === 791) o.value = o.value.toLowerCase()
    }
    // Current rules permit every printed type, even when the inspected
    // zone cannot contain it. Keep all sampled answers and their results.
    if (allTypes.has(index) && options.every(o => Object.hasOwn(cardTypeLabels, o.value))) {
      const original = new Set(options.map(o => o.value))
      assert.equal(original.size, 4)
      for (const value of Object.keys(cardTypeLabels)) {
        if (!original.has(value)) options.push({ kind: 'choice', value })
      }
    }
  }
  bind(row.actions)
  for (const step of row.answers ?? row.paths.flat()) bind(step.next?.[2])
  return row
}

for (const [name, records] of [
  // answerQuestion yields raw follow-up selections, including a sole
  // mandatory target which the live Smart policy would select itself.
  ['pending', [972, 1719].map(i => ({ ...bindChoices(i), manual: true }))],
  ['rez-payments', [450, 452, 454, 621, 848, 920, 1332, 1410, 1508, 1780]
    .map(i => ({ ...bindChoices(i), manual: true }))],
  ['triggered', [896, 1002].map(bindChoices)],
  ['semantic', semantic.map(bindChoices)],
  ['decisions', paid],
  ['movement', [96, 126, 128, 129, 137, 157, 164].map(currentRun)],
  ['continuations', continuations.map(continuation)],
  ['standalone', standalone.map(instruction)],
  ['encounters', encounters.map(encounter)],
  ['isolated', isolated.map(capture)],
  ['plays', cold.map(branch)],
  ['additional', interruptions.map(interruption)],
  ['cashouts', cashouts.map(([index, resume]) =>
    synchronous(fixtures[index], index, cases[index].expected, material, hash, resume)
  )],
  ['synchronous', inline.map(([index, resume]) =>
    synchronous(fixtures[index], index, cases[index].expected, material, hash, resume)
  )]
]) {
  const rows = records.map(r => '  ' + JSON.stringify(r))
  writeFileSync(new URL(name + '.json', import.meta.url), '[\n' + rows.join(',\n') + '\n]\n')
}
