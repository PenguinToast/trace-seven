import type { LocalizedTitle } from '../i18n/slots.ts'
import { msg, serverName, type Message } from '../../engine/messages.ts'
import { isDeclineRestMode } from '../../engine/gameplayMessages.ts'
import type { Language } from '../i18n/translator.ts'
import { useLanguage } from '../i18n/language.tsx'
import type { Action, Face, View } from '../../types.ts'
import { cards, generatedIds } from '../../catalog.ts'
import { requestHistoricalRules } from '../cards/historicalRules.ts'
import { cardLabel, identityName } from '../cards/names.ts'
import { Glyph } from '../icons.tsx'
import { richText } from '../shared.tsx'
import { cardLocations, rigCopies } from './choiceLabels.ts'
import type { BoardControls } from './useTableControls.ts'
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

export function orderDescription(action: Action, face: Face, language: Language) {
  if (action.triggerMessage) return language.translate(action.triggerMessage)
  if (action.triggerText) return action.triggerText
  if (face.id && generatedIds.has(face.id)) requestHistoricalRules()
  // The printed excerpt is an English display convenience. Other languages
  // use the localized card face in full, without searching for English terms.
  if (language.locale !== 'en' && face.id) {
    const card = language.card(cards[face.id])
    return face.face ? card.faces[face.face - 1]?.text ?? card.text : card.text
  }
  const rules = spec(face)?.text || ''
  const phrases = windows.get(action.trigger ?? '')?.slice(1) ?? []
  const lines = rules.split('\n')
  const hits = lines.filter(line => phrases.some(p => line.toLowerCase().includes(p)))
  return hits.length === 1 && !hits[0].endsWith(':') ? hits[0] : rules
}

export function ReactionOption({ label, description, identity }: { label: string; description: string; identity?: LocalizedTitle }) {
  return <span className="reactionOption">
    <strong>{identity && label.startsWith(identity) ? identityName(identity) + label.slice(identity.length) : label}</strong>
    <span>{richText(description)}</span>
  </span>
}

// The direct confirmation covers the current copy and its remaining siblings.
export function repeatedOffer(view: View, actions: Action[]) {
  const { source, pending, ordering } = view.reaction ?? {}
  if (ordering || !source || source !== view.focus?.id || !pending?.length ||
      !pending.every(id => id === source)) return
  const skip = actions.find(a => a.id === source && isDeclineRestMode(a.mode))
  if (!skip) return
  const count = 1 + pending.length
  return {
    // Several trashes can repeat one physical source. Only a group of
    // copies replaces that source's individual slot number.
    copies: skip.mode !== 'skip-trashes',
    suffix: ' ×' + count,
    label(a: Action) {
      // One source can react repeatedly to a trash batch. Keep the
      // individual cost and effect visible instead of calling it a copy.
      if (skip.mode === 'skip-trashes') return a === skip ? a.labelMessage : undefined
      if (a === skip) return a.mode === 'skip-card' ? msg('Skip all for this card')
        : a.mode === 'skip-encounter' ? msg('Skip all this encounter') : msg('Skip all this time')
      // Older pending decisions retain their original per-copy decline.
      if (a.answer === false || a.mode === 'decline') return msg('Skip one')
      if (a.answer && a.labelMessage?.key === 'Yes') return msg('Use one')
    },
  }
}

// The same path continues inside a picker. Omit the active source when
// its existing inspection button already names it.
export function ReactionPath({ view, named, counted }: { view: View; named?: string; counted?: boolean }) {
  const { t, card } = useLanguage()
  const path = view.reaction
  if (!path) return null
  const { parent, source } = path
  const pending = counted ? undefined : path.pending
  const active = source !== named ? source : undefined
  if (!parent && !active && !pending?.length) return null
  const ref = (id: string) => <b data-preview={cards[id].art}>{identityName(card(cards[id]).title)}</b>
  const counts = new Map<string, number>()
  for (const id of pending ?? []) counts.set(id, (counts.get(id) ?? 0) + 1)
  return <div key={source} className="reactionPath" role="status">
    {(parent || active) && <span>
      {parent && !active && t('During ·') + ' '}
      {parent && ref(parent)}
      {parent && active && <Glyph name="arrow" />}
      {!parent && t('Resolving ·') + ' '}
      {active && ref(active)}
    </span>}
    {pending?.length === 1 && <span>{t('Pending ·')} {ref(pending[0])}</span>}
    {pending && pending.length > 1 && <details>
      <summary>{pending.length} {t('pending')}</summary>
      {[...counts].map(([id, n]) => <div key={id}>{ref(id)}{n > 1 && ' ×' + n}</div>)}
    </details>}
  </div>
}

// Name installed copies consistently before and during a scheduled order.
export function triggerPlaces(v: View) {
  const places = new Map<string, Message>()
  for (const s of v.servers) s.root.forEach((f, i) => {
    const many = s.root.some(t => t !== f && t.id === f.id)
    places.set(f.uid, many ? msg('{0} · root {1}', serverName(s.label), i + 1) : serverName(s.label))
  })
  for (const [uid, copy] of rigCopies(v.rig)) places.set(uid, msg('#{0}', copy))
  return places
}

// Keep the active decision separate from the plan for the cards after it.
export function QueuedOrder({ board }: { board: BoardControls }) {
  const { t, title, translate } = useLanguage()
  const { v, disabled, pressed } = board
  const queued = v.reaction?.queued
  if (!queued?.length) return null
  const places = triggerPlaces(v)
  const locations = cardLocations(v)
  const list = queued.map(({ id, uid, subject }, i) =>
    <b key={i} data-preview={cards[id].art} {...board.preview.link(undefined, uid)}>
      {identityName(title(locations.get(uid)?.face ?? { id }))}
      {places.has(uid) && ' · ' + translate(places.get(uid)!)}
      {subject && ' · ' + cardLabel(title({ id: subject }))}
    </b>)
  return <div className="reactionPath orderRemaining">
    {list.length === 1 ? <span>{t('Next ·')} {list[0]}</span> :
      <details key={queued[0].uid}>
        <summary>{t('Next ·')} {list[0]} +{list.length - 1}</summary>
        {list.slice(1).map((ref, i) => <div key={ref.key}>{i + 2}. {ref}</div>)}
      </details>}
    <button className="bare" disabled={disabled} onClick={() => pressed('cancel-order')}
      title={t('Stop following this order after the current ability')}>
      {t('Stop order')}{board.selection?.keys.length ? ' ' + t('& reset picks') : ''}
    </button>
  </div>
}
