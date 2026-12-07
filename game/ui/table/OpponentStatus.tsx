import { useLanguage } from '../i18n/language.tsx'
import { cards } from '../../catalog.ts'
import type { View } from '../../types.ts'
import { Glyph } from '../icons.tsx'
import { identityName } from '../cards/names.ts'
import { waitingOnRun } from './runWindows.ts'
import { capitalize } from './presentation.ts'

// Use only public state. A nested effect can switch between an action and
// several private choices without changing whose turn it is.
export function OpponentStatus({ view: v, phase, paused, name, offline, watching }: {
  view: View
  phase: string
  watching?: boolean
  paused?: string
  name?: string
  offline?: boolean
}) {
  const { t, title, locale } = useLanguage()
  const seat = capitalize(v.decision)
  const clicks = v[v.decision].clicks
  const turn = v.decision === v.active && !v.run && v.phase === 'action'
  const access = v.run?.phase === 'encounter-ice' ? undefined : v.accessing
  const card = access && cards[access.id]
  // A private R&D access can follow a successful run elsewhere. The
  // replacement is public even when this seat cannot see the card.
  const location = access?.from ?? (v.run?.replacement ? v.run.replacement.target : v.run?.server)
  const server = v.servers.find(s => s.id === location)?.label
  const decision = turn ? locale === 'en' ? seat + '’s turn' : t(seat + ' turn') : t('Waiting for ' + seat)
  const heading = paused ? t('Play paused') : name || decision
  const resolving = v.reaction?.source
  const scanning = !!access && v.phase === 'access' && !resolving && !v.incomingDamage && !v.psiBid && !v.reaction?.ordering
  const accessLabel = scanning && access.total && access.total > 1
    ? t('Access') + ' ' + access.index + '/' + access.total + ' · ' : t('Accessing') + ' '
  const activity = v.responding === v.side ? 'Response requested'
    : v.incomingDamage ? 'Damage prevention' : v.psiBid ? 'Choosing a secret bid'
    : v.reaction?.ordering ? 'Choosing which ability resolves next'
    : resolving ? t('Resolving') + ' ' + identityName(title({ id: resolving }))
    : card
    ? (v.phase === 'access' ? accessLabel : t('Access effect') + ' · ') + title(card)
    : waitingOnRun(v) ?? (turn && clicks ? locale !== 'en' ? t('Clicks left') + ' · ' + clicks : clicks + (clicks === 1 ? ' click left' : ' clicks left')
    : turn ? 'After the last click'
    : v.phase === 'mulligan' ? 'Keep or redraw'
    : v.phase === 'choice' ? 'Resolving a choice'
    : v.phase === 'access' ? 'Accessing a card'
    : phase)
  const detail = paused ? t(paused) : offline ? t('Offline') + ' · ' + t('Seat reserved')
    : [server && t(server), t(activity)].filter(Boolean).join(' · ')
  return (
    <div className="opponentStatus" role="status" aria-atomic="true">
      <span className="statusLight" aria-hidden="true" data-access-notice={scanning && !watching && !paused && !offline || undefined}>
        {paused || offline ? (
          <Glyph name="pause" />
        ) : (
          <>
            <i />
            <i />
            <i />
          </>
        )}
      </span>
      <div>
        <strong>{heading}</strong>
        {(!watching || paused || offline) && <span data-preview={paused || offline ? undefined : resolving ? cards[resolving].art : card?.art}>
          {name && !paused && !offline && decision + ' · '}{detail}
        </span>}
      </div>
    </div>
  )
}
