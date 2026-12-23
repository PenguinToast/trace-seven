// Test-only import. The existing archive authenticates each fork. Identify
// the callers it suspended by their original copies, not by today's menu.
import assert from 'node:assert/strict'
import { cardTypeLabels } from '../../../../engine/cards/shared/typeChoices.ts'
import { outsidePumps } from '../../../../engine/breakers.ts'
import { decision as open, openBoundary, inputId, applyUninterrupted } from '../../../../tests/recovery/continuation.mjs'

const windows = [
  [7, 'action-end', 'CorpActionPhaseEnded'],
  [8, 'end-window'],
  [11, 'pass', 'Played'],
  [32, 'live', 'Scored'],
  [46, 'live', 'Scored'],
  [138, 'start'],
  [173, 'action-end', 'FirstTag'],
  [207, 'start'],
]

const payments = [
  [10, 'host'],
  [13, 'host'],
  [14, 'trade'],
  [15, 'grip'],
  [17, 'memory'],
  [19, 'score'],
  [21, 'variable'],
  [76, 'play'],
]

const operations = [
  [35, 'stage', 'ability'],
  [113, 'search', 'Played'],
  [158, 'stage', 'play', 1],
  [159, 'type', 'play'],
  [161, 'shuffle', 'play'],
  [174, 'live', 'play', 1],
  [176, 'mandate', 'play', 1],
  [181, 'live', 'play', 1],
  [185, 'stage', 'Played', 1],
  [186, 'mark', 'play', 2],
]

const reactions = [
  [120, 'stage', 'TrashedOwnRezzed'],
  [134, 'gain', 'FirstTagRemoved'],
  [144, 'stage', 'TrashedOwnRezzed'],
  [170, 'damage', 'TrashedOwnRezzed'],
  [172, 'place', 'TrashedOwnRezzed'],
  [177, 'live', 'FirstCore'],
  [193, 'damage', 'TrashedOwnRezzed'],
  [231, 'stage', 'TrashedOwnRezzed'],
  [240, 'stage', 'TrashedOwnRezzed'],
  [250, 'live', 'FirstGripOrStackTrash'],
  [254, 'live', 'FirstGripOrStackTrash'],
]

const routes = [
  [183, 'rez'],
  [195, 'rez'],
  [247, 'steal'],
  [248, 'pay-grip'],
]

const commitments = [
  [24, 'ability'], [28, 'toll'], [74, 'over'], [125, 'aside'],
  [156, 'reserve', 'ability'], [228, 'heap', 'GripOrDeckTrash'], [236, 'run-over'],
]

const encounters = [
  [45, 'pump'], [190, 'through'], [191, 'interrupt'], [230, 'toll-row'],
  [234, 'through'], [262, 'credit-row'], [267, 'draw-sub'],
  [268, 'stage', 'RezzedAgainstThisServer'], [278, 'break'],
]

const breaches = [
  [105, 'stage', 'FirstRunStarted'], [118, 'success', 'FirstSuccessfulRun'],
  [242, 'install'], [244, 'include'], [277, 'prior-ice'],
]

function caller(g, i, event, completed) {
  const { selection, active } = g.decisionState()
  const fromPlay = active[0]?.owner.mechanic === 'play'
  const p = selection.p ?? active[0]?.state.p
  const stage = {
    source: p.uid,
    instruction: event === 'play' ? 'Play' : event === 'ability' ? { Ability: 0 } : { Trigger: event },
    completed,
  }
  if (fromPlay) stage.finish = true
  if (g.run) stage.parent = 'Run'
  if ([177, 250].includes(i)) stage.play_tail = { After: 1 }
  if (event === 'TrashedOwnRezzed') {
    stage.subject = (selection.t ?? active[0].state.p).uid
    if (i === 144) stage.prior = [{ answer: true }]
    if ([193, 231, 240].includes(i)) stage.parent = 'MandatoryDraw'
    const tail = { source: stage.subject, detached: true }
    if ([120, 144].includes(i)) stage.remaining = [{ ...tail, ability: 0, completed: 0 }]
    if ([231, 240].includes(i)) stage.remaining = [{
      ...tail, trigger: i === 231 ? 'Emptied' : 'TurnStarted', completed: 1,
    }]
  }
  return stage
}

// Modern timing exposes paid boosts in every paid window. Rebuild the
// missing legal offers from the reference engine's typed pump options.
function exposePumps(row, fixture) {
  for (const path of row.paths) {
    const { game } = openBoundary(fixture)
    for (const step of path) {
      const rank = game.menu().findIndex((_, k) => inputId(game, k) === step.token)
      assert(rank >= 0)
      applyUninterrupted(game, game.wireKey(rank))
      const phase = step.next?.[1]
      // Combined movement is a paid window. The standalone jack-out
      // prompt is not. A separate approach window follows that prompt.
      const combined = row.index !== 105
      if (!['approach-ice', 'approach-server'].includes(phase) && !(phase === 'movement' && combined)) continue
      const menu = step.next[2]
      for (const { kind, card, id } of outsidePumps(game, 'expiring')) {
        assert.equal(kind, 'ability')
        assert(card && id)
        if (!menu.some(o => o.kind === kind && o.card === card)) menu.push({ kind, card, id })
      }
    }
  }
}

// These two orders pay the same amount and eventually break both rows.
// Preserve the intermediate state too, before the second pick converges.
function paidRows(row, fixture) {
  for (const path of row.paths) {
    const { game } = openBoundary(fixture)
    const credits = game.runner.credits
    for (const [i, step] of path.slice(0, 2).entries()) {
      const rank = game.menu().findIndex((_, k) => inputId(game, k) === step.token)
      assert(rank >= 0)
      applyUninterrupted(game, game.wireKey(rank))
      const broken = game.run.subs.map(sub => sub.status === 'broken')
      assert.equal(broken.filter(Boolean).length, i + 1)
      const source = game.run.subs.find(sub => sub.by).by
      assert.equal(game.rig.filter(p => p.id === source.id).length, 1)
      assert(game.run.subs.every((sub, k) => broken[k] ? sub.by === source : !sub.by))
      assert.equal(game.runner.credits, credits)
      step.earlySettle = { broken, breaker: source.id, credits }
    }
  }
  assert.notDeepEqual(row.paths[0][0].earlySettle, row.paths[1][0].earlySettle)
}

function migrate(row, fixture) {
  if (row.index === 278) paidRows(row, fixture)
  if (row.index === 11) {
    const [count, declined] = JSON.parse(open(fixture).responsePass)
    assert.equal(count, 1)
    const [owner, timing, , , type, copy, print, , , , mode] = JSON.parse(declined[0])
    assert.deepEqual([owner, timing, type, mode], ['runner', 'response', 'ability', 'draw'])
    row.declined = { copy, print }
  }
  if (row.index === 45) {
    // The original plan did not authorize reusing a decline. The opponent
    // could answer differently after seeing the next paid activation.
    const game = open(fixture)
    row.encounterSmart = ['corp', 'runner'].map(s => game.policy(s, 'encounter-ice') === 'smart')
    assert.equal(row.encounterSmart[0], false)

    // The two unbroken targets have the same printed text. Translate the
    // saved object identities once, against this exact encounter.
    const plan = game.decisionState().active.find(f => f.state.pumpCost).state
    row.remaining = plan.pending.map(sub => game.run.subs.indexOf(sub))
    assert.deepEqual(row.remaining, [1, 2])
  }
  if (row.index === 24) {
    const branch = row.paths[1][0]
    assert.equal(row.actions[branch.pick].id, 'mantle')
    branch.earlySettle = 'installed'
  }
  if (row.index === 236) {
    for (const path of row.paths) {
      assert.equal(path.length, 1)
      path[0].emptySearch = true
    }
  }
  if ([105, 190, 230, 267].includes(row.index)) exposePumps(row, fixture)
  if (row.index === 267) row.earlyAliases = true
  if (row.index === 7 || row.index === 8) {
    for (const path of row.paths) {
      assert(path.at(-1).delta.winner)
      path.at(-1).terminal = true
    }
  }
  if (row.index === 17) {
    for (const path of row.paths) {
      for (const choice of path[0].next[2]) {
        const zone = { deck: 'stack', discard: 'heap', hand: 'grip' }[choice.value]
        assert(zone)
        choice.value = zone
      }
    }
  }
  if (row.index === 32) {
    // CR 8.7.2e only permits failing a filtered search in a deck.
    // This continuation entered HQ and selected the one eligible agenda.
    const [search, reveal] = row.paths[0]
    const menu = search.next[2]
    assert.equal(menu.length, 2)
    assert.equal(menu[0].kind, 'select')
    assert.equal(menu[1].mode, 'decline')
    assert.equal(reveal.pick, 0)
    menu.pop()
  }
  if (row.index === 138) {
    for (const path of row.paths) {
      const offered = path[0].next[2]
      assert.deepEqual(offered.map(c => c.mode), ['hq', 'rd'])
      for (const c of offered) {
        c.value = c.mode
        delete c.mode
      }
    }
  }
  if (row.index === 159) {
    // The frozen operation predated allowing any card type to be named.
    const present = row.actions.map(c => c.value)
    assert.deepEqual(present, ['event', 'hardware', 'program', 'resource'])
    for (const value of Object.keys(cardTypeLabels)) {
      if (!present.includes(value)) row.actions.push({ kind: 'choice', value })
    }
  }
}

export function early({ visibility, continuation, fixtures }) {
  return Object.entries({ windows, payments, operations, reactions, routes, commitments, encounters, breaches }).map(([key, group]) => [
    'early-' + key,
    group.map(([i, step, event, completed]) => {
      visibility.add(i)
      const row = continuation(i)
      row.early = step
      if (event) row.stage = caller(open(fixtures[i]), i, event, completed)
      migrate(row, fixtures[i])
      return row
    }),
  ])
}
