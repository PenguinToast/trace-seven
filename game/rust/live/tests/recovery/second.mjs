import { reboot } from './second/reboot.mjs'
import assert from 'node:assert/strict'
import { decision as open } from '../../../../tests/recovery/continuation.mjs'
import { pointTotal } from '../../../../engine/playerStats.ts'
import { answerQuestion } from '../../../../engine/effects.ts'

// The isolated generator yields before the legacy score cache refresh.
// Keep the historical answer digest and compare live totals using the
// same scoring rules over each physical score pile.
function scoring(row, sample, material) {
  const fresh = open(sample)
  const before = material(fresh)
  for (const side of ['corp', 'runner']) {
    const points = pointTotal(fresh, fresh[side])
    if (points !== before[side][3]) row[side === 'corp' ? 'points' : 'runnerPoints'] = points
    for (const a of row.answers) {
      const game = open(sample)
      answerQuestion(game.current, a.pick)
      const after = pointTotal(game, game[side])
      if (points !== after || a.delta[side]) {
        a.delta[side] ??= material(game)[side]
        a.delta[side][3] = after
      }
    }
  }
}

// An isolated stack sort previously deferred the whole permutation.
// Native saves move the selected prefix immediately. The one remaining
// copy is forced, so compare that terminal order directly.
function arrange(row, sample, material) {
  const menu = actions => {
    assert.equal(new Set(actions.map(a => a.id)).size, actions.length)
    return actions.map(a => ({ kind: 'choice', id: a.id }))
  }
  for (const a of row.answers) {
    const g = open(sample)
    const chosen = row.actions[a.pick]
    const at = g.runner.deck.findIndex(p => p.id === chosen.id && (!chosen.card || p.uid === chosen.card))
    assert.ok(at >= 0 && at < row.actions.length)
    if (at) {
      g.runner.deck.unshift(g.runner.deck.splice(at, 1)[0])
      a.delta['runner.deck'] = material(g)['runner.deck']
    }
    if (a.next?.[2].length === 1) {
      assert.equal(a.next[2][0].id, g.runner.deck[1].id)
      delete a.next
    } else if (a.next) {
      a.next[2] = menu(a.next[2])
    }
  }
  row.actions = menu(row.actions)
}

// Each entry selects the original archived index, an optional native
// continuation adapter, and any suspended printed trigger or ability.
const groups = {
  interfaces: [
    [984, 'break'],
    [987, 'pump'],
    [989, { trigger: 'EncounterEndedAfterBreak' }],
    [991, { trigger: 'PassedIce' }],
    [1216, 'subtype'],
    [1231, { trigger: 'FirstStealthSpend' }],
    [1234, { trigger: 'RunStarted' }],
    [1286, 'extra'],
    [1293, 'adjacent'],
    [1405, 'host'],
    [1432, 'boost'],
    [1469, { trigger: 'SuccessfulRun' }],
    [1474, 'virus'],
    [1513, { trigger: 'TurnStarted' }],
    [1538, { trigger: 'EncounteredIce' }],
  ],
  rows: [
    [1005, 'trash-program'],
    [1014, 'jack'],
    [1015],
    [1018, 'stack'],
    [1235],
    [1482, 'derez-exit'],
    [1485, 'choose-target'],
    [1486],
    [1487, 'choose-first'],
    [1500, 'shuffle'],
    [1501],
    [1509, 'damage-end'],
    [1512, 'pay-or-access'],
    [1518, 'choose-first'],
    [1529, 'split'],
    [1532, 'extra-rows'],
    [1541],
    [1550, 'place'],
  ],
  access: [
    [994, 'instead'],
    [1182, { trigger: 'FirstArchivesSuccess' }],
    [1212, 'pair'],
    [1229, 'instead'],
    [1262, 'protect'],
    [1303, { trigger: 'AccessedInstalled' }],
    [1307, 'host-agenda'],
    [1363, 'shuffle-root'],
    [1375, 'follow-up', { trigger: 'LeftTrashableCard' }],
    [1382, 'hq'],
    [1461, 'archives-access', { trigger: 'BeforeArchivesAccess' }],
    [1490, 'prize'],
    [1534, { trigger: 'FirstRemoteBreachEndedWithoutSteal' }],
  ],
  routes: [
    [1221, 'route'],
    [1249, 'passed'],
    [1258, { ability: 0 }],
    [1269, 'route'],
    [1278, 'derez'],
    [1383, 'intercept'],
    [1391, 'pile'],
    [1414, 'new-ice'],
    [1444, 'exit'],
    [1450, 'used-program'],
    [1505, 'exit'],
    [1506, 'approach-ice'],
    [1514, 'exit'],
  ],
  rig: [
    [1162, { trigger: 'OpeningStack' }],
    [1177, 'guard'],
    [1180, { trigger: 'TurnStarted' }],
    [1183, 'prepared'],
    [1190, 'hurt'],
    [1201, 'cancel'],
    [1238, { trigger: 'FirstRunnerInstall' }],
    [1270, { trigger: 'AfterFirstEvent' }],
    [1277, 'heap'],
    [1310, 'prepared'],
    [1325, 'spend'],
    [1333, { trigger: 'DiscardEnded' }],
    [1401, 'stored'],
    [1470, { ability: 0 }],
  ],
  piles: [
    [1197, 'arrange'],
    [1213, 'arrange'],
    [1215, 'arrange'],
    [1217, 'arrange'],
    [1241, { trigger: 'Scored' }],
    [1254, 'trash-rd'],
    [1255, 'ordered-rd'],
    [1304, { ability: 0 }],
    [1446, 'stack-archives'],
    [1465, 'bottom'],
    [1553, { trigger: 'TrashedRezzed' }],
    [1562, 'bottom-hq'],
  ],
  corp: [
    [998, 'amount'],
    [1260, { trigger: 'DiscardEnded' }],
    [1280],
    [1285, 'site'],
    [1315, 'waive'],
    [1392, 'discount'],
    [1457],
    [1479, 'advances'],
    [1502, 'transfer'],
    [1503, 'transfer'],
    [1504, { ability: 0 }],
    [1523, { ability: 0 }],
    [1540, { ability: 0 }],
    [1547],
  ],
}

function pileQuestion(row, game, selection, fixtures, material) {
  const { index } = row
  if (index === 1241) for (const a of row.answers) {
    if (a.next?.[2].at(-1).mode === 'decline') a.next[2][a.next[2].length - 1] = { kind: 'choice', answer: false }

    if (row.actions[a.pick].answer) a.information.seats[0].looks = game.corp.deck.slice(0, 7).map(p => ['corp', p.id])
  }
  if ([1254, 1255].includes(index)) {
    if (index === 1255) {
      const deck = game.corp.deck
      deck.splice(0, 6, ...selection.remaining, ...selection.trash)
      row.secondMigrate = { source: selection.p.uid, trash: selection.trash.map(t => t.uid), deck: material(game)['corp.deck'] }
      for (const a of row.answers) {
        const clone = open(fixtures[index])
        const cards = selection.remaining.slice()
        cards.unshift(cards.splice(a.pick, 1)[0])
        clone.corp.deck.splice(0, 6, ...cards, ...selection.trash)
        a.delta['corp.deck'] = material(clone)['corp.deck']
      }
    }
    const physical = o => {
      const matches = game.corp.deck.slice(0, 6).filter(p => p.id === o.id)
      assert.equal(matches.length, 1)
      return { kind: 'select', id: o.id, card: matches[0].uid }
    }
    if (index === 1255) row.actions = row.actions.map(physical)
    for (const a of row.answers) if (index === 1254 && a.pick === 6 || index === 1255) {
      a.next[2] = a.next[2].map(physical)
      const top = game.corp.deck.slice(0, index === 1255 ? 5 : 6)
      if (index === 1255) continue
      a.information.seats[0].looks = top.map(p => ['corp', p.id])
    }

    delete row.stage
    for (const opts of [row.actions, ...row.answers.map(a => a.next?.[2])]) for (const o of opts ?? []) if (o.mode === 'decline') { delete o.mode; o.answer = false }
  }
}

// An active legacy trigger holds already scheduled siblings. Restore
// each by copy and subject, including observers on a different card.
function remaining(row, active, source, game) {
  const { index } = row
  if ([1238, 1307, 1469, 1538].includes(index)) {
    const events = {
      hayley_kaplan_universal_scholar: 'FirstRunnerInstall',
      off_campus_apartment: 'HostedCardInstalled',
      power_to_the_people: 'DelayedAgendaAccess',
      musaazi: 'SuccessfulRun',
      engolo: 'EncounteredIce',
    }
    const remaining = active.at(-1).state.remaining.list.map(({ card, target }) => {
      const trigger = events[card.id]
      assert(trigger)
      return { source: card.uid, trigger, subject: target?.uid, completed: 0 }
    })
    if (index === 1307) row.gain = remaining[0]
    else row.stage.remaining = remaining
    if (index === 1538) for (const a of row.answers) if (row.actions[a.pick].answer) {
      for (const seat of a.information.seats) seat.choices.push({ id: source.id, source: source.uid, card: game.run.ice.uid, valueMessage: { key: 'barrier' } })
    }
  }
}

function payments(row, game, selection, source, material) {
  const { index } = row
  if ([1502, 1503, 1540].includes(index)) {
    const state = material(game)
    const migrate = row.secondMigrate = { source: source.uid }
    if (index === 1540) {
      const locks = row.answers.map(a => a.information.seats[0].choices[0])
      assert.ok(locks.every(x => x.id === 'dedication_ceremony' && x.card === locks[0].card && x.source === locks[0].source))
      migrate.lock = locks[0]
      migrate.pay = 2
      state.corp[1] -= migrate.pay
      migrate.delta = { corp: state.corp }
    } else {
      migrate.advancements = source.counters.advancement
      const root = state.servers.find(s => s[0] === source.server)[2]
      const n = root.findIndex(p => p[0] === source.id)
      assert.ok(n >= 0)
      root.splice(n, 1)
      state['corp.discard'].push(source.id)
      migrate.delta = { servers: state.servers, 'corp.discard': state['corp.discard'] }
    }
  }
  if (index === 1502) for (const a of row.answers) {
    assert(!a.delta.servers)
    a.delta.servers = row.secondMigrate.delta.servers.filter(t => t[0] !== source.server)
  }
  if (index === 1504) {
    const state = material(game)
    const root = state.servers.find(s => s[0] === source.server)[2]
    const p = root.find(p => p[0] === source.id)
    assert.equal(p[6], 3)
    p[6]--
    row.secondMigrate = { source: source.uid, power: 1, delta: { servers: state.servers } }
  }

  // The host has already left play when this install menu appears.
  // Check both the cost and resulting mandatory draw before picking.
  if (index === 1183) {
    const top = game.runner.deck.shift()
    row.secondMigrate = { held: source.uid, id: source.id, deck: material(game)['runner.deck'], draw: top.id }
  }
  if (index === 1277) {
    const [target] = selection.targets
    row.secondMigrate = { victim: target.uid, id: target.id }
    row.answers[0].delta['runner.discard'] = material(game)['runner.discard']
  }
  if (index === 1310) {
    row.secondMigrate = { source: source.uid, discount: selection.t.uid }
  }
}

function aftermath(row, sample, selection) {
  const { index } = row
  // Isolated effects stop before traversal of the next outer window.
  // The old Run kept its coordinates even after setting ended=true.
  if ([1014, 1018, 1444, 1482, 1500, 1505, 1514, 1532].includes(index)) for (const a of row.answers) {
    const next = open(sample)
    answerQuestion(next.current, a.pick)
    a.second = 'end-window'
    a.ended = next.run.ended
  }
  if ([984, 987, 1474].includes(index)) for (const a of row.answers) {
    const next = open(sample)
    answerQuestion(next.current, a.pick)
    a.second = 'interface'
    a.broken = next.run.subs.map(sub => sub.broken)
    if ([987, 1474].includes(index)) {
      const target = next.rig.find(c => c.uid === selection.p.uid)
      a.strength = { source: target.uid, value: next.strength(target) }
    }
  }
  if (index === 1216) for (const a of row.answers) {
    const next = open(sample)
    const { selection: { p, t } } = next.decisionState()
    answerQuestion(next.current, a.pick)
    a.second = 'run-subtype'
    a.source = p.uid
    a.ice = t.uid
    a.used = p.marks.used === next.serial
    a.granted = Object.keys(next.run.flags)
      .filter(k => k.startsWith('runType:') && k.endsWith(':' + t.uid))
      .map(k => k.split(':')[1])
    assert.deepEqual(a.granted, a.used ? [row.actions[a.pick].value] : [])
  }
  if (index === 1534) row.answers[0].second = 'jackpot'
  if (index === 1229) for (const a of row.answers) if (a.pick !== 0) { a.second = 'nested'; a.parent = row.route.run }

  if (index === 1303) {
    row.secondMigrate = { directAccess: row.standalone.run }
    for (const a of row.answers) a.second = 'direct'
  }
  if ([1015, 1512].includes(index)) for (const a of row.answers) {
    if (a.next) { a.second = 'nested'; a.parent = row.route.run }
  }
  if (index === 1541) for (const a of row.answers) a.second = 'displaced'
  if (index === 1501) for (const a of row.answers) {
    if (row.actions[a.pick].mode === 'score') a.second = 'displaced'
    else { assert.equal(row.actions[a.pick].mode, 'end'); a.delta.run = null }
  }
}

// Only the top-level step lives in the common adapter. Some old questions
// store an inline continuation for a partially completed nested effect.
function resume([index, ...resume], { visibility, continuation, capture, fixtures, material }) {
  visibility.add(index)
  const sample = fixtures[index]
  const game = open(sample)
  const { selection, active } = game.decisionState()
  const source = selection.p ?? active.at(-1)?.state.p ?? active[0]?.state.p
  const tag = resume.find(value => typeof value === 'string')
  const stage = resume.find(value => typeof value === 'object')
  let row
  if ([1505, 1514, 1180, 1216, 1444].includes(index)) {
    row = capture(index)
    const { run } = game
    if (run) row.route = {
      run: [run.server, run.position, run.credits], phase: run.phase,
      ice: run.ice?.uid, source: run.source?.uid,
      rows: run.subs.map(s => [!!s.broken, !!s.fired])
    }
  } else row = continuation(index)
  if (!row.paths && ![994, 1182, 1221, 1234, 1269, 1383].includes(index)) row.manual = true
  if (tag) row.second = tag
  if (stage) {
    const instruction = stage.trigger ? { Trigger: stage.trigger } : { Ability: stage.ability }
    row.stage = { source: source.uid, instruction }
    if ([1182, 1234, 1375, 1461].includes(index)) row.stage.parent = 'Run'
    if ([1238, 1375, 1461].includes(index)) row.stage.subject = selection.t.uid
    if (index === 991) row.stage.subject = row.route.ice
    if (index === 1303) {
      row.stage.parent = 'Access'
      row.standalone = { run: row.route.run }
      delete row.route
    }
    if (index === 1304) row.stage.completed = 1
    if (index === 1461) row.stage.finish = true
    if (index === 1375) row.route.access = selection.t.uid
  }
  if (index === 1235) for (const a of row.actions) a.value = 'sub/' + row.route.ice + '/' + a.value
  if ([1414, 1450].includes(index)) row.route.successful = game.run.successful
  if ([1201, 1280, 1457, 1479, 1501, 1523, 1534, 1547].includes(index)) scoring(row, sample, material)
  if (tag === 'arrange') arrange(row, sample, material)
  if ([1278, 1479].includes(index)) row.amount = source.marks.x
  remaining(row, active, source, game)
  payments(row, game, selection, source, material)
  pileQuestion(row, game, selection, fixtures, material)
  aftermath(row, sample, selection)
  if (index === 1260) {
    // Keep every historical answer. Live Azmari offers all card
    // types, including six introduced after this recording.
    const declined = row.actions.pop()
    assert.equal(declined.value, 'decline')
    row.actions.push(...['asset', 'ice', 'operation', 'upgrade', 'agenda', 'identity'].map(value => ({ kind: 'choice', value })), declined)
    for (const a of row.answers) if (a.pick === 4) a.pick = row.actions.length - 1
  }
  if (index === 1249) row.secondMigrate = { last_passed: game.servers.flatMap(s => s.ice.filter(p => game.flags['passedRun:' + p.uid] === game.flags.runs).map(p => p.uid)) }
  if (index === 1258) row.secondMigrate = { ice_rezzed_this_turn: game.servers.flatMap(s => s.ice.filter(p => p.marks.iceRezzedTurn === source.marks.used).map(p => p.uid)) }
  if (index === 998) row.actions = row.actions.map(o => ({ kind: 'choice', value: o.mode }))

  if (index === 1162) for (const a of row.answers) {
    // The abandoned directive is not installed. The other two enter
    // the rig at the first turn boundary in the current implementation.
    a.second = 'directives'
    a.seed = sample.match.seed
    a.staged = a.delta.rig
    delete a.delta.rig
  }
  if (index === 1270) row.secondMigrate = { eventPlayed: true }
  if (index === 1234) row.movement = true
  // Reclaim must install a legal target after paying both trash costs.
  if (index === 1470) for (const a of row.answers) if (a.next) assert.equal(a.next[2].pop().mode, 'decline')
  if (index === 1363) for (const a of row.answers) if (a.delta.servers) {
    a.delta.servers = a.delta.servers.filter(([site, ice, root]) => site !== game.run.server || ice.length || root.length)
  }
  if (index === 1513) for (const a of row.answers) if (a.pick === 0) a.next = ['runner', 'choice', game.rig.slice(0, 2).map(p => ({ kind: 'choice', card: p.uid, id: p.id }))]
  if (index === 1190) {
    const copy = game.rig.find(c => c.uid === selection.origin.slot)
    assert.equal(copy.id, 'titanium_ribs')
    row.source = copy.uid
  }

  if (index === 1382) { row.source = game.corp.identity.uid; row.total = selection.total }
  if (index === 1414) row.tracked = [game.run.ice.uid]
  if (index === 1450) row.tracked = game.rig.filter(p => game.run.flags['used:' + p.uid]).map(p => p.uid)
  if ([1307, 1262].includes(index)) row.target = selection.t.uid
  if (index === 1333) {
    const [program] = game.rig.filter(p => p.marks.wu)
    row.secondMigrate = { expiring: program.uid }
  }
  if (index === 1285) row.actions = [...game.servers.slice(3).map(s => s.id), 'new'].map(value => ({ kind: 'choice', server: value, value }))
  if (index === 1391) row.actions = ['stack', 'heap', 'decline'].map(value => ({ kind: 'choice', value }))
  if (index === 1269) {
    const keys = Object.keys(source.marks).filter(k => k.startsWith('boost:'))
    assert.equal(keys.length, 1)
    row.boost = keys[0].slice(6)
  }
  if (index === 1490) {
    row.target = game.corp.deck[0].uid
    row.actions = row.actions.map(a => ({ kind: 'choice', value: a.value === 'gain' }))
  }

  if ([1216, 1229].includes(index)) row.actions[0].value = false
  return row
}

export function second(context) {
  return Object.entries(groups).map(([name, entries]) => ['second-' + name, entries.map(item => resume(item, context))]).concat([reboot(context)])
}
