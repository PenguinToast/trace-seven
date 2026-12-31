import type { LocalizedTitle } from '../i18n/slots.ts'
import { catalogKey } from '../i18n/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { memo, useLayoutEffect, useRef, useState } from 'react'
import { observeLayout } from './observeLayout.ts'
import type { Face, Side } from '../../types.ts'
import { isPortrait } from '../../appearance.ts'
import { Portrait, usePortraitLabel } from '../account/Personalize.tsx'
import { Modal } from '../shared.tsx'
import { cardStats } from '../cards/cardStats.ts'
import { CardTokens } from '../cards/CardTokens.tsx'
import { AbilityNotches, abilityLimitNote } from '../cards/AbilityLimits.tsx'
import { Icon } from '../icons.tsx'
import { identityName, originalIdentityName, title as printedTitle } from '../cards/names.ts'
import { useFaceArt } from './presentation.ts'
import { identityReminder } from './identityReminders.ts'
import { playerSeat, type SeatMatch } from './playerSeat.ts'
import { turnFace } from './faceTurn.ts'
import './identityMasthead.css'

// These are familiar names for cramped seats only. The picker, log and
// inspector keep the printed name, including the current side of a flipped ID.
const aliases: Record<string, string> = {
  'Arissana Rocha Nahu': 'Arissana',
  'Captain Padma Isbister': 'Captain Padma',
  'Epiphany Analytica': 'Epiphany',
  'Hiram “0mission” Svensson': '0mission',
  'Restoring Humanity': 'Restoring',
  'Magdalene Keino-Chemutai': 'Magdalene',
  'Nebula Talent Management': 'Nebula Talent',
  'Nyusha "Sable" Sintashta': 'Sable',
  'Ob Superheavy Logistics': 'Ob Logistics',
  'Poétrï Luxury Brands': 'Poétrï',
  'Pravdivost Consulting': 'Pravdivost',
  'René “Loup” Arcemont': 'Loup',
  'Ryō “Phoenix” Ōno': 'Phoenix',
  'Sebastião Souza Pessoa': 'Sebastião',
  'Thunderbolt Armaments': 'Thunderbolt',
  'Virtual Intelligence, P.I.': 'Vic',
}

// Keep the long form whenever the actual type fits. Observing its intrinsic
// width also handles the webfont finishing after the board has mounted.
const FittedLabel = memo(function FittedLabel({ wide, short }: { wide: string; short?: string }) {
  const ref = useRef<HTMLSpanElement>(null)
  useLayoutEffect(() => {
    const line = ref.current
    const full = line?.firstElementChild
    if (!line || !full || !short || short === wide) return
    return observeLayout(() => {
      // Fit the resting text even when a portrait is turning in perspective.
      line.toggleAttribute('data-short', parseFloat(getComputedStyle(full).width) > line.clientWidth)
    }, line, full)
  }, [wide, short])
  if (!short || short === wide) return <>{wide}</>
  return <span className="seatFit" ref={ref}><span>{wide}</span><span>{short}</span></span>
})

const SeatPortrait = memo(function SeatPortrait({ portrait, name, role, identity }: {
  portrait: string; name: string; role: string; identity: LocalizedTitle
}) {
  const { t } = useLanguage()
  const portraitLabel = usePortraitLabel()
  const [open, setOpen] = useState(false)
  const label = t('Portrait') + ' · ' + name
  const picture = <span className="pcPortrait"><Portrait name={portrait} /></span>
  return <>
    <button className="seatPortrait bare" aria-haspopup="dialog" aria-label={label}
      title={label} onClick={() => setOpen(true)}>
      {picture}
    </button>
    {open && <Modal label={label} close={() => setOpen(false)}>
      <div className="seatPortraitDetail">
        <figure>{picture}<figcaption>{portraitLabel(portrait)}</figcaption></figure>
        <div>
          <small>{role}</small>
          <bdi>{name}</bdi>
          <small>{t('Identity')}</small>
          {identity}
        </div>
      </div>
    </Modal>}
  </>
})

type Props = {
  side: Side
  timeline: string
  identity: Face
  choice?: string
  match: SeatMatch
  active: boolean
  ready: boolean
  prepared?: boolean
  hasActionRow: boolean
  expanded: boolean
  toggle: () => void
  select: (identity: Face) => void
}

export function IdentityMasthead({ side, timeline, identity, choice, match, active, ready, prepared, hasActionRow, expanded, toggle, select }: Props) {
  const language = useLanguage()
  const { title, t, translate } = language
  const faceArt = useFaceArt()
  const { self, presence, name, role } = playerSeat(match, side, t)
  const { chapter } = match
  const printed = title(identity)
  const display = identityName(printed)
  const original = originalIdentityName(printedTitle(identity))
  const alias = aliases[original]
  const translated = alias && t(catalogKey(alias))
  // A translated nickname may appear inside the printed name itself.
  // Never shorten a localized title to an unrelated command or English alias.
  const short = alias && (display.match(/[「“„«"]([^」”»“"]+)[」”»“"]/u)?.[1] ??
    (original === display || display.includes(translated) || (alias !== 'Restoring' && translated !== alias) ? translated : undefined))
  const cue = identityReminder(identity)
  const reminder = cue && translate(cue.wide)
  const ownerReminder = hasActionRow ? cue?.owner : undefined
  const compact = ownerReminder ? cue?.ownerShort : cue?.short
  const stats = cardStats(identity, { hosted: true, language })
  const limitNote = abilityLimitNote(identity, t)
  const label = [role, name === role ? undefined : name, presence && t(catalogKey(presence)), printed].filter(Boolean).join(' · ')
  const note = t(ready ? 'Review identity abilities' : 'Inspect identity')
  const details = t(expanded ? 'Hide player details and piles' : 'Show player details and piles')
  const portrait = match.snap.portraits?.[side]
  const usePortrait = chapter && (self || chapter.opponentPortrait)
  const art = faceArt(identity)
  // Key just the paint, never the button. On a public face change the
  // outgoing strip already has the correct art, locale and fitted text.
  const key = identity.id + '/' + (identity.face ?? 0)
  const strip = useRef<HTMLDivElement>(null)
  const previous = useRef<{ scope: string; strip: HTMLDivElement }>(undefined)
  const scope = timeline + '/' + identity.uid
  useLayoutEffect(() => {
    const front = strip.current!
    const old = previous.current
    previous.current = { scope, strip: front }
    if (old?.scope !== scope || old.strip === front || front.closest('.still, [data-seek]')) return
    let stop: (() => void) | undefined
    // Measure the resting portrait for ability trails before turning it.
    queueMicrotask(() => {
      if (strip.current === front && previous.current?.scope === scope)
        stop = turnFace(front, old.strip, 'X')
    })
    return () => stop?.()
  }, [scope, key])
  return (
    <div className="seatRibbon">
      <button
        className="bare ident"
        data-suppressed={identity.suppressed?.source}
        aria-current={active || undefined}
        data-ready={ready || undefined}
        data-action-note={choice ? note + ' · ' + choice : note}
        data-choice-end={choice && identity.uid}
        data-preview={art}
        data-limit-note={limitNote}
        data-uid={identity.uid}
        data-prepared={prepared || undefined}
        onClick={() => select(identity)}
        aria-label={label + ' · ' + note}
        aria-description={[choice, ...stats.map(s => s.description), reminder, limitNote].filter(Boolean).join('. ') || undefined}
        title={label}
      >
        <div className="identityFace" key={key} ref={strip}>
          <span className={'avatar ' + side}
            data-voice={self ? undefined : chapter?.opponentPortrait}
            data-portrait={usePortrait || undefined}
            style={!usePortrait && art ? { backgroundImage: 'url(' + art + ')' } : undefined}
            aria-hidden="true"
          />
          <div className="seatCopy">
            <small className="seatByline">
              {name !== role && name.length <= 16 && <span className="seatRole">{role} · </span>}
              {presence && <i className="seatPresence" data-status={presence} />}
              {presence === 'Offline' && <span>{t('Offline ·')} </span>}
              <bdi>{name}</bdi>
            </small>
            <CardTokens stats={stats} />
            {limitNote && <AbilityNotches face={identity} />}
            <h3><FittedLabel wide={display} short={short} /></h3>
            {side === 'runner' && !!match.snap.view.runner.tags &&
              <span className="tagMarker" aria-hidden="true"><Icon name="tags" /></span>}
          </div>
          {reminder && <span className="identityReminder">
            <FittedLabel wide={ownerReminder ? translate(ownerReminder) : reminder} short={compact && translate(compact)} />
          </span>}
        </div>
      </button>
      {isPortrait(portrait) && <SeatPortrait key={side}
        portrait={portrait} name={name} role={role} identity={printed} />}
      <button className="seatToggle bare" aria-expanded={expanded}
        title={details} aria-label={details + ' · ' + display} onClick={toggle}>
        <svg aria-hidden="true" viewBox="0 0 16 16" width="16">
          <path d="m3 6 5 5 5-5" fill="none" stroke="currentColor" strokeWidth="1.7" />
        </svg>
      </button>
      {expanded && <span className="expandedSeatName">
        {name !== role && role + ' · '}<bdi>{name}</bdi>{presence && ' · ' + t(catalogKey(presence))}
      </span>}
    </div>
  )
}
