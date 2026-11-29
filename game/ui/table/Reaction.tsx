import type { Action, Face, View } from '../../types.ts'
import { cards } from '../../catalog.ts'
import { identityName } from '../cards/names.ts'
import { Glyph } from '../icons.tsx'
import { richText } from '../shared.tsx'
import { spec } from './presentation.ts'
import './reaction.css'

// Printed phrases select an excerpt for display only. If ambiguous, show
// the printed rules. Neither the rules engine nor the action uses this text.
const windows = new Map<string, [string, ...string[]]>(Object.entries({
  turnStart: ['Turn begins', 'turn begins'],
  turnEnd: ['Turn ends', 'turn ends', 'discard phase ends'],
  install: ['Card installed', 'you install', 'is installed'],
  rez: ['Card rezzed', 'you rez', 'corp rezzes'],
  trash: ['Card trashed', 'you trash', 'corp trashes', 'runner trashes', 'is trashed'],
  score: ['Agenda scored', 'you score', 'corp scores'],
  steal: ['Agenda stolen', 'you steal', 'runner steals'],
  runStart: ['Run begins', 'run begins'],
  success: ['Successful run', 'successful run', 'if successful'],
  encounter: ['Encounter', 'you encounter', 'runner encounters'],
  encounterEnd: ['Encounter ends', 'encounter ends'],
  breach: ['Breach', 'you breach'],
  replaceBreach: ['Before breach', 'instead of breaching'],
  runEnd: ['Run ends', 'run ends'],
  wouldEndRun: ['Run would end', 'would end'],
  actionEnd: ['Action phase ends', 'action phase ends'],
  advance: ['Card advanced'], purge: ['Virus purge'], tag: ['Runner tagged'],
  beforeDraw: ['Before drawing'], passIce: ['Passing ice'], bypass: ['Bypass'],
  access: ['Access'], accessTrash: ['Card trashed during access'], played: ['Card played'],
  approachServer: ['Approaching server'], damage: ['After damage'], break: ['Subroutine broken'],
  fullBreak: ['All subroutines broken'], spendInstalled: ['Payment from a card'],
} satisfies Record<string, [string, ...string[]]>))

export function orderHeading(actions: Action[]) {
  const event = actions[0]?.trigger
  if (!event || actions.some(a => a.trigger !== event)) return 'Simultaneous abilities'
  return windows.get(event)?.[0] ?? 'Simultaneous abilities'
}

export function orderDescription(action: Action, face: Face) {
  if (action.triggerText) return action.triggerText
  const rules = spec(face)?.text || ''
  const phrases = windows.get(action.trigger ?? '')?.slice(1) ?? []
  const lines = rules.split('\n')
  const hits = lines.filter(line => phrases.some(p => line.toLowerCase().includes(p)))
  return hits.length === 1 && !hits[0].endsWith(':') ? hits[0] : rules
}

export function ReactionOption({ label, description, identity }: { label: string; description: string; identity: boolean }) {
  return <span className="reactionOption">
    <strong>{identity ? identityName(label) : label}</strong>
    <span>{richText(description)}</span>
  </span>
}

export function reactionName(id: string) {
  return identityName(cards[id].title)
}

// The same path continues inside a picker. Omit the active source when
// its existing inspection button already names it.
export function ReactionPath({ view, named }: { view: View; named?: string }) {
  const path = view.reaction
  if (!path) return null
  const { parent, source, pending } = path
  const active = source !== named ? source : undefined
  if (!parent && !active && !pending?.length) return null
  const ref = (id: string) => <b data-preview={cards[id].art}>{reactionName(id)}</b>
  const counts = new Map<string, number>()
  for (const id of pending ?? []) counts.set(id, (counts.get(id) ?? 0) + 1)
  return <div key={source} className="reactionPath" role="status">
    {(parent || active) && <span>
      {parent && !active && 'During · '}
      {parent && ref(parent)}
      {parent && active && <Glyph name="arrow" />}
      {!parent && 'Resolving · '}
      {active && ref(active)}
    </span>}
    {pending?.length === 1 && <span>Pending · {ref(pending[0])}</span>}
    {pending && pending.length > 1 && <details>
      <summary>{pending.length} pending</summary>
      {[...counts].map(([id, n]) => <div key={id}>{ref(id)}{n > 1 && ' ×' + n}</div>)}
    </details>}
  </div>
}
