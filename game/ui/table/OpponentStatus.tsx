import { catalogKey } from '../i18n/messages.ts'
import { creditMessage, msg, serverName, type Message } from '../../engine/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { cards } from '../../catalog.ts'
import type { View } from '../../types.ts'
import { Glyph } from '../icons.tsx'
import { cardLabel, identityName } from '../cards/names.ts'
import { waitingOnRun } from './runWindows.ts'
import { capitalize } from './presentation.ts'
import { TurnActivity, TurnRecap, type TurnUpdate } from './LogRecap.tsx'

// Use only public state. A nested effect can switch between an action and
// several private choices without changing whose turn it is.
export function OpponentStatus({ view: v, phase, paused, name, offline, watching, stepping, portrait, recap }: {
  view: View
  portrait: boolean
  recap?: TurnUpdate
  phase: Message
  watching?: boolean
  stepping?: boolean
  paused?: string
  name?: string
  offline?: boolean
}) {
  const { t, title, locale, translate } = useLanguage()
  const seat = capitalize(v.decision)
  const corp = v.decision === 'corp'
  const clicks = v[v.decision].clicks
  const turn = v.decision === v.active && !v.run && v.phase === 'action'
  const access = v.run?.phase === 'encounter-ice' ? undefined : v.accessing
  const card = access && cards[access.id]
  // A private R&D access can follow a successful run elsewhere. The
  // replacement is public even when this seat cannot see the card.
  const location = access?.from ?? (v.run?.replacement ? v.run.replacement.target : v.run?.server)
  const server = v.servers.find(s => s.id === location)?.label
  const decision = turn
    ? locale === 'en' ? seat + '’s turn' : t(corp ? 'Corp turn' : 'Runner turn')
    : translate(msg('Waiting for {0}', msg(corp ? 'Corp' : 'Runner')))
  // The private answer already explains which pass this seat is waiting for.
  const queued = v.movementChoice?.state === 'queued' || v.earlyChoice?.state === 'queued'
  const heading = paused ? t('Play paused') : name || (queued || stepping ? t(corp ? 'Corp' : 'Runner') : decision)
  const credits = v[v.decision].credits
  const resolving = v.reaction?.source
  const scanning = !!access && v.phase === 'access' && !resolving && !v.incomingDamage && !v.psiBid && !v.reaction?.ordering
  const accessLabel = scanning && access.total && access.total > 1
    ? t('Access') + ' ' + access.index + '/' + access.total + ' · ' : t('Accessing') + ' '
  const waiting = waitingOnRun(v)
  const progress = v.responding === v.side ? t('Response requested')
    : v.incomingDamage ? t('Damage prevention') : v.psiBid ? t('Choosing a secret bid')
    : v.reaction?.ordering ? t('Choosing which ability resolves next')
    : resolving ? t('Resolving') + ' ' + identityName(title({ id: resolving }))
    : card
    ? (v.phase === 'access' ? accessLabel : t('Access effect') + ' · ') + cardLabel(title(card))
    : waiting ? t(waiting) : turn ? undefined
    : v.phase === 'mulligan' ? t('Keep or redraw')
    : v.phase === 'choice' ? t('Resolving a choice')
    : v.phase === 'access' ? t('Accessing a card')
    : translate(phase)
  const activity = progress ?? (!clicks ? t('After the last click')
    : locale !== 'en' ? t('Clicks left') + ' · ' + clicks : clicks + (clicks === 1 ? ' click left' : ' clicks left'))
  const detail = paused ? t(catalogKey(paused)) : offline ? t('Offline') + ' · ' + t('Seat reserved')
    : [server && translate(serverName(server)), activity].filter(Boolean).join(' · ')
  const turnClicks = portrait && !paused && !offline && progress === undefined ? clicks : undefined
  return (
    <div className="opponentStatus" role="status" aria-atomic="true" data-stepping={stepping || undefined}>
      <span className="statusLight" aria-hidden="true" data-access-notice={scanning && !watching && !paused && !stepping && !offline || undefined}>
        {paused || offline || stepping ? (
          <Glyph name="pause" />
        ) : (
          <>
            <i />
            <i />
            <i />
          </>
        )}
      </span>
      <div data-recap={!!recap || undefined}>
        <strong title={paused ? undefined : name}>
          <span>{heading}</span>
          {stepping && <span className="creditPool" aria-label={translate(creditMessage(credits))}>{credits}₡</span>}
          {stepping && turn && <span className="clicksLeft" title={activity} aria-label={activity}>
            {clicks}<Glyph name="click" />
          </span>}
        </strong>
        {((!watching && !queued && !stepping) || paused || offline) && <span data-preview={paused || offline ? undefined : resolving ? cards[resolving].art : card?.art}>
          {name && !paused && !offline ? decision + ' · ' + detail : turnClicks !== undefined
            ? <TurnActivity detail={detail} clicks={turnClicks} /> : detail}
        </span>}
        {recap && <TurnRecap {...recap} heading={heading} detail={detail} clicks={turnClicks} />}
      </div>
    </div>
  )
}
