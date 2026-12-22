import type { Match as Game } from '../../engine.ts'
import { choiceValue, registry, type Piece, type PlayerState } from '../api.ts'
import { legacyEvent } from '../earlyChoice.ts'
import { upgradeHeistFlags, upgradeRunFlags, upgradeTurnFlags } from '../legacyFlags.ts'
import { validMessageData } from '../messages.ts'
import type { Board } from '../playbackDelta.ts'
import type { Viewer } from '../projection.ts'
import type { MissionSetup, Side, View } from '../../types.ts'
import type { Deck } from '../../catalog.ts'
import { sides, serverLabel } from '../state.ts'
import { restoreView } from '../recordedMessages.ts'
import { Cascades, LiveCascadeRow } from '../cascades.ts'
import { Resources } from '../resources.ts'
import { Payments } from '../payments.ts'
import { Transcript, type History } from '../transcript.ts'
import { currentTimingVersion, nextEvents } from '../timing.ts'
import { Mission } from '../mission.ts'
import { Objective } from '../puzzle.ts'
import { HeistRules } from '../../heist/rules.ts'
import { Effects } from '../../heist/effects.ts'
import { PositionLinks, type PieceBindings } from './positionLinks.ts'
import { prepared, responsePass, responseRequest } from './positionTiming.ts'
import { currentAction, turnFlags } from './positionActions.ts'
import {
  type Codec, type Data, type Wire, expect, single, record, shape, stateRecord, eventRef, cardAction, list, string, count, integer, flags, bool, side,
  literal, component, byName, both, handle, orderedSet, dictionary, damage, textOr, either,
} from './positionSchema.ts'

export type Boards = Partial<Record<Viewer, Board>>
// The deal and current spectator permission are stored outside the reversible position.
export type RestoreContext = {
  bindings?: PieceBindings
  cardPoolVersion?: number
  seed: string
  lists: Record<Side, Deck['cards']>
  spectators?: boolean
  job?: HeistRules['job']
  intel?: MissionSetup['heistIntel']
}
const timingVersion = single((v): v is number => Number.isSafeInteger(v) && Number(v) >= 0 && Number(v) <= currentTimingVersion, 'timing version')
const yes = literal(true)
const central = literal('hq', 'rd')
const iceClass = literal('barrier', 'code gate', 'sentry')
const history = shape({ corp: count, runner: count, omni: count }, { spectator: count })
const mission = component(shape({
  id: literal('theft', 'receipt', 'terms', 'license', 'line', 'vault', 'clinic', 'photo', 'fraud', 'envelopes', 'ballots', 'renew', 'seal'),
  visits: orderedSet(string), breaches: count, round: integer, hqTurn: integer, turns: count,
  tags: count, scores: count, pending: count,
}, { archiveSize: count }), fields => new Mission(fields.id))

// The board is already set up. Keep the objective and earned progress,
// never a second copy of puzzle decks, hints, answer sequence or artwork.
const puzzle = component(shape({ id: string, side, count, target: shape({
  kind: literal('score', 'steal', 'trash', 'points', 'flatline'),
}, { count, card: string, server: string }) }, { turns: count }),
({ id, side, target, turns }) => new Objective({ id, side, target, turns }))

// A frozen job can outlive a change in the player's campaign briefing.
// Restore the purchased systems, their exact copies (including those that
// moved to another zone), and revealed reports without reapplying setup.
function job(game: Game, links: PositionLinks, context?: RestoreContext) {
  const scout = textOr(literal(null))
  const systems = component(shape({
    acquired: both(list(string)), shorterRace: bool,
  }, { host: string, grid: shape({ boosted: iceClass, cut: iceClass }), pieces: byName(links.piece) }),
  () => Object.create(Effects.prototype))
  const data = shape({
    job: literal('warehouse', 'lab', 'relay', 'evidence', 'exchange', 'vault', 'switchyard', 'skyhook', 'sluice', 'hq'),
    reports: shape({}, { plan: string, ice: iceClass, scouts: shape({}, { hq: scout, rd: scout }) }),
    progress: count, lastLabTurn: count, archivesHit: bool, pushing: bool, bonus: bool,
    boardCards: bool, intel: orderedSet(string), urgent: bool, tracksCentralRuns: bool,
  }, {
    effects: systems, rule: literal('subsidy', 'surveillance'), edition: count,
    site: shape({ job: string, system: string, loot: string }, {
      trial: string, grid: iceClass, audit: yes, contract: string,
      result: literal('off', 'stolen', 'lost', 'scored'),
    }),
    rewards: shape({ cards: list(string), credits: count }), firstBreach: string, pushDeadline: count,
    target: links.piece, targetStatus: literal('installed', 'stolen', 'scored', 'archives', 'removed', 'unknown'),
    project: links.piece, projectStatus: literal('remote1', 'archives', 'stolen', 'scored', 'unknown'),
    payload: literal('sell', 'publish'), scouted: orderedSet(central),
  })
  return component(data, fields => {
    expect(context?.job === fields.job, 'heist job')
    const effects = fields.effects
    if (effects?.pieces) effects.bind(effects.pieces, game)
    return Object.assign(Object.create(HeistRules.prototype), { setup: context?.intel })
  })
}

// The board stores each audience’s event count and tail, including
// private reveals. Only the current silent caption offset lives here.
function transcript(game: Game, boards: Boards): Codec<Wire<typeof history>> {
  return {
    write(t) {
      const offsets: Data = {}
      for (const h of t.histories) offsets[h.viewer] = h.offset
      return history.write(offsets)
    },
    read(input) {
      const offsets = history.read(input)
      const result = new Transcript(game, offsets.spectator !== undefined)
      result.hasReceipts = boards.corp?.receipts === true
      for (const h of Reflect.get(result, 'histories') as History[]) {
        const source = boards[h.viewer]
        expect(source, 'history for ' + h.viewer)
        const board = restoreView({ ...structuredClone(source), actions: [] })
        if (h.viewer === 'runner') result.archivesRevealed = board.archivesRevealed
        game.resources.restore(h.viewer, board)
        Object.assign(h, {
          logMessages: board.logMessages, events: board.events ?? [], count: board.logCount,
          boardReceipts: board.boardReceipts ?? [], statChanges: board.statChanges,
          previous: board.logCount, offset: offsets[h.viewer],
          eventCount: board.eventCount, previousEvents: board.eventCount ?? board.events?.length ?? 0,
        })
      }
      return result
    },
  }
}

function player(links: PositionLinks, boards: Boards, seat: Side) {
  const visible = boards[seat]?.[seat] as Data
  const copies = list(links.piece)
  function pile(zone: 'hand' | 'discard' | 'scored'): Codec<string[] | 'board'> {
    const faces = visible[zone]
    return {
      write(items: Piece[]) {
        const keys = copies.write(items)
        return faces.length === keys.length && keys.every((uid, i) => faces[i].uid === uid) ? 'board' : keys
      },
      read: data => copies.read(data === 'board' ? faces.map((face: Data) => face.uid) : data),
    }
  }
  const data = stateRecord({
    identity: links.piece, deck: copies, hand: pile('hand'), scored: pile('scored'), discard: pile('discard'),
    other: copies, core: count, extraPoints: integer,
  })
  return component(data, () => ({
    credits: integer.read(visible.credits), clicks: integer.read(visible.clicks), points: integer.read(visible.points),
    badPub: seat === 'corp' ? count.read(visible.badPub) : 0, tags: seat === 'runner' ? count.read(visible.tags) : 0,
  } satisfies Partial<PlayerState>))
}

const declaration = shape({ source: string, id: string, rule: literal(
  'scoreLock', 'scoreRezLock', 'breakLock', 'noEnd', 'weaken', 'strengthen', 'trashOnRunEnd',
  'iceType', 'mute', 'protectCopies', 'freeSteal', 'mainAccess', 'bioroidLock',
) }, { card: string, print: string, subtype: string, turn: count, amount: integer })

function run(links: PositionLinks) {
  const { piece, instruction, marks } = links
  const declarations = shape({ choice: declaration }, { action: cardAction, installation: marks,
    applies: either(v => !!v && 'freeSteal' in v, shape({ freeSteal: string }), shape({ encounter: {
      write: (v: object) => links.write(v), read: (v: unknown) => links.read(v),
    } }, { noEtr: yes })) })
  const related = shape({}, {
    declarations: list(declarations), encounterInstruction: shape({ index: count, sub: instruction }),
    wouldEnd: shape({}, { source: piece, action: cardAction, row: { write: links.write, read: links.read } }),
  })
  const core = stateRecord({
    server: string, phase: literal('initiation', 'approach-ice', 'encounter-ice', 'movement', 'approach-server',
      'success', 'breach', 'access', 'run-end'), position: integer, subs: list(links.encounter),
    successful: bool, ended: bool, accessed: count, stolen: count, extra: integer, credits: count, boosts: flags, flags,
  }, {
    gainedSubs: dictionary(list(instruction)), beforeSubs: list(instruction), iceRezzesRemaining: count,
    deferred: list(piece), persistent: list(piece), freeStealTitles: orderedSet(string), protectedTitles: byName(string),
    protectedAccess: shape({ card: piece, source: string }),
    accessLock: string, pastIce: shape({ uid: string, bypassed: bool }), ice: piece, replacementIce: piece,
    earlyChoice: shape({ state: literal('queued', 'interrupted'), source: piece, side, choice: string, quote: string },
      { toll: count, interruptedBy: piece }),
    movementChoice: either(v => v?.state === 'open', shape({ state: literal('open') }),
      shape({ state: literal('queued', 'interrupted'), choice: literal('continue', 'jack-out') }, { id: string })),
    lastEncountered: marks,
    preventEnd: string, source: piece, publicSource: handle, startEntry: eventRef, playEntry: eventRef, action: cardAction, noSuccessEntry: eventRef, noSuccessAction: cardAction,
    replacement: shape({ server: string, source: handle }, { target: string, total: count }),
  })
  return { core, related }
}

function cascades(links: PositionLinks) {
  const outcome = shape({ kind: literal('credits', 'tags', 'damage', 'endRun') },
    { before: integer, after: integer, side, type: damage, amount: count })
  const prevented = shape({ kind: literal('endRun', 'damage'), source: string }, { type: damage, amount: count })
  const row = component(shape({
    instruction: links.instruction, status: literal('live', 'broken', 'resolving', 'fired', 'skipped'),
  }, { noEnd: integer, effects: list(outcome), prevented: list(prevented) }),
  data => new LiveCascadeRow(data.instruction, data.noEnd, data.status))
  const many = list(shape({ seq: count, ice: handle, rows: list(row), complete: bool }, { standalone: yes }))
  return component(shape({ serial: count, open: many, closed: many }), () => new Cascades())
}

const payment = (links: PositionLinks) => component(shape({
  events: orderedSet(literal('noCredits', 'noGrip', 'runnerAddedAgenda', 'firstCorpIncome', 'avoidedTag', 'firstRunClickLost', 'cardIncome', 'usedHardware', 'badPub', 'spendOutside', 'spendInstalled', 'spendStealth')), emptied: orderedSet(links.piece),
}, { playCost: list(shape({ event: string }, { target: links.piece, intrinsic: yes })) }), () => new Payments())

const policies = dictionary(literal('smart', 'able', 'always', 'pass'))
const response = shape({ grip: count, tags: count, credits: integer, stackChanges: count, stackSize: count }, { scores: integer, revealed: count })
const pass = shape({}, { corp: string, runner: string })

// Match-only fields such as the transient answer, wire order, current
// controlling ability and live projections are never selected here.
function position(game: Game, boards: Boards, links: PositionLinks, context?: RestoreContext) {
  const { piece, site, marks } = links
  const plan = shape({ incoming: string, site, replacing: list(piece) })
  const access = shape({ id: string, index: count }, { from: string, total: count })
  return stateRecord({
    trashSerial: count, randomIndex: count, uidIndex: count, generation: count, disclosure: count,
    stackInfo: shape({ changes: count }, { revealed: string }),
    manualFunding: both(bool), manualWindows: both(bool), holds: both(bool), policies: both(policies),
    responsePass,
    installs: shape({ lastRemote: count, pending: orderedSet(site) }, {
      plan, reviewPrograms: yes, programTarget: shape({ incoming: string, target: string }),
    }),
    delayed: list(piece), reversible: bool, goal: count, active: side, turn: count, serial: count,
    corp: player(links, boards, 'corp'), runner: player(links, boards, 'runner'), rig: list(piece),
    payments: payment(links), transcript: transcript(game, boards), firstEncounters: list(piece),
  }, {
    actionIndex: count, resultAction: cardAction,
    pointCrossing: shape({ side, entry: eventRef }, { action: cardAction }),
    fatal: either(v => v.kind === 'damage',
      shape({ kind: literal('damage'), amount: count, type: damage, grip: count, tags: count },
        { source: string, audience: literal('corp', 'runner', 'omni') }),
      shape({ kind: literal('handSize'), limit: integer })),
    cardPoolVersion: count, publicFormat: string, declinedDuringBreak: orderedSet(string), blockedIceSubtypes: orderedSet(string),
    turnChoices: list(shape({ through: integer, choice: declaration }, {
      action: cardAction, installation: marks, applies: literal('nextMainAccess'), mutes: yes,
    })),
    distinctAction: shape({ fallbackCredits: integer }, { source: piece }), currentAction: currentAction(links),
    responseBaseline: response, responseRequest,
    timingVersion, pendingApproach: string, prepared,
    wire: shape({ version: literal('h1'), scope: string, branch: count }, { legacy: yes }),
    priorityIntent: either(v => v?.window === 'movement',
      either(v => v?.state === 'open',
        shape({ window: literal('movement'), side: literal('runner'), state: literal('open') }),
        shape({ window: literal('movement'), side: literal('runner'), state: literal('queued', 'interrupted'),
          choice: literal('continue', 'jack-out') }, { id: string })),
      shape({ window: literal('initiation', 'inward', 'approach-server', 'start-window', 'end-window', 'response'),
        state: literal('queued', 'interrupted'), side, source: piece, choice: textOr(integer), quote: string,
        answer: single(validMessageData, 'answer label') },
      { event: literal(...Object.values(nextEvents).flat()), key: string, changed: yes,
        amount: count, interruptedBy: piece, prompt: single(validMessageData, 'question') })),
    turnPasses: shape({}, { corp: pass, runner: pass }),
    accessing: stateRecord({ piece, access }, { audience: literal('runner') }), accessedRoot: string,
    mission, heist: job(game, links, context), objective: puzzle, turnOrders: byName(list(links.orderSource)),
    agendaWin: shape({ source: string, previous: integer }, { from: string, entry: eventRef, deepDive: literal(1, 2) }),
    incoming: shape({ type: damage, amount: count }, { id: string, audience: literal('corp', 'runner', 'omni', 'spectator') }),
    failedDraw: count,
  })
}

// Name refs using the domain owner before encoding its dependants. This
// order is independent of property insertion order or any helper stack.
function bindRun(game: Game, links: PositionLinks) {
  if (!game.run) return
  links.bind('$run', 1, game.run)
  links.bind('$boosts', 1, game.run.boosts)
  game.run.subs.forEach((sub, index) => links.bind('$iceRow', index, sub))
}
function bindCascade(game: Game, links: PositionLinks) {
  const { open, closed } = game.cascades as unknown as Data
  for (const view of [...open, ...closed]) {
    links.bind('$cascadeView', view.seq, view)
    view.rows.forEach((row: object, i: number) => links.bind('$cascadeRow', view.seq + '/' + i, row))
  }
}

function bindOwners(game: Game, links: PositionLinks) {
  links.bind('$game', 1, game)
  for (const [slot, order] of game.turnOrders ?? []) links.bind('$ordered', slot, order)
  const job = Reflect.get(game, 'heist')
  if (job) links.bind('$heist', 1, job)
  if (game.heistEffects) links.bind('$systems', 1, game.heistEffects)
}

export function savePosition(game: Game, boards: Boards, links: PositionLinks) {
  for (const side of sides) {
    const p = game[side]
    for (const copy of [p.identity, ...p.hand, ...p.deck, ...p.scored, ...p.discard, ...p.other]) links.piece.write(copy)
  }
  for (const p of game.rig) links.piece.write(p)
  for (const site of game.servers) for (const p of [...site.root, ...site.ice]) links.piece.write(p)
  for (const site of game.servers) links.bind('$server', site.id, site)
  bindOwners(game, links)
  bindRun(game, links)
  bindCascade(game, links)
  const { core, related } = run(links)
  return {
    ...position(game, boards, links).write(game),
    ...turnFlags.write(game.flags),
    servers: list(links.server).write(game.servers),
    ...(game.run && { run: { ...core.write(game.run), ...related.write(game.run) } }),
    cascades: cascades(links).write(game.cascades),
  }
}
export type Position = ReturnType<typeof savePosition>

export function loadPosition(game: Game, root: Position, boards: Boards, links: PositionLinks, context: RestoreContext) {
  record(root)
  const { servers, run: active, cascades: events, flags, abilitiesUsed, ...fields } = root
  if (fields.timingVersion === undefined) readTimingFlags(fields)
  if (fields.heist) {
    fields.heist = { ...fields.heist }
    upgradeHeistFlags(fields.heist)
  }
  game.flags = turnFlags.read({ flags, abilitiesUsed })
  game.servers = list(links.server).read(servers)
  for (const site of game.servers) {
    site.label = serverLabel(site.id)
    links.bind('$server', site.id, site)
  }
  // Current images omit the previous decision's private resource ledger.
  // Older copies are skipped by the extensible root. Reuse each board
  // while restoring the transcript, before another action can run.
  Object.assign(game, { resources: new Resources(game), actionIndex: 0, moveOutcomes: [] })
  Object.assign(game, position(game, boards, links, context).read(fields))
  upgradeTurnFlags(game)
  for (const side of sides) for (const p of game[side].other) game.transcript.restorePlay(p)
  const intent = game.priorityIntent
  if (intent && intent.window !== 'movement') {
    // A resumed old game keeps its timing version, but subsequent saves
    // carry the full identity. Never replace a recorded question key.
    if (!game.publicPicks && intent.event === undefined && intent.key === undefined) {
      intent.event = legacyEvent(intent.source, intent.window)
      intent.key = registry[intent.source.id].questions![intent.event]!.key
    }
    expect(intent.key && nextEvents[intent.window].some(event => event === intent.event), 'trigger identity')
  }
  bindOwners(game, links)
  const { core, related } = run(links)
  if (active !== undefined) {
    record(active)
    const { declarations, encounterInstruction, wouldEnd, ...state } = active
    game.run = core.read(state)
    upgradeRunFlags(game.run!)
    bindRun(game, links)
    restoreRunIntent(game)
  }
  Object.assign(game, { cascades: cascades(links).read(events) })
  // Like the transcript itself, these links live only on the observable
  // boards. Restore each seat's own ordinals without replaying the action.
  for (const viewer of Object.keys(boards) as Viewer[]) {
    const board = boards[viewer] as Pick<View, 'cascades'>
    if (board?.cascades) game.cascades.restoreOwners(viewer, board.cascades)
  }
  bindCascade(game, links)
  // Both sides of these links now exist. A declaration may refer to an
  // enclosing encounter's boosts or the exact row that would end this run.
  if (active && game.run) {
    const { declarations, encounterInstruction, wouldEnd } = active
    Object.assign(game.run, related.read({ declarations, encounterInstruction, wouldEnd }))
  }
}

// Each release added a flag. Consume them on load and write only the version.
function readTimingFlags(fields: Data) {
  fields.timingVersion = 0
  for (const [i, key] of ['combinedMovement', 'openWindowOptions', 'turnWindowOptions', 'publicQuestions'].entries()) {
    if (fields[key] === undefined) continue
    yes.read(fields[key])
    fields.timingVersion = i + 1
    delete fields[key]
  }
}

// Pre-turn-window saves kept these intentions on the run. Capture their
// original labels before the board can change. New saves use one owner.
function restoreRunIntent(game: Game) {
  const r = game.run!
  if (r.movementChoice) {
    game.priorityIntent = { window: 'movement', side: 'runner', ...r.movementChoice }
    delete r.movementChoice
  }
  if (r.earlyChoice) {
    const { toll, ...intent } = r.earlyChoice
    const data = { g: game, p: intent.source, toll, allModes: true }
    const event = legacyEvent(intent.source, 'approach-server')
    const question = registry[intent.source.id].questions![event]!
    const menu = question.offer(data).open()
    const answer = menu.options.find(o => o[choiceValue] === intent.choice)?.labelMessage
    expect(answer, 'early answer')
    game.priorityIntent = { ...intent, window: 'approach-server', event, key: question.key, amount: toll, answer }
    delete r.earlyChoice
  }
}
