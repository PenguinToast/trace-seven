// Restore the caller of an interrupted question. Direct access resumes
// the accessed card, while a breach still owes its cleanup even when the
// stolen card was the last card in the remote.
import assert from 'node:assert/strict'
import { decision as open } from '../../../../tests/recovery/continuation.mjs'

const routes = [
  ['Run', 'Stolen', [238, 239, 243, 246, 265]],
  ['Run', 'FirstBadPublicity', [303]],
  ['EndTurn', 'DiscardEnded', [328, 329]],
  [null, 'AfterDividend', [460, 462]],
  ['Access', 'AccessedOutsideArchives', [617]],
  ['FirstTurn', 'Setup', [769]],
  ['Access', 'Accessed', [846, 861, 866, 880, 917, 922, 1264, 1471]],
  [null, 'Scored', [872, 1244]],
  [null, 'RevealedFace', [905]],
  [null, 'FirstIceRezzed', [926]],
  [null, 'Stolen', [1472]],
]

function freeInstall(row) {
  for (const path of row.paths) {
    if (!row.actions[path[0].pick].answer) continue
    const cards = path[0].next[2]
    if (row.index === 328) {
      // legacyRDSearch permitted a shuffle without selecting a card.
      // Neither recorded path took that option. Preserve both complete
      // paths and check the current mandatory selection of every R&D card.
      assert.deepEqual(JSON.parse(JSON.stringify(cards.pop())), { kind: 'choice', mode: 'decline' })
    }
    const { card, id } = cards[path[1].pick]
    for (const target of path.at(-2).next[2]) {
      assert.equal(target.kind, 'choice')
      assert.ok(target.server)
      Object.assign(target, { kind: 'play', card, id })
    }
  }
}

function secretFace(row, source) {
  assert.deepEqual(row.actions.map(a => a.value), [0, 1, 2])
  for (const a of row.actions) a.value++
  for (const [first] of row.paths) {
    const [corp, runner] = first.information.seats
    assert.deepEqual(runner.choices, [])
    assert.equal(corp.choices.length, 1)
    const { id, valueMessage } = corp.choices[0]
    const face = row.actions[first.pick].value
    assert.equal(id, source.id)
    assert.equal(valueMessage.key, '@card')
    assert.equal(valueMessage.args[0], source.card.faces[face - 1].title)
    // The wire now includes the same structured identity as the picker.
    Object.assign(valueMessage.args, { id, face })
  }
}

function replies(row) {
  for (const menu of [row.actions, ...(row.answers ?? []).map(a => a.next?.[2])]) {
    if (!menu) continue
    if ([872, 926, 1244, 1472].includes(row.index)) {
      for (const action of menu) {
        if (action.mode !== 'decline') continue
        delete action.mode
        action.answer = false
      }
    }
    if ([846, 880, 1264].includes(row.index) && menu[0]?.value !== undefined) {
      const pair = row.index === 1264 ? ['tag', 'points'] : ['damage', 'agenda']
      assert.deepEqual(menu.map(a => a.value), pair)
      for (const action of menu) action.value = action.value === pair[0]
    }
  }
}

export function interruptedReplies(decision, fixtures) {
  return routes.flatMap(([parent, event, indices]) => indices.map(index => {
    const row = decision(index)
    const { selection, active } = open(fixtures[index]).decisionState()
    const { p, t, amount } = selection
    if (!row.owner.startsWith('/')) assert.equal(p.id, row.owner.split('/')[0])
    const stage = row.stage = { source: p.uid, instruction: { Trigger: event } }
    if (parent) stage.parent = parent
    if (parent === 'Run') {
      assert.equal(active[0].owner.mechanic, 'breach-server')
      assert.equal(row.route.phase, 'breach')
      if (event === 'Stolen') assert.equal(active.at(-1).state.event, 'steal')
    }
    if (parent === 'Access') assert.equal(active[0].owner.mechanic, 'access-card')
    if (parent === 'EndTurn') freeInstall(row)
    if (event === 'AfterDividend') stage.instruction = event
    if (index === 265) stage.completed = 1
    if (index === 769) secretFace(row, p)
    if (index === 866) stage.selected = t.uid
    if (index === 880) stage.instruction = { AfterPayment: amount }
    if (index === 905) {
      assert.equal(row.owner.split('/')[1], 'greenhouse-target')
      stage.instruction = { RevealedFace: 3 }
    }
    if (index === 926) stage.subject = t.uid
    if (index === 1244) stage.prior = [{ answer: true }]
    replies(row)
    return row
  })).sort((a, b) => a.index - b.index)
}

// A captured ordinal refers to this exact board and chosen ICE. Convert
// it once to an explicit server and installation position.
function slots(game, ice, menu) {
  const choices = game.installServers(ice).flatMap(({ id }) => {
    const outer = game.servers.find(s => s.id === id)?.ice.length ?? 0
    return Array.from({ length: outer + 1 }, (_, position) => [id, position])
  })
  assert.equal(choices.length, menu.length)
  for (const [i, option] of menu.entries()) {
    assert.equal(option.value, i)
    option.value = choices[i]
  }
}

export function paidQuestions(decision, fixtures) {
  return [809, 910, 956, 958, 1250, 1358, 1367, 1443, 1449, 1456].map(index => {
    const row = decision(index)
    const game = open(fixtures[index])
    const { selection } = game.decisionState()
    const { p, t, n } = selection
    assert.equal(p.id, row.owner.split('/')[0])
    const stage = row.stage = { source: p.uid }
    if (index <= 1250) {
      const counter = index === 809 ? 'virus' : index === 1250 ? 'power' : 'advancement'
      const amount = n ?? selection.count ?? selection.max ?? selection.cards.length
      assert.ok(game[p.card.side].discard.includes(p))
      stage.instruction = { CashOut: { counter, amount } }
      if (index === 958) {
        assert.equal(selection.cards.length, 1)
        stage.selected = selection.cards[0].uid
      }
    } else if (index <= 1367) {
      stage.instruction = { Ability: 0 }
      if (t) {
        stage.selected = t.uid
        slots(game, t, row.actions)
      } else {
        for (const fork of row.answers) {
          const chosen = row.actions[fork.pick].card
          const ice = [...game.corp.hand, ...game.corp.discard].find(p => p.uid === chosen)
          slots(game, ice, fork.next[2])
        }
      }
    } else {
      // The destination question counts only the installs *after* this
      // one. Stage the previous selection without repeating the payout.
      const left = n + Number(Boolean(t))
      stage.instruction = { InstallQuota: { left, draw: index === 1443 } }
      if (t) stage.selected = t.uid
    }
    return row
  })
}

// The original picker sometimes combines accepting prevention and choosing
// what to trash. Reopen the same picker after that cost-free routing step.
export function protectionQuestions(decision, fixtures) {
  return [582, 603, 707, 780, 782, 1155, 1156, 1159, 1160, 1163, 1312].map(index => {
    const row = decision(index)
    const game = open(fixtures[index])
    const { selection: { p }, active } = game.decisionState()
    assert.equal(row.owner.split('/')[0], p.id)
    const stage = row.stage = { source: p.uid, instruction: 'Protection' }
    if (index === 1163) {
      assert.equal(active[0].owner.mechanic, 'access-card')
      stage.parent = 'Access'
    }
    if (index === 780 || index === 1159) stage.prior = [{ answer: true }]
    if (index === 603) {
      assert.equal(game.flags.incomingTags, 1)
      assert.deepEqual(row.actions.map(a => a.mode), [0, 1])
      // A two-button question is below the threshold for an amount picker.
      assert.ok(row.actions.every(a => a.amount === undefined))
    }
    return row
  })
}

// A decision on top of a simultaneous window does not consume its peers.
// Recover each remaining trigger from its physical copy and retain the
// choice of order if the runner still has more than one to resolve.
export function simultaneous(decision, fixtures) {
  const events = {
    turnStart: 'TurnStarted', turnEnd: 'DiscardEnded', score: 'Scored',
    draw: 'FirstCorpDraw', cardDrawn: 'CorpCardDrawn', fullBreak: 'FirstFullBreakObserved',
  }
  return [
    168, 196, 197, 204, 211, 218, 338, 380, 412, 801, 814, 815,
    816, 839, 867, 921, 937, 974, 1551, 1561,
  ].map(index => {
    const game = open(fixtures[index])
    const row = decision(index)
    const { selection: { p, t }, active } = game.decisionState()
    const trigger = active.find(f => f.owner.mechanic === 'trigger')
    const { event, list, opposing } = trigger.state.remaining
    const pending = [...list, ...opposing]
    assert.ok(pending.length)
    const parent = { 338: 'AgendaScored', 974: 'CorpCardDrawn', 1561: 'FirstFullOuterBreak' }
    const current = parent[index] ?? events[event]
    assert.ok(current)
    const stage = row.stage = {
      source: p.uid,
      instruction: { Trigger: current },
      remaining: pending.map(({ card, trigger, target, requiresActive }) => {
        assert.ok(events[trigger])
        const tail = { source: card.uid, trigger: events[trigger], completed: 0 }
        if (target) tail.subject = target.uid
        if (requiresActive === false) tail.detached = true
        return tail
      }),
    }
    if (index === 204) stage.parent = 'MandatoryDraw'
    if (index === 211) stage.prior = [{ answer: true }]
    if (index === 815) stage.prior = [{ runner: { confirm: true } }]
    if (index === 974) stage.subject = t.uid
    if (index === 1551) {
      // Current rules require revealing the recovered operation. Retain
      // the original receipt, and check exactly the selected print for both
      // viewers on success, with no disclosure on decline.
      assert.ok(game.legacyChoices)
      for (const answer of row.answers) {
        const { id } = row.actions[answer.pick]
        for (const seat of answer.information.seats) {
          assert.equal(seat.revealed.length, 0)
          if (id) seat.revealed.push(id)
        }
      }
    }
    return row
  })
}

// Keep the paid-for run in place. Some isolated samples deliberately open
// the printed replacement in an encounter, without an enclosing breach.
export function runQuestions(decision, fixtures) {
  return [
    180, 288, 323, 627, 674, 693, 854, 902, 914, 968,
    1220, 1329, 1337, 1348, 1381, 1429, 1458, 1459, 1804,
  ].map(index => {
    const game = open(fixtures[index])
    const { selection, active } = game.decisionState()
    const row = decision(index)
    const source = game.run.source
    assert.equal(source.id, row.owner.split('/')[0])
    const stage = row.stage = { source: source.uid, instruction: { Run: 'BeforeBreach' } }
    if (active[0]?.owner.mechanic === 'play') stage.finish = true
    if (row.route.phase === 'approach-server') {
      stage.instruction.Run = 'Redirect'
      for (const answer of row.answers ?? []) {
        const decline = answer.next?.[2]?.[0]
        if (decline?.value === 'decline') decline.value = false
      }
    } else if (row.route.phase === 'run-end') {
      assert.equal(active.at(-1).state.event, 'runEnd')
      assert.equal(game.run.successful, true)
      row.route.successful = true
      const archived = Object.keys(source.marks).filter(key => !['playing', 'resolving'].includes(key))
      stage.instruction.Run = { End: { rd: selection.n ?? 0, archived } }
      stage.parent = 'Run'
    } else if (active.length) {
      assert.equal(active.at(-1).state.event, 'replaceBreach')
      assert.equal(row.route.phase, 'success')
      stage.parent = 'Run'
      if (index === 323) {
        // The HQ sample is already drawn. Recover those physical cards,
        // never sample a second time at the advanced random cursor.
        stage.instruction.Run = 'Sampled'
        for (const path of row.paths) for (const step of path) {
          const options = step.next?.[2]
          if (!options?.some(option => option.value)) continue
          assert.deepEqual(options.map(option => option.value), ['top', 'bottom'])
          for (const option of options) option.value = option.value === 'top'
        }
      }
      if (index === 693 || index === 902) stage.prior = [{ answer: true }]
      if (index === 854) stage.selected = selection.t.uid
    } else {
      assert.equal(row.route.phase, 'encounter-ice')
    }
    return row
  })
}

// Recover a previous target by its physical piece, never by position in
// the old action menu. Earlier bids and purchases that actually paid are
// already reflected in the frozen balances and must not be charged again.
export function routedChoices(decision, fixtures) {
  const triggers = {
    12: 'SuccessfulRunAfterActivation', 69: 'TurnStarted', 312: 'SuccessfulRun',
    410: 'Scored', 432: 'SuccessfulCentral', 441: 'EncounteredHere', 952: 'FirstHqSuccess',
    1287: 'TurnStarted', 1353: 'SuccessfulRun', 1364: 'FirstCorpInstall',
    1416: 'ServerReached', 1420: 'FirstHqSuccess',
  }
  return [
    12, 69, 82, 224, 312, 339, 410, 432, 441, 692, 804,
    952, 1256, 1273, 1287, 1353, 1364, 1416, 1420, 1493, 1743, 1769,
  ].map(index => {
    const game = open(fixtures[index])
    const { selection, active } = game.decisionState()
    const { p, t, firstIce, subroutineNumber } = selection
    const row = decision(index)
    const source = p ?? active[0].state.p
    const initial = triggers[index] ? { Trigger: triggers[index] } :
      [224, 804, 1256].includes(index) ? { Ability: 0 } : 'Play'
    const stage = row.stage = { source: source.uid, instruction: initial }
    if (active[0]?.owner.mechanic === 'play' && index !== 1273) stage.finish = true
    if (active.some(frame => ['run', 'encounter'].includes(frame.owner.mechanic))) stage.parent = 'Run'
    if (index === 69) stage.parent = 'MandatoryDraw'
    if (index === 82) {
      assert.equal(selection.subtype, 'connection')
      stage.prior = [{ answer: false }, { answer: true }]
    }
    if (index === 224) stage.selected = selection.outgoing.uid
    if (index === 339) stage.instruction = { Purchase: selection.amount }
    if (index === 410 || index === 432) stage.previous_pick = firstIce.uid
    if (index === 441) {
      stage.subject = t.uid
      stage.prior = [{ corpChoice: { Subroutine: subroutineNumber - 1 } }]
    }
    if (index === 692) stage.prior = [{ runner: { assign: selection.server } }]
    if (index === 804 || index === 1256) stage.previous_pick = t.uid
    if (index === 1273) stage.instruction = 'AfterGuess'
    if ([1353, 1364, 1416, 1420].includes(index)) stage.prior = [{ answer: true }]
    if (index === 1364) stage.subject = t.uid
    if (index === 1420) stage.prior.push({ runner: { subtype: selection.type } })
    if ([1353, 1416, 1493].includes(index)) stage.selected = t.uid
    if (index === 1493) {
      assert.deepEqual(row.actions.map(a => a.value), ['yes', 'no'])
      for (const answer of row.actions) answer.value = answer.value === 'yes'
    }
    if (index === 1769) stage.instruction = 'PaidSearch'
    return row
  })
}
