// One-time conversions only. Never load an archived engine from a path or
// module name in a save. Normal play uses only the current semantic log.
import { isDeepStrictEqual as equal } from 'node:util'
import type { Match as Game } from '../engine.ts'
import type { ReplayInput } from '../engine/replay.ts'
import type { Frame, Side, View } from '../types.ts'
import type { Match } from './model.ts'
import { deal, type Step, moveFrom } from './recording.ts'
import { check } from './validation.ts'

const firstEdition = 'last-address/1-a40dacf0a04711ed'

// This build put three cards ahead of the normal shuffle for chapter one.
// Persist its implicit deal as an ordinary setup, subject to full verification.
export function withOriginalSetup(m: Match): Match {
  if (m.version !== firstEdition || m.seed !== 'lesson1' || m.chapter !== 1 || m.mission || m.setup) return m
  return { ...m, setup: { runner: { hand: ['sure_gamble', 'cleaver', 'unity'] } } }
}

// Project today's board into the first edition's display conventions. Only
// the disposable projection is changed. Still check all private cards, deck
// order, credit totals, passed ice, prompt owner and subsequent outcomes.
function firstEditionView(view: View, saved: View, runner = false) {
  if (!saved.stops && view.stops && !Object.keys(view.stops).length) delete view.stops
  if (saved.corp.playedDouble === undefined && view.corp.playedDouble === false) delete view.corp.playedDouble
  if (!saved.window) delete view.window
  for (const site of view.servers) for (const ice of site.ice) delete ice.iceTypes
  if (view.run?.phase === 'movement' && view.run.ice && view.run.traversal)
    view.run.position = view.run.traversal.iceAhead
  // HQ access originally showed the card in focus only. Both the Corp
  // and omniscient perspectives still contain the full hand.
  if (runner && view.phase === 'access' && view.run?.server === 'hq' &&
      saved.corp.hand.every((f, i) => equal(f, { uid: 'hidden-' + i })))
    view.corp.hand = view.corp.hand.map((_, i) => ({ uid: 'hidden-' + i }))
  // Overclock's event credits used to appear only in the run total.
  for (const card of view.runner.other)
    if (card.id === 'overclock' && view.run && equal(card.counters, { credit: view.run.credits })) delete card.counters
}

// Freeze the view comparison here, outside live recovery. Presentation
// receipts and captions are independent of the actual cards and balances.
const display = new Set([
  'winCondition', 'choices', 'reversible', 'identityAbility', 'pause', 'accessing', 'priorAccess',
  'preventedStop', 'reaction', 'trigger', 'triggerText', 'triggerIncome', 'effectChoices', 'pickHint',
  'pickSteps', 'pickVerb', 'pickGain', 'pickGroup', 'subEffect', 'events', 'resources', 'clickChanges',
  'advancements', 'cascades', 'facedown', 'hostedState', 'installedThisTurn',
  'playedRunEvent', 'traversal', 'runSource', 'otherZone', 'traceBid', 'funding', 'incomingDamage', 'psiBid',
  'playWarning', 'actions', 'prompt', 'log', 'logCount', 'label', 'title', 'reason',
  'agendaWin', 'flatline', 'failedDraw',
])
function board(frame: Frame) {
  return JSON.parse(JSON.stringify(frame, (key, value) => display.has(key) ? undefined : value))
}

export function sameBoard(m: Match, game: Game, saved: Frame) {
  const actual = game.frame()
  if (m.version === firstEdition) {
    firstEditionView(actual.corp, saved.corp)
    firstEditionView(actual.runner, saved.runner, true)
    firstEditionView(actual.omni!, saved.omni!)
  }
  // These optional summaries identify modifiers already represented by
  // the cards, counters, points and hand limit. Old projections lack them.
  for (const perspective of ['corp', 'runner', 'omni', 'spectator'] as const) {
    const view = actual[perspective], recorded = saved[perspective]
    if (!view || !recorded) continue
    for (const side of ['corp', 'runner'] as const) {
      const p = view[side], old = recorded[side]
      if (!old.handSizeSources) delete p.handSizeSources
      for (const [i, card] of p.scored.entries())
        if (old.scored[i]?.scoreEffect === undefined) delete card.scoreEffect
    }
  }
  // Compare the selections and limits that predate order summaries.
  for (const seat of ['corp', 'runner', 'omni'] as const) {
    const view = actual[seat], progress = saved[seat]?.pickProgress
    if (!view?.pickProgress) continue
    if (!progress) delete view.pickProgress
    else if (!progress.orderedPrints && view.pickProgress.orderedPrints)
      view.pickProgress = { picked: view.pickProgress.picked, limit: view.pickProgress.limit }
  }
  // Spectating can be revoked. Keep the original recording intact.
  if (!m.spectators && saved.spectator) saved = { ...saved, spectator: undefined }
  return equal(board(actual), board(saved))
}

// A number alone never identifies a choice. Match the recorded attributes,
// using the caption only to disambiguate older options without a target or
// mode. A retired option can trigger a fresh offer but cannot be played.
export function positionalMenu(game: Game, saved: Frame) {
  const seat = game.actingSeat
  const actions = game.project(seat, false).actions
  const menu = game.menu()
  const caption = (s: string) => s.replace(/(\d+) (?:credits?|cr)\b/g, '$1₡')
  return saved[seat].actions.map(({ key, label, ...fields }, i) => {
    check(key === game.wireKey(i))
    let matches = actions.filter(a => Object.entries(fields).every(([k, v]) => equal(Reflect.get(a, k), v)))
    if (matches.length > 1) matches = matches.filter(a => caption(a.label) === caption(label))
    return matches.length === 1 ? menu[actions.indexOf(matches[0])] : 'retired/' + i
  })
}

// Smart timing may now pass the old stop or automatically order its triggers.
// Only try stopping earlier on this very input's route. No inferred answers,
// extra moves or edits to the board. Require a unique matching position.
export function recoverStop(m: Match, prior: Step[], side: Side, input: ReplayInput, saved: Frame) {
  const seat = saved.corp.decision
  const target = seat + '/' + (saved[seat].window ?? saved[seat].phase)
  const matches: { game: Game; input: ReplayInput }[] = []
  for (const [i, [site, taken]] of input.route.entries()) {
    if (site !== 'order' && !(site === target && taken === false)) continue
    const route = input.route.slice(0, i)
    if (site !== 'order') route.push([site, true])
    const candidate = { ...input, route }
    const game = deal(m)
    for (const step of prior.slice(1)) game.resume(step.side, moveFrom(step.key).input!)
    try { game.resume(side, candidate) } catch { continue }
    if (sameBoard(m, game, saved)) matches.push({ game, input: candidate })
  }
  check(matches.length === 1)
  return matches[0]
}
