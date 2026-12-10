import { isDeepStrictEqual } from 'node:util'
import { decisionLabel } from '../decisionLabels.ts'
import { playedMove, type PlaybackMove } from '../engine/playbackMove.ts'
import { observeDecision, rememberAction, type Memory } from '../ai/memory.ts'
import { puzzleTurn, type PublishedPuzzle, type PuzzleCondition, type PuzzleLine, type PuzzlePlans } from '../puzzles/types.ts'
import { jsonEncoder } from '../stableJSON.ts'
import type { Face, View } from '../types.ts'

// Match UIDs change with the puzzle seed. When the print alone can't
// distinguish two legal plays, use the copy's location in the solver's view.
function locations(v: View) {
  const at = new Map<string, string>()
  function zone(name: string, cards: Face[]) {
    cards.forEach((card, i) => {
      const slot = name + '.' + (i + 1)
      at.set(card.uid, slot)
      if (card.hosted) zone(slot + '.hosted', card.hosted)
    })
  }
  for (const s of v.servers) {
    zone(s.id + '.ice', s.ice)
    zone(s.id + '.root', s.root)
  }
  zone('rig', v.rig)
  zone('hq', v.corp.hand)
  zone('grip', v.runner.hand)
  zone('archives', v.corp.discard)
  zone('heap', v.runner.discard)
  for (const side of ['corp', 'runner'] as const) {
    zone(side + '.scored', v[side].scored)
    zone(side + '.other', v[side].other)
    zone(side + '.identity', [v[side].identity])
  }
  return at
}

type Mode = (key: string) => string | undefined
const withoutUIDs = jsonEncoder(key => key === 'uid')

// A puzzle stores the same facts as a replay, with portable card references.
// The actual tape retains the live UIDs for highlighting cards on the board.
export function puzzleOptions(view: View, mode?: Mode) {
  const counts = new Map<string, number>()
  const options = view.actions.map(action => {
    const record = playedMove(view, action.key, {}, view.side, mode?.(action.key))
    const json = withoutUIDs(record)
    counts.set(json, (counts.get(json) ?? 0) + 1)
    return { action, record, json }
  })
  let at: Map<string, string> | undefined
  return options.map(({ action, record, json }) => {
    if (counts.get(json)! > 1) {
      const slots = at ??= locations(view)
      json = JSON.stringify(record, (key, value) => key === 'uid' ? slots.get(value) : value)
    }
    const move: PlaybackMove = JSON.parse(json)
    return { action, record, move }
  })
}

function matchMove(view: View, step: PlaybackMove | undefined, where?: string, options = puzzleOptions(view)) {
  const matches = options.filter(o => isDeepStrictEqual(o.move, step))
  if (matches.length === 1) return matches[0]
  if (where === undefined) return
  const problem = !step ? 'Incomplete solution' : matches.length ? 'Ambiguous move' : 'Unknown move'
  const choices = options.map(o => decisionLabel(view, o.action) + ' · ' + JSON.stringify(o.move))
  throw Error(where + ' · ' + problem + '. Choose from\n' + choices.join('\n'))
}

export function puzzleChoice(view: View, step: PlaybackMove | undefined, where: string, mode?: Mode) {
  return matchMove(view, step, where, puzzleOptions(view, mode))!
}

export function puzzleLine(p: PublishedPuzzle, index: number): PuzzleLine {
  const line = index === 0 ? p : p.alternatives?.[index - 1]
  if (!line) throw Error('Missing opponent line in ' + p.id)
  return line
}

// Save only the scripts. The winning solver moves never enter live play.
export function puzzlePlan(p: PublishedPuzzle, tieBreak: number): PuzzlePlans | undefined {
  if (!p.replies?.length) return
  const scripts = [p, ...(p.alternatives ?? [])].map(({ replies, preferWhen }) => ({ replies: replies!, preferWhen }))
  return { tieBreak, scripts }
}

function matchesBoard(v: View, rule: PuzzleCondition) {
  if (rule.rigMissing && v.rig.some(c => !c.facedown && c.id === rule.rigMissing)) return false
  if (rule.facedownArchives !== undefined &&
      v.corp.discard.filter(c => !c.id || c.facedown).length !== rule.facedownArchives) return false
  if (rule.server) {
    const site = v.servers.find(s => s.id === rule.server)
    if (!site || (rule.ice !== undefined && site.ice.length !== rule.ice)) return false
    if (rule.advancement !== undefined &&
        site.root.reduce((n, c) => n + (c.counters?.advancement ?? 0), 0) !== rule.advancement) return false
  }
  return true
}

function selectLine(view: View, { scripts, tieBreak }: PuzzlePlans, verify?: string) {
  const options = puzzleOptions(view)
  let fallback
  for (let i = 0; i < scripts.length; i++) {
    const line = (tieBreak + i) % scripts.length
    const script = scripts[line]
    const where = verify && line === tieBreak ? verify + ' · reply 1' : undefined
    const found = matchMove(view, script.replies[0].move, where, options)
    if (!found) continue
    const choice = { line, action: found.action }
    if (script.preferWhen?.some(rule => matchesBoard(view, rule))) return choice
    fallback ??= choice
  }
  return fallback
}

// Choose at the shared opening window. Later replies depend on the earlier
// ones having played. Normal Architect handles all unscripted decisions.
export function puzzleReply(view: View, plan: PuzzlePlans | undefined, memory: Memory, verify?: string) {
  if (!plan || view.active !== view.side || view.phase !== 'action') return
  const state = memory.puzzle
  if (state === null) return
  const reply = state ? plan.scripts[state.line].replies[state.next] : plan.scripts[0].replies[0]
  const turn = puzzleTurn(view, view.side === 'corp' ? 'runner' : 'corp')
  if (!reply || reply.turn !== turn || reply.clicks !== view[view.side].clicks) return

  let action
  if (!state) {
    const choice = selectLine(view, plan, verify)
    if (verify && choice?.line !== plan.tieBreak) throw Error('Unreachable opponent plan in ' + verify)
    memory.puzzle = choice ? { line: choice.line, next: 1 } : null
    action = choice?.action
  } else {
    action = matchMove(view, reply.move, verify && verify + ' · reply ' + (state.next + 1))?.action
    state.next = action ? state.next + 1 : -1
  }
  if (!action) return
  rememberAction(observeDecision(view, 'hard', memory, undefined, false), action, memory)
  return action.key
}
