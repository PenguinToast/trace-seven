import { english, type Message } from './messages.ts'
import type { PersistentChoice } from '../types.ts'
import type { Game, Piece, Run } from './api.ts'
import { def } from './pieces.ts'
import { publicCard, type Viewer } from './projection.ts'

type Declaration = { effect: Message } & (
  | { card: Piece; value?: Message }
  | { server: string; value?: Message }
  | { value: Message }
)
export type ChoiceTarget = Declaration & { secret?: boolean }
type Linked = { choice: PersistentChoice; installation?: Piece['marks'] }
export type TurnChoice = Linked & { through: number; applies?: 'nextMainAccess'; mutes?: true }
export type RunChoice = Linked & {
  applies?: { freeSteal: string } | { encounter: Run['boosts']; noEtr?: true }
}

// Nested encounters replace the active boosts object and restore it on
// return. Keep that identity so the declaration follows its own encounter.
function activeDuring(run: Run, applies: RunChoice['applies']) {
  if (!applies) return run.phase !== 'run-end'
  if ('freeSteal' in applies) return run.phase !== 'run-end' && run.freeStealTitles?.has(applies.freeSteal)
  return run.boosts === applies.encounter && (!applies.noEtr || !!run.flags.noEtr)
}

// Capture a public source at resolution. An effect can outlive its source,
// but a card target must still be the very same installation. Never copy
// the print or a private hand/deck handle from the target.
function describe(p: Piece, target: Declaration): PersistentChoice | undefined {
  if (!publicCard(p) || ('card' in target && target.card.zone !== 'installed')) return
  return {
    source: p.uid, id: p.id, effect: english(target.effect), effectMessage: target.effect,
    ...('card' in target && { card: target.card.uid }),
    ...('server' in target && { server: target.server }),
    ...(target.value && { value: english(target.value), valueMessage: target.value }),
  }
}

function link(p: Piece, target: Declaration): Linked | undefined {
  const choice = describe(p, target)
  if (choice) return { choice, installation: 'card' in target ? target.card.marks : undefined }
}

export function runChoice(g: Game, p: Piece, target: Declaration, applies?: RunChoice['applies']) {
  const held = link(p, target)
  if (g.run && held) (g.run.choices ??= []).push({ ...held, applies })
}

export function turnChoice(g: Game, p: Piece, target: Declaration & { mutes?: true }, through = g.serial, applies?: TurnChoice['applies']) {
  const held = link(p, target)
  if (held) (g.turnChoices ??= []).push({ ...held, through, applies, mutes: target.mutes })
}

export function choiceView(g: Game, viewer: Viewer, active: readonly Piece[]) {
  const result: PersistentChoice[] = []
  for (const p of active) {
    const target = def(p).choice?.(g, p)
    if (!target || (target.secret && viewer !== p.owner && viewer !== 'omni')) continue
    const choice = describe(p, target)
    if (choice) result.push(choice)
  }
  const add = ({ choice, installation }: Linked) => {
    if (choice.card) {
      const matches = (p: Piece) => p.marks === installation && p.uid === choice.card
      if (!g.rig.some(matches) && !g.servers.some(s => s.ice.some(matches) || s.root.some(matches))) return
    }
    if (choice.server && !g.servers.some(s => s.id === choice.server)) return
    result.push({ ...choice })
  }
  if (g.turnChoices) for (const held of g.turnChoices)
    if (held.through >= g.serial && (!held.applies || g.flags[held.applies])) add(held)
  if (g.run?.choices) for (const held of g.run.choices)
    if (activeDuring(g.run, held.applies)) add(held)
  return result.length ? result : undefined
}
