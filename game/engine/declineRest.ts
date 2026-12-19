import { choiceValue, type Option, type Piece } from './api.ts'
import type { Match } from './match.ts'
import { def } from './pieces.ts'
import { declineRestMessage, type DeclineMode } from './gameplayMessages.ts'
import { cardName, labeled } from './messages.ts'

// A saved order picker must expose exactly the same legal shortcuts after
// restart. Adding a shortcut to an older title is a pool change.
export function declineTiming(g: Match, p: Piece) {
  const rule = def(p).declineRest
  if (rule && (g.cardPoolVersion ?? 4) >= (rule.since ?? 1)) return rule.timing
}

const declineKey = (tool: string, p: Piece) => 'decline:' + tool + ':' + p.uid

// A decline covers only the faceup discards in the current menu and breach.
export function declineFaceupDiscards(g: Match, tool: string, visible: Piece[]) {
  for (const p of visible)
    if (p.zone === 'discard' && p.faceup) g.run!.flags[declineKey(tool, p)] = g.flags['breach:archives']
}

export function declinedInArchives(g: Match, tool: Piece, p: Piece, timing: 'access' | 'beforeArchivesAccess' = 'access') {
  return declineTiming(g, tool) === timing &&
    p.zone === 'discard' && p.faceup && !!g.flags['breach:archives'] &&
    g.run?.flags[declineKey(tool.id, p)] === g.flags['breach:archives']
}

// One choice per printed title. The owning window decides which occurrences
// it covers. Keep the existing Archives wire fields and saved choice key.
export function declineRestOption(source: Piece, mode: DeclineMode): Option {
  return {
    kind: 'choice', mode, [choiceValue]: mode + '/' + source.id,
    ...(mode === 'skip-faceup' ? { accessSource: source.id } : { id: source.id }),
    ...labeled(declineRestMessage(mode, cardName(source))),
  }
}
