import assert from 'node:assert/strict'
import { decision as open } from '../../../../tests/recovery/continuation.mjs'
import { interruptedReplies, paidQuestions, protectionQuestions, routedChoices, runQuestions, simultaneous } from './replies.mjs'
import { interruptedSettlements, pendingMenus, runEffects, disclosures, paidInteractions, synchronous } from './synchronous.mjs'

// A recorded prompt or inline rule can start after an earlier installment,
// draw or cost. A route supplies a print-scoped ability ID, event or Play
// and the number of completed effects in that instruction. No future effects
// or answer positions are duplicated here.
const staged = [
  ['Activated', 0, [1480]],
  // The reveal and move to HQ commit together before the top-card choice.
  ['AfterMandatoryDraw', 1, [1365]],
  ['ApproachIce', 0, [402, 648]],
  ['DiscardEnded', 0, [376, 455, 461]],
  ['Encountered', 0, [667, 874, 875, 878, 985]],
  ['Encountered', 1, [1559]],
  ['EncounteredIce', 0, [1209, 1218]],
  ['FirstAgenda', 0, [447]],
  ['FirstInstalledCorpTrash', 0, [1294]],
  ['FirstMatchingIcePassed', 0, [1324]],
  ['FirstRootInstall', 0, [102]],
  ['FirstRunnerInstall', 0, [873]],
  ['FirstTagEscape', 0, [1379]],
  ['Installed', 1, [1766]],
  ['InstalledOutsideHq', 0, [451]],
  ['JackOutAttempt', 0, [940]],
  ['JackOutPayment', 0, [934]],
  ['MeatDamageSuffered', 0, [1488]],
  ['OpponentTurnStarted', 0, [1330]],
  ['OtherCardIncome', 0, [1466]],
  ['OtherRezzedHere', 0, [1356]],
  ['PassedAllIceHere', 0, [1387]],
  ['PassedIce', 0, [1452, 1788]],
  ['Play', 0, [57, 409, 844, 1141, 1455, 1738]],
  ['Play', 1, [104, 121, 167, 1126, 1516, 1548]],
  // The printed gain and draw both committed before the next choice.
  ['Play', 2, [184, 1129]],
  ['Played', 0, [1558]],
  ['ReportOperation', 0, [841]],
  ['RunStarted', 0, [479, 1798]],
  ['RunnerRemovedTag', 0, [337]],
  ['RunnerTrashedContentHere', 0, [1454]],
  ['ScoreFromHeap', 0, [1732]],
  ['Scored', 0, [1246, 1448]],
  ['ServerReached', 0, [1374]],
  ['StartFromHeap', 0, [1222]],
  ['Stolen', 0, [916, 1259]],
  ['SuccessfulArchives', 0, [1463]],
  ['SuccessfulRun', 0, [1311, 1495, 1497, 1795]],
  ['SuccessfulRunElsewhere', 0, [478]],
  ['ThreeSuccessesFromHeap', 0, [1384]],
  ['TrashedRezzedByRunner', 0, [383, 456, 457]],
  // PT's optional payment shares the Corp turn-end window with other observers.
  ['TurnEnded', 0, [424]],
  ['TurnStarted', 0, [913, 1284, 1411, 1442, 1527]],
  ['ZeroCreditInstall', 0, [360]],
  [0, 0, [
    18, 23, 27, 34, 36, 49, 132, 389, 442, 448, 594, 596, 605,
    859, 1134, 1171, 1195, 1233, 1263, 1271, 1290, 1313, 1336, 1341, 1350, 1403,
    1515, 1733, 1768,
  ]],
  [0, 1, [53, 458, 463, 795, 1179, 1344, 1402, 1560]],
  [0, 2, [342]],
  [1, 0, [367, 888, 938, 946, 1240, 1360, 1477]],
  [1, 1, [396]],
]
const yielding = [
  ['Activated', 0, [499]],
  ['Play', 0, [1647]],
  ['Play', 1, [493, 520, 521, 560, 574, 1575, 1586, 1628, 1645, 1700, 1702, 1706, 1809]],
  ['Play', 2, [1652, 1663]],
  ['Played', 1, [725]],
  ['Scored', 1, [563]],
  ['TurnStarted', 1, [1686]],
  [0, 0, [
    528, 530, 716, 718, 736, 738, 759, 1041, 1044, 1046, 1049, 1051, 1080,
    1576, 1621, 1633, 1640, 1650, 1672,
  ]],
  [0, 1, [570, 572, 1026, 1573, 1635, 1694]],
  [0, 2, [513]],
]

// Encounters use the status recovered from the checkpoint. Opening the
// instruction must not run its encounter, its approach, or a prior cost.
const encounterRules = [
  ['Scored', 0, [42]],
  ['Play', 0, [115, 140, 146]],
  ['BypassFromHeap', 0, [395]],
  ['RezzedAgainstThisServer', 0, [427, 429]],
  ['EncounterEnded', 0, [434]],
  ['Rezzed', 0, [439]],
  ['Subroutine', 0, [993]],
  ['Encountered', 0, [1021]],
  ['FirstRunClickLost', 0, [1436]],
]
const duringRun = [
  [0, 0, [489, 743, 1071, 1077, 1089, 1099, 1579, 1714]],
  [0, 1, [1666]],
  ['ExposureFinished', 0, [731, 1584]],
  ['AccessFromHeap', 0, [1655]],
  ['AfterJackOut', 0, [1679]],
  ['OwnRunEnded', 0, [1831]],
  ['Stolen', 1, [1835]],
]

// A paid decision can be nested inside a previous choice. Only replay
// non-mutating route selections, never an amount already spent or drawn.
const nested = [
  ['Played', false, [73, 77, 81, 1345]],
  ['Play', { corpChoice: { Type: 'hardware' } }, [85]],
  ['Play', false, [112]], // Connection search.
  ['AfterVariableDraw', null, [354]],
  ['RezzedAgainstThisServer', true, [430]],
  ['SuccessfulRunEnded', true, [684]],
  [0, false, [973]],
  ['TurnStarted', true, [1176]],
  [0, { runner: { amount: 2 } }, [1189]],
  ['Play', { runner: { mode: 'ExposeAndRun' } }, [1207]],
  ['SuccessfulRun', true, [1351]],
  ['OwnFirstEncounter', { runner: { area: 'Heap' } }, [1393]],
  ['ServerReached', true, [1413]],
  ['FirstHqSuccess', true, [1417]],
  [1, true, [1478]],
  ['Play', { corpChoice: { Mode: 'Reinstall' } }, [1783]],
  ['Subroutine', true, [1792]],
]
// Scalar commitments carry the actual amount, rate input or remaining
// quota. A physical target is always read from progress by field name.
// A completed payment or interrupt can leave a primitive at the front of
// the queue, e.g. the net damage after a tag. These are source instruction
// suffixes from the archived cardRule handlers. They are fixture inputs,
// never differences computed from the resulting board. Dynamic prices
// and previous targets stay bound to the original state.
const pendingInstructions = [
  ['AfterTrade', [503, 561, 734]],
  ['PublicityAfterTrash', [744]],
  ['DrawOrTag', [1043]],
  ['RetrievedEquipment', [1816]],
  ['DrawForMoved', [1644]],
  ['NetAfterTags', [737]],
  ['BonusForBadPublicity', [730]],
  ['DamageMill', [1607]],
  ['Derez', [745, 1590, 1615]],
  ['DerezIce', [1072]],
  [{ Advance: 'target' }, [753]],
  ['ToGripAfterTrash', [1040]],
  ['PredictExposure', [1667]],
  ...[
    [[{ Runner: { Response: { Sabotage: 1 } } }], [524]],
    [[{ Store: 2 }], [527]],
    [[{ ShuffleDeck: 'runner' }], [531]],
    [[{ Damage: ['Meat', 2] }], [544]],
    [[{ Damage: ['Meat', 1] }], [1629]],
    [[{ Damage: ['Core', 1] }], [1024, 1060]],
    [[{ DrawFor: ['runner', 1] }], [559, 569]],
    [[{ DrawFor: ['corp', 1] }], [1578, 1811]],
    [[{ Draw: 2 }], [1829]],
    [[{ Gain: 1 }], [578]],
    [['TrashSelf'], [750, 1110, 1114, 1665, 1716, 1717, 1834]],
    [['DerezSelf'], [752]],
    [[{ Tag: 1 }], [755, 756, 1664, 1833]],
    [[{ AddVirus: 1 }], [761]],
    [[{ AddVirus: 2 }], [1059]],
    [[{ Tag: 1 }, { BadPublicity: 1 }], [765]],
    [[{ Gain: 4 }], [767]],
    [[{ Gain: 2 }], [1031]],
    [[{ GainFor: ['runner', 3] }], [1057]],
    [[{ ShuffleDeck: 'corp' }], [1107]],
    [[{ GainFor: ['runner', -2] }], [1109]],
    [['TrashSourceAsCost'], [1572]],
    [['GainPerTag'], [1588]],
    [[{ Runner: { Power: -1 } }], [1610]],
    [[{ Runner: { Power: 1 } }], [1631]],
    [[{ Corp: { ChangePower: 1 } }], [1670]],
    [[{ Gain: 1 }, { Draw: 1 }], [1824]],
    [[{ AddAdvancement: 1 }], [1830]],
    [[{ Gain: 7 }], [1838]],
  ].map(([Pending, indices]) => [{ Pending }, indices]),
]
const calculated = [
  ['TagPayment', [509]],
  ['Replacement', [723, 1651]],
  ['Distribution', [1715]],
  ['AfterDamage', [1819]],
  ['ScoredAdvancement', [1822]],
]
// The first pick is committed but the rule is waiting for the second.
// These are archived physical handles or typed route choices, never the
// index of an offer in a freshly generated menu.
const successive = [
  ['TurnStarted', 't', [408, 943]],
  ['Setup', 't', [612]],
  ['RunStarted', 'from', [1799]],
  ['Scored', 't', [1314]],
  ['Scored', null, [654]],
  ['TurnStarted', null, [1172]],
  ['Installed', null, [1305]],
  ['Play', 't', [625, 634, 703, 796, 1297, 1412, 1425, 1556]],
  ['Play', 'stack', [590]],
  ['Play', 'server', [665]],
  [0, 't', [689, 901, 1396]],
]
const obligations = [
  ['Credit', [511, 1047, 1085, 1580, 1707]],
  ['ClearTags', [1616]],
  [{ Mill: 'corp' }, [1100]],
  [{ Mill: 'runner' }, [1570]],
  [{ Advance: 't' }, [1061, 1646]],
  [{ Advance: 'target' }, [551, 555]],
  [{ Place: 'target' }, [492]],
  [{ Place: 'q' }, [1073]],
  [{ Place: 't' }, [1688, 1692]],
]
const printed = [
  ['Play', 0, [566, 1029, 1036, 1039, 1113, 1675, 1712]],
  ['Installed', 0, [726, 1042]],
  ['Setup', 0, [727]],
  ['Rezzed', 0, [748]],
  ['TurnStarted', 0, [1074]],
  [0, 0, [1078, 1585]],
]
const paidTargets = [['Scored', 'q', [532]], [0, 't', [1701]], ['Play', 't', [1703]]]
const accepted = [
  ['TurnStarted', true, [508, 1050, 1653, 1691]],
  ['ApproachIce', true, [510]],
  ['AfterVariableDraw', null, [526]],
  ['WonApproachContest', true, [538]],
  ['SuccessfulHq', true, [568]],
  ['Emptied', null, [1094]],
  [0, null, [1096]],
  ['ServerReached', true, [1648]],
  ['FirstHqSuccess', true, [1654]],
  [1, null, [1681]],
  ['SuccessfulArchives', true, [1683]],
]
const followUps = new Map([
  [1094, ['credits', 'badPub']], [1096, ['damage', 'trash']], [1681, ['rd', 'archives']],
])

// These questions follow an already resolved trace or psi game. Capture
// both paid bids and the link in effect then, even if either has since
// changed. A different source of the same title cannot supply the bids.
const contests = [
  682, 685, 713, 923, 925, 928, 944, 955, 982, 996, 997, 1011, 1016,
  1338, 1406, 1438, 1451, 1468, 1492, 1519, 1525, 1564,
]
// The old trigger stored the subject as a second physical reference.
// Questions shared by several prints can lack the source title in their key.
const subjects = [
  ['VirusInstalled', 0, [20]],
  [0, 0, [39]],
  ['Scored', 0, [91]],
  ['TrashedOwnRezzed', 0, [130, 133]],
  ['IceRezzed', 0, [437, 1423]],
  ['IceInstalledHere', 0, [681]],
  ['MobileProgramInstalled', 0, [820]],
  ['Scored', 0, [942]],
  ['GripHardwareInstalled', 0, [1188]],
  ['RootRezzed', 0, [1200]],
  ['AgendaScored', 0, [1357]],
  ['FirstCorpInstall', 0, [1369]],
  ['CorpCardDrawn', 0, [1380, 1460, 1483]],
  ['PassedIceHere', 0, [1397]],
  ['PassedHere', 0, [1475]],
]
// Resume the outer play, priority window or remaining turn tasks. Do not
// replay an earlier deposit, mode or tag that already changed the board.
const suspended = [
  ['Play', 0, [9]],
  ['TurnEnded', 0, [43]],
  ['TurnStarted', 0, [66, 68, 152, 208, 398]],
  ['FirstBadPublicity', 0, [124]],
  ['FirstTag', 0, [139]],
  ['ScoredFromServer', 0, [349, 351]],
  ['Scored', 0, [580, 1121, 1728, 1729, 1730, 1736, 1740]],
]

function turn(row, active) {
  const [outer, trigger, nested] = active
  if (outer.owner.mechanic === 'play') {
    assert(row.stage.finish)
    return row
  }
  assert.equal(outer.state.side, 'corp')
  const parent = { 'start-window': 'StartWindow', turnStart: 'MandatoryDraw', turnEnd: 'EndTurn' }
  row.stage.parent = parent[outer.state.timing]
  assert(row.stage.parent)
  if (row.index === 349) row.stage.prior = [{ answer: true }]
  if (row.index === 398) row.stage.instruction = 'AfterReveal'
  if (row.index === 152) {
    assert.equal(nested.owner.mechanic, 'card-modes')
    assert.equal(nested.state.taken.length, nested.state.count)
    assert.equal(nested.state.taken.at(-1), 'advance')
    row.stage.instruction = { LastMode: 'Advance' }
  }
  if (row.index === 139) {
    assert.equal(nested.state.action, 'give-tag')
    row.stage.remaining = [{ source: nested.state.p.uid, trigger: 'TurnEnded', completed: 1 }]
  }
  if (row.index === 208) {
    const { list } = trigger.state.remaining
    assert.equal(list.length, 1)
    assert.equal(list[0].trigger, 'turnStart')
    row.stage.remaining = [{ source: list[0].card.uid, trigger: 'TurnStarted', completed: 0 }]
  }
  return row
}

// These instructions have a suspended run as their parent. Finishing the
// recovered choice must continue the original breach or paid window.
const duringWindow = [
  ['FirstRunStarted', 0, [111, 150]],
  ['GripOrDeckTrash', 0, [201]],
  ['Rezzed', 0, [221]],
  ['ScoredFromServer', 0, [255]],
  ['PassedIce', 0, [257]],
  ['SuccessfulRun', 0, [264]],
  ['FirstHqSuccess', 0, [266, 1211]],
  ['FirstSuccessfulRun', 0, [270, 273, 1226]],
  ['SuccessfulHq', 0, [272]],
  ['SuccessfulCentral', 0, [275]],
  ['Break', 0, [276, 289]],
  ['SuccessfulRdEnded', 0, [346]],
  ['RezzedAgainstThisServer', 0, [353]],
  ['IceRezzed', 0, [401]],
  ['FirstFullBreak', 0, [443]],
  ['TaggedFromZero', 0, [445]],
  ['AgendaStolen', 0, [475]],
  ['ExposureFinished', 0, [635, 1242]],
  ['PartialBreak', 0, [645]],
  ['SuccessfulRunEnded', 0, [683]],
  ['SuccessfulRd', 0, [1309]],
  ['FirstCentralSuccess', 0, [1316]],
  ['AfterReveal', 0, [1323]],
  ['ApproachRezzedIce', 0, [1355]],
  ['Stolen', 0, [1476]],
  [0, 0, [428, 1422]],
]
const runFacts = [
  ['BeforeEncounterAbility', 0, [1219]],
  ['SuccessfulRd', 0, [1243]],
  ['EncounteredIce', 0, [1253]],
  ['FirstHqOrRdSuccess', 0, [1390]],
  ['Encountered', 0, [1419]],
  [0, 0, [1434]],
]
const closing = [
  // Trade-In's paid credit gain already resolved. Its static body begins at the search.
  ['Play', 0, [655, 840, 892, 1428]],
  ['Play', 1, [386, 1302, 1770, 1779]],
]
// Nested searches, installs and reactions suspend the play owner. The
// triggering identity may be different from the card that will leave play.
const unwinding = [
  ['Play', 0, [25, 88, 114, 123, 143, 145, 148, 449, 1267, 1328, 1734, 1756]],
  ['Play', 1, [169]],
  ['Played', 0, [595, 1544, 1762]],
  ['FirstBadPublicity', 0, [61, 89]],
  ['FirstAgendaOpCredit', 0, [198]],
]
// A sole destination is implicit in these reference installs. Keep
// ambiguous destination menus, including all remote and central choices.
const destinations = [
  ['TurnStarted', 0, [881]],
  ['Scored', 0, [912]],
  [0, 0, [1346]],
  ['AgendaScored', 0, [1784]],
]
const completingPlay = new Set([
  ...contests, ...[...closing, ...successive].flatMap(([, , indices]) => indices),
])
const alternatives = new Map([
  [1321, [0, 1]], [944, ['tag', 'core']], [1425, ['yes', 'no']],
  [916, ['tag', 'damage']], [1259, ['gain', 'draw']], [1387, ['tag', 'end']],
  [1477, ['rd', 'archives']], [1480, ['lose', 'damage']], [1497, ['core', 'jack']],
  [1558, ['yes', 'no']],
])

function routes(entries, adapt) {
  return entries.flatMap(([source, completed, indices]) => {
    const instruction = typeof source === 'number' ? { Ability: source }
      : ['Play', 'AfterVariableDraw'].includes(source) ? source : { Trigger: source }
    return indices.map(index => adapt(index, instruction, completed))
  }).sort((a, b) => a.index - b.index)
}

function pending(row, instruction, completed, sample, ids) {
  const { index, owner, actions } = row
  const { selection, active } = open(sample).decisionState()
  const source = selection.p ?? active.at(-1)?.state.p ?? active[0].state.p
  if (!owner.startsWith('/')) assert.equal(source.id, owner.split('/')[0])
  row.stage = { instruction, source: source.uid }
  if (completed) row.stage.completed = completed
  if ((row.paths || completingPlay.has(index)) &&
      ids.length === 2 && ids[1] === '@play') row.stage.finish = true
  const choices = alternatives.get(index)
  if (choices) {
    assert.deepEqual(actions.map(a => a.value), choices)
    for (const a of actions) a.value = a.value === choices[0]
  }
  return row
}

// Repairs to the fixture conversion are reviewed separately from the
// observed outcomes. The reference never reads a native frame or menu.
const responses = [
  92, 189, 210, 212, 226, 227, 233, 258, 269, 271, 285, 296, 299, 301,
  307, 425, 473, 686, 772, 778, 789, 792, 857, 869, 886, 898, 957,
  1145, 1146, 1151, 1153, 1154, 1157, 1158, 1161, 1167, 1248,
  1327, 1435, 1453, 1539,
]

// These isolated setups place scored cards directly or capture a first
// yield before a win check. Authenticate the original cached totals first.
const scored = [
  ['RunStarted', 0, [467]],
  ['FirstRunStarted', 0, [1257]],
  ['FirstRunOrBreaker', 0, [1281]],
  ['Play', 0, [1319, 1331]],
  ['Scored', 0, [1301, 1321]],
  ['TurnStarted', 0, [1549]],
  ['AddedToRunnerScore', 0, [1554]],
]
export const refreshed = new Set([
  592, 935, 950, 975, 1174, 1184, 1191, 1358, 1367, 1443, 1449, 1456, 1545, 1803,
  ...scored.flatMap(([, , cases]) => cases),
])

export function reviewed({ visibility, continuation, instruction: standalone, fixtures, cases, material, hash, menu }) {
  function decision(index) {
    visibility.add(index)
    const row = continuation(index)
    // An isolated answer stops at its first yield, even when a live
    // automatic player would immediately answer a forced choice.
    if (!row.paths) row.manual = true
    return row
  }
  return [
    ['activations', [829, 830, 833, 1139, 1268].map(i => {
      // Prey stops at each movement pass. The other samples use the
      // combined movement menu and do not close the play at first yield.
      if (i === 1139) return pending(decision(i), 'Play', 0, fixtures[i], cases[i].ids)
      visibility.add(i)
      return { ...continuation(i), completed: i === 1268 ? 1 : 0 }
    })],
    ['declarations', [
      [106, 'Play'],
      [331, { Trigger: 'CorpAction' }],
      [340, null],
      [1232, 'Play'],
      [1251, { Ability: 0 }],
      [1272, { Trigger: 'Scored' }],
      [1431, { Trigger: 'Encountered' }],
      [1433, 'Play'],
      [1545, { Trigger: 'TurnStarted' }],
      [1772, { Trigger: 'Scored' }],
      [1775, 'RecycleFlipped'],
      [1777, 'StackFlipped'],
      [1787, { Trigger: 'Rezzed' }],
    ].map(([i, instruction]) => {
      const sample = fixtures[i]
      const row = decision(i)
      if (instruction === null) return row
      pending(row, instruction, 0, sample, cases[i].ids)
      // The old menus listed only the types in that seat's deck. Keep the
      // archived answers and verify the complete current declaration domain.
      if ([106, 1431, 1433, 1545].includes(i)) {
        const key = [106, 1431].includes(i) ? 'mode' : 'value'
        const choices = row.actions.map(a => a[key])
        const runner = ['event', 'hardware', 'program', 'resource']
        const corp = ['agenda', 'asset', 'ice', 'operation', 'upgrade']
        assert.deepEqual(choices.slice().sort(), i === 1433 ? corp : runner)
        const legal = i === 106 ? [...runner, 'identity'] : [...corp, ...runner, 'identity']
        for (const type of legal) {
          if (!choices.includes(type)) row.actions.push({ kind: 'choice', [key]: type })
        }
      }
      // Declining a bonus or selecting no breakers is legal today. The
      // original answers still address the same modes and physical copies.
      if ([331, 1251].includes(i)) {
        assert.equal(row.actions.length, 2)
        row.actions.push({ kind: 'choice', mode: 'decline' })
      }
      if (i === 1272) {
        row.actions.push({ kind: 'choice', mode: 'shuffle' })
        const game = open(sample)
        for (const answer of row.answers) {
          if (row.actions[answer.pick].mode === 'decline') {
            assert.deepEqual(answer.delta, {})
            continue
          }
          const { card, id } = row.actions[answer.pick]
          const ice = game.corp.deck.find(p => p.uid === card)
          assert.equal(ice.id, id)
          const targets = game.installServers(ice).filter(s => s.id.startsWith('remote') || s.id === 'new')
          const menu = answer.next[2]
          assert.deepEqual(menu.map(a => a.value), targets.map((_, i) => i))
          answer.next[2] = targets.map(s => ({ kind: 'choice', server: s.id }))
        }
      }
      return row
    })],
    ['routed', routedChoices(decision, fixtures)],
    ['run-questions', runQuestions(decision, fixtures)],
    ['simultaneous', simultaneous(decision, fixtures)],
    ['protection', protectionQuestions(decision, fixtures)],
    ['charges', paidQuestions(decision, fixtures)],
    ['replies', interruptedReplies(decision, fixtures)],
    ['unwinding', [
      ...routes(unwinding, (i, instruction, completed) => {
        const row = pending(decision(i), instruction, completed, fixtures[i], cases[i].ids)
        const { selection, active } = open(fixtures[i]).decisionState()
        assert.equal(active[0].owner.mechanic, 'play')
        row.stage.finish = true
        if (i === 25) {
          assert.equal(active.at(-1).state.remaining, 'advance')
          row.stage.prior = [{ corpChoice: { Mode: 'RemoveVirus' } }]
        }
        if (i === 61) row.stage.prior = [{ answer: true }]
        if (i === 595 || i === 1762) row.stage.prior = [{ answer: false }]
        if (i === 1267) row.stage.prior = [{ runner: { amount: selection.bid } }]
        if (i === 1544) {
          const Type = ['resource', 'hardware', 'program'][selection.n]
          row.stage.prior = [{ corpChoice: { Type } }]
        }
        if (i === 1756) row.stage.prior = [{ corpChoice: { Amount: selection.n } }]
        if (i === 449) {
          const { taken, count } = active.at(-1).state
          assert.equal(taken.length, count)
          assert.equal(taken.at(-1), 'install-a-non-agenda')
          row.stage.instruction = { LastMode: 'InstallNonAgenda' }
          delete row.manual
        }
        return row
      }),
      ...routes(destinations, (i, instruction, completed) => {
        const row = pending(decision(i), instruction, completed, fixtures[i], cases[i].ids)
        if (i === 881) row.stage.prior = [{ answer: true }]
        delete row.manual
        return row
      }),
    ].sort((a, b) => a.index - b.index)],
    ['scored', [
      ...[592, 935, 950, 1174, 1184, 1191, 1803].map(decision),
      ...[975].map(i => {
        visibility.add(i)
        return { ...standalone(i), manual: true }
      }),
      ...routes(scored, (i, instruction, completed) => {
        const row = pending(decision(i), instruction, completed, fixtures[i], cases[i].ids)
        const { selection } = open(fixtures[i]).decisionState()
        if (instruction === 'Play') row.stage.finish = true
        if (i === 1331) row.stage.selected = selection.t.uid
        if (i === 1549) row.stage.prior = [{ corpChoice: { Type: selection.type } }]
        if (i === 1257) {
          assert.deepEqual(row.actions.map(a => a.value), [0, 1, 2])
          for (const a of row.actions) a.value = ['draw', 'gain', 'decline'][a.value]
        }
        return row
      }),
    ].sort((a, b) => a.index - b.index)],
    ...[['subjects', subjects], ['run-facts', runFacts]].map(([name, entries]) =>
      [name, routes(entries, (i, instruction, completed) => {
        const row = pending(decision(i), instruction, completed, fixtures[i], cases[i].ids)
        const { t } = open(fixtures[i]).decisionState().selection
        if (t) row.stage.subject = t.uid
        return row
      })]),
    ['pinned', [
      ...[58, 99, 843, 1522, 1566].map(decision),
      ...routes([
        ['Played', 0, [62]],
        ['Play', 0, [369, 1227]],
        ['TrashedRezzedByRunner', 0, [385]],
        ['Rezzed', 0, [666]],
        ['TurnStarted', 0, [1165]],
        ['LeftRdCard', 0, [1196]],
      ], (i, instruction, completed) => {
        const row = pending(decision(i), instruction, completed, fixtures[i], cases[i].ids)
        const { selection, active } = open(fixtures[i]).decisionState()
        if (i === 369) {
          const { taken, count } = active.at(-1).state
          assert.equal(taken.length, count)
          assert.equal(taken.at(-1), 'install-ice-for-free')
          row.stage.instruction = { LastMode: 'InstallIceForFree' }
        }
        if (i === 385) row.stage.selected = selection.t.uid
        if (i === 1196) row.route.access = row.stage.subject = selection.t.uid
        return row
      }),
    ].sort((a, b) => a.index - b.index)],
    ['suspended', routes(suspended, (i, instruction, completed) => {
      const row = pending(decision(i), instruction, completed, fixtures[i], cases[i].ids)
      return turn(row, open(fixtures[i]).decisionState().active)
    })],
    ['in-run', routes(duringWindow, (i, instruction, completed) => {
      const row = pending(decision(i), instruction, completed, fixtures[i], cases[i].ids)
      const { selection } = open(fixtures[i]).decisionState()
      if (selection.firstDraws !== undefined) row.stage.prior = [{ answer: selection.firstDraws }]
      if (i === 475 || i === 1476) row.stage.subject = selection.t.uid
      row.stage.parent = 'Run'
      return row
    })],
    ['funding', [60, 151, 202, 225, 256, 336, 1745, 1746, 1747].map(i => {
      const { assigned, payment } = open(fixtures[i]).decisionState().selection
      assert.deepEqual(assigned, [])
      const row = decision(i)
      row.stage = { instruction: 'Funding', source: payment.target.uid }
      // The repeatable virus ability used a localized cost message. The
      // native offer also binds its numeric price. Use the same, already
      // quoted amount to distinguish it from this copy's free break.
      if (i === 1746 || i === 1747) {
        for (const path of row.paths) {
          for (const step of path) {
            if (step.next?.[1] !== 'encounter-ice') continue
            const ability = step.next[2].filter(o => o.kind === 'ability'
              && o.card === payment.target.uid && !o.dynamic && o.creditCost === undefined)
            assert.equal(ability.length, 1)
            ability[0].creditCost = payment.amount
          }
        }
      }
      return row
    })],
    ['bound-choices', [477, 480, 1437].map(i => {
      const sample = fixtures[i]
      const game = open(sample)
      const { p, n, picked } = game.decisionState().selection
      const row = pending(decision(i), 'Play', 0, sample, cases[i].ids)
      if (i === 1437) {
        assert.equal(n, 0)
        row.stage.prior = [{ runner: { type: 'asset' } }]
      } else {
        assert.deepEqual(picked, [])
        const sites = Object.keys(p.marks).filter(key => key.startsWith('ice:'))
        assert.equal(sites.length, 1)
        row.stage.instruction = { ScheduledIce: { rez: i === 477, server: sites[0].slice(4) } }
      }
      return row
    })],
    // Reopen the exact question, including any earlier public declaration.
    // A physical breaker may offer a pump and break with an identical
    // printed credit cost. The reference menu includes each mode separately.
    ['resumed-encounters', [199, 205, 249, 355, 1288].map(i => {
      if (i === 355) return decision(i)
      const sample = fixtures[i]
      const game = open(sample)
      const { p } = game.decisionState().selection
      const row = pending(decision(i), 'Play', 0, sample, cases[i].ids)
      row.stage.parent = 'Run'
      if (i === 205) {
        const bids = game.transcript.project('runner').events.filter(e => e.kind === 'psi' && e.uid === p.uid)
        assert.equal(bids.length, 1)
        const [{ corp, runner }] = bids
        row.stage.instruction = { Psi: { corp, runner } }
      } else {
        row.stage.instruction = { Trigger: ({ 199: 'RezzedAgainstThisServer', 249: 'Rezzed', 1288: 'OwnEncounter' })[i] }
      }
      return row
    })],
    ['paid-interactions', paidInteractions.map(([index, resume]) =>
      synchronous(fixtures[index], index, cases[index].expected, material, hash, resume, menu))],
    ['disclosures', disclosures.map(([index, resume]) =>
      synchronous(fixtures[index], index, cases[index].expected, material, hash, resume, menu))],
    ['menus', pendingMenus.map(([index, resume]) =>
      synchronous(fixtures[index], index, cases[index].expected, material, hash, resume, menu))],
    ['runfacts', runEffects.map(([index, resume]) =>
      synchronous(fixtures[index], index, cases[index].expected, material, hash, resume, menu))],
    ['effects', interruptedSettlements.map(([index, resume]) =>
      synchronous(fixtures[index], index, cases[index].expected, material, hash, resume, menu))],
    ['suffixes', [
      ...pendingInstructions.flatMap(([committed, indices]) => indices.map(i => [i, { committed }])),
      [1832, { instruction: { Trigger: 'OwnRunEnded' }, completed: 1 }],
    ].sort(([a], [b]) => a - b).map(([index, resume]) =>
      synchronous(fixtures[index], index, cases[index].expected, material, hash, resume, menu))],
    ['successive', routes(successive, (i, instruction, field) => {
      const row = pending(decision(i), instruction, 0, fixtures[i], cases[i].ids)
      const { selection } = open(fixtures[i]).decisionState()
      if (field === 'stack') row.stage.prior = [{ runner: { area: selection.stack ? 'Stack' : 'Heap' } }]
      else if (field === 'server') row.stage.prior = [{ corpChoice: { MoveTo: selection.server } }]
      else if (field) row.stage.selected = selection[field].uid
      return row
    })],
    ['calculated', calculated.flatMap(([committed, indices]) => indices.map(i =>
      synchronous(fixtures[i], i, cases[i].expected, material, hash, { committed }, menu)))],
    ['obligations', [
      ...obligations.flatMap(([committed, indices]) => indices.map(i => [i, { committed }])),
      ...routes(printed, (i, Printed) => [i, { committed: { Printed } }]),
      ...routes(paidTargets, (i, instruction, select) => [i, { instruction, completed: 0, select }]),
    ].sort(([a], [b]) => a - b).map(([index, resume]) =>
      synchronous(fixtures[index], index, cases[index].expected, material, hash, resume, menu))],
    ['contests', contests.map(i => {
      const g = open(fixtures[i])
      const { p, t } = g.decisionState().selection
      const result = g.transcript.project('runner').events.findLast(event =>
        (event.kind === 'trace' || event.kind === 'psi') && event.id === p.id && event.uid === p.uid)
      const { kind, corp, runner, base, link } = result
      if (kind === 'trace') assert.equal(result.success, base + corp > link + runner)
      const instruction = kind === 'trace' ? { Trace: { base, link, corp, runner } } : { Psi: { corp, runner } }
      const row = pending(decision(i), instruction, 0, fixtures[i], cases[i].ids)
      if (t) row.stage.selected = t.uid
      return row
    })],
    ['closing', routes(closing, (i, instruction, completed) =>
      pending(decision(i), instruction, completed, fixtures[i], cases[i].ids))],
    ['nested', routes(nested, (i, instruction, prior) => {
      const row = pending(decision(i), instruction, 0, fixtures[i], cases[i].ids)
      if (prior !== null) row.stage.prior = [typeof prior === 'boolean' ? { answer: prior } : prior]
      // Wave was rezzed during the approach. The isolated search ends
      // there, before either player passes priority on that ice.
      if (instruction.Trigger === 'RezzedAgainstThisServer') {
        assert.equal(row.route.phase, 'approach-ice')
        row.stage.parent = 'Run'
        for (const answer of row.answers) answer.resumeWindow = row.route.phase
      }
      return row
    })],
    ['accepted', routes(accepted, (i, instruction, prior) => {
      const resume = { instruction, completed: i === 1094 ? 1 : 0 }
      if (prior !== null) resume.accepted = prior
      const row = synchronous(fixtures[i], i, cases[i].expected, material, hash, resume, menu)
      if (followUps.has(i)) {
        const pair = followUps.get(i)
        assert.deepEqual(row.next[2].map(o => o.value), pair)
        for (const o of row.next[2]) o.value = o.value === pair[0]
      }
      return row
    })],
    ['physical', [
      ...[56, 65, 232, 251, 378].map(decision),
      ...routes(encounterRules, (i, instruction, completed) =>
        pending(decision(i), instruction, completed, fixtures[i], cases[i].ids)),
    ].sort((a, b) => a.index - b.index)],
    ['running', routes(duringRun, (i, instruction, completed) =>
      synchronous(fixtures[i], i, cases[i].expected, material, hash, { instruction, completed }, menu))],
    ['staged', routes(staged, (i, instruction, completed) =>
      pending(decision(i), instruction, completed, fixtures[i], cases[i].ids))],
    ['yielding', routes(yielding, (i, instruction, completed) =>
      synchronous(fixtures[i], i, cases[i].expected, material, hash, { instruction, completed }, menu))],
    ['responses', responses.map(decision)],
    ['designations', [619, 626, 969, 1168, 1306].map(decision)],
  ]
}
