import type { Tape } from '../protocol.ts'
import type { Action, View } from '../types.ts'
import { validMessage } from './legacyMessages.ts'
import { joinMessages, msg, type Message } from './messages.ts'

// The old parser put the whole selection into a single opaque target.
export function unresolvedSelection(message: Message) {
  const target = message.args?.[0]
  return (message.key === 'Trash {0}' || message.key === 'Advance {0}') &&
    typeof target === 'object' && target?.key === '@legacy'
}

export function fullyStructured(message: Message): boolean {
  return message.key !== '@legacy' && Object.values(message.args ?? {})
    .every(value => typeof value !== 'object' || fullyStructured(value))
}

// A comma may be part of a card title. Match complete displayed options
// and decline to choose between two possible boundaries or two copies.
function selectedMessages(actions: Action[], text: string): Message[] | undefined {
  if (actions.length > 256 || text.length > 8192) return
  const labels = new Map<string, Action | null>()
  let longest = 0
  for (const a of actions) {
    if (!a.label) continue
    labels.set(a.label, labels.has(a.label) ? null : a)
    longest = Math.max(longest, a.label.length)
  }
  const picked: Message[] = []
  const used = new Set<string>()
  let start = 0, budget = 256
  while (start < text.length && picked.length < 64) {
    let selected: Action | undefined, next = start
    let end = start
    do {
      if (--budget < 0) return
      end = text.indexOf(', ', end)
      const stop = end === -1 ? text.length : end
      if (stop - start > longest) break
      const a = labels.get(text.slice(start, stop))
      if (a === null || (a && selected)) return
      if (a) { selected = a; next = stop }
      if (end !== -1) end += 2
    } while (end !== -1)
    if (!selected || (!selected.cardPick && selected.kind !== 'select') || selected.triggerIncome ||
        used.has(selected.key) || !selected.labelMessage ||
        !validMessage(selected.labelMessage, selected.label) || !fullyStructured(selected.labelMessage)) return
    used.add(selected.key)
    picked.push(selected.labelMessage)
    if (next === text.length) return picked
    start = next + 2
  }
}

// Tape files have no semantic move IDs. Use only the already recorded
// text and the same actor's immediately preceding, authorized projection.
export function replaySelection(view: View | undefined, perspective: Tape['perspective'], text: string, recorded: Message) {
  const group = view?.pickGroup
  if (!view || !group || (group.commit !== 'Trash' && group.commit !== 'Advance') ||
      (perspective !== 'omni' && (perspective !== view.side || perspective !== view.decision)) ||
      view.pickProgress?.orderedPrints || !group.commitMessage || !validMessage(group.commitMessage, group.commit) ||
      !fullyStructured(group.commitMessage)) return
  // In an omniscient export, side is the viewer's seat. The menu and
  // recorded prefix still belong to the player making this decision.
  const prefix = view.decision + ' · '
  const scoped = text.startsWith(prefix)
  if (perspective === 'omni' && !scoped) return
  const original = scoped && recorded.key === '@join' && recorded.args?.separator === ' · '
    ? recorded.args[1] : recorded
  if (!original || typeof original !== 'object' || (!unresolvedSelection(original) && original.key !== '@legacy')) return
  const start = (scoped ? prefix : '') + group.commit + ' · '
  if (!text.startsWith(start) || !validMessage(recorded, text)) return
  const picks = selectedMessages(view.actions, text.slice(start.length))
  if (!picks || (view.pickProgress && picks.length > view.pickProgress.limit - view.pickProgress.picked.length)) return
  const result = joinMessages([group.commitMessage, joinMessages(picks, ', ')])
  const visible = scoped ? joinMessages([msg(view.decision), result]) : result
  return validMessage(visible, text) ? visible : undefined
}
