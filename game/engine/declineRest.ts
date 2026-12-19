import { choiceValue, type Decision, type Option, type Piece } from './api.ts'
import { InvalidPick } from './errors.ts'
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

// A bundle contains only keys from this order menu. Sources come first,
// followed by the optional subset of public copies the decline applies to.
// A root, a hidden discard, or a repeated key is never a valid scope.
export function archivesSelection(
  options: Pick<Option, 'mode' | 'accessSource' | 'card' | 'id' | 'pickPurpose'>[],
  faceup: ReadonlySet<string>,
) {
  const tools = new Set<string>(), copies = new Set<string>()
  for (const a of options) {
    if (a.mode === 'skip-faceup' && a.accessSource && !copies.size && !tools.has(a.accessSource))
      tools.add(a.accessSource)
    else if (tools.size && a.pickPurpose === 'access' && a.id && a.card && faceup.has(a.card) && !copies.has(a.card))
      copies.add(a.card)
    else throw new InvalidPick('Invalid Archives selection')
  }
  if (!tools.size) throw new InvalidPick('Choose an Archives ability')
  return { tools, copies }
}

const pending = new WeakMap<Decision, ReturnType<typeof archivesSelection>>()

export function planArchivesDeclines(g: Match, d: Decision, selected: Option[]) {
  if (d.side !== 'runner' || !g.run?.flags.archivesShortcuts) throw new InvalidPick('Invalid Archives selection')
  const plan = archivesSelection(selected, new Set(g.corp.discard.filter(p => p.faceup).map(p => p.uid)))
  // Consumed on this answer only. No new automatic choice can run after
  // an access, an interrupt or a payment. Saves retain ordinary breach flags.
  return (next: Decision, step: number) => {
    if (step || d !== next) return -1
    pending.set(d, plan)
    return d.options.indexOf(selected[0])
  }
}

// A decline covers only the faceup discards in the current menu and breach.
export function declineFaceupDiscards(g: Match, tool: string, visible: Piece[], decision?: Decision) {
  const plan = decision && pending.get(decision)
  if (decision) pending.delete(decision)
  for (const p of visible)
    if (p.zone === 'discard' && p.faceup && (!plan?.copies.size || plan.copies.has(p.uid)))
      for (const id of plan?.tools ?? [tool]) g.run!.flags[declineKey(id, p)] = g.flags['breach:archives']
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
