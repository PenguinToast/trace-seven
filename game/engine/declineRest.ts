import { choiceValue, type Option, type Piece } from './api.ts'
import type { Match } from './match.ts'
import { def } from './pieces.ts'
import { declineRestMessage, type DeclineMode } from './gameplayMessages.ts'
import { cardName, labeled } from './messages.ts'

// Like exclusions from an installation, a decline belongs to one breach, even
// if the same run reaches Archives again. A newly discarded or hidden card is fresh.
export function declinedInArchives(g: Match, tool: Piece, p: Piece, timing: 'access' | 'beforeArchivesAccess' = 'access') {
  return def(tool).declineRest?.timing === timing &&
    p.zone === 'discard' && p.faceup && !!g.flags['breach:archives'] &&
    g.run?.flags['decline:' + tool.id + ':' + p.uid] === g.flags['breach:archives']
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
