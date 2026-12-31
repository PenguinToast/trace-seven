import { Fragment, memo, useCallback, useEffect, useLayoutEffect, useRef, useState, type RefObject } from 'react'
import type { ChangeStep } from './changeSummary.ts'
import { appendRecap, type IncomingLog, type RecapEntry } from './recapEntries.ts'
import { LogClickCost } from './LogClickCost.tsx'
import { LogText } from './LogTextParts.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { displayLog } from '../i18n/log.ts'
import { Glyph, Icon, type IconName } from '../icons.tsx'
import { obscured, watchVisibility } from '../visibility.ts'
import { observeLayout } from './observeLayout.ts'
import { useRecapSwipe } from './useRecapSwipe.ts'

function readable(stream?: HTMLElement | null) {
  return !!stream && stream.clientHeight >= 26 && getComputedStyle(stream).visibility === 'visible'
}

// A timed-out turn panel keeps the trail for the next move. A deliberate
// dismissal or a gap starts a fresh trail, leaving the unread dot in place.
export function useLogRecap(desk: RefObject<HTMLElement | null>, incoming: IncomingLog[] | undefined,
  batch: ChangeStep | undefined, timeline: string, reading: boolean, layout: string, logOnly: boolean) {
  const [pending, setPending] = useState<{ lines: RecapEntry[]; quiet?: boolean }>()
  const dismiss = useCallback(() => setPending({ lines: [] }), [])
  const quiet = useCallback(() => setPending(old => old?.lines.length && !old.quiet ? { ...old, quiet: true } : old), [])
  useLayoutEffect(() => setPending(undefined), [timeline])
  useLayoutEffect(() => {
    if (!incoming) return
    if (reading || readable(desk.current?.querySelector<HTMLElement>('.recentStream'))) setPending(undefined)
    else setPending(old => ({
      lines: batch && incoming.length ? appendRecap(old?.lines ?? [], incoming, batch) : [],
      quiet: logOnly,
    }))
  }, [desk, incoming, batch])
  useLayoutEffect(() => {
    if (reading) setPending(undefined)
    else if (logOnly) quiet()
  }, [reading, logOnly, quiet])
  // A chat split or a tall decision can leave just the log heading.
  // Keep one observer while unread, even as moves arrive or the bar folds.
  const unread = !!pending
  useLayoutEffect(() => {
    if (!unread) return
    const stream = desk.current?.querySelector<HTMLElement>('.recentStream')
    if (!stream) return
    const check = () => { if (readable(stream)) setPending(undefined) }
    const stop = observeLayout(check, stream)
    const observer = new MutationObserver(check)
    observer.observe(desk.current!, { subtree: true, attributeFilter: ['data-log-hidden'] })
    return () => { stop(); observer.disconnect() }
  }, [desk, layout, unread])
  return { unread, lines: pending?.quiet ? undefined : pending?.lines, count: pending?.lines.length, dismiss, quiet }
}

function symbol(item: RecapEntry): IconName {
  if (item.played) return 'deck'
  if (item.drawn) return 'hand'
  if (item.server) return item.entry.kind === 'run' ? 'arrow' : 'grid'
  if (item.refund) return 'undo'
  if (item.net !== undefined || item.gained) return 'credits'
  if (item.entry.kind === 'ice') return 'bolt'
  return item.entry.side ?? 'log'
}

// A short label is only a shortcut to the full localized log. Preserve the
// original sentence for effects without a recognized, public subject.
const ShortUpdate = memo(function ShortUpdate({ item, icon }: { item: RecapEntry; icon?: boolean }) {
  const language = useLanguage()
  const { t, translate } = language
  const { entry, count, paid, gained, net, drawn, played, server } = item
  const full = translate(entry.message)
  const source = gained && entry.message.key === '@join' && entry.message.args?.[1]
  const label = played ? translate(played)
    : item.encounter ? translate(item.encounter)
    : item.fullBreak ? t('Break')
    : item.refund ? t('Refund')
    : typeof source === 'object' ? translate(source)
    : server ? t(entry.kind === 'run' ? 'Run' : entry.kind === 'ice' ? 'Ice' : 'Install') + ' · ' + translate(server)
    : drawn && entry.message.key !== '@join' ? t('Draw') + ' ' + drawn * count
    : gained && entry.message.key !== '@join' ? '+' + gained * count + '₡'
    : full
  const cost = paid && !item.payout && (played || server || item.fullBreak) ? -paid : undefined
  const amount = net ?? (item.refund || source ? gained : cost)
  return <span className="logShort" title={full}>
    {icon && (!gained || played || item.refund) && <Glyph name={symbol(item)} />}
    <span>{label}</span>
    {amount !== undefined && <b>{amount < 0 ? '−' : '+'}{Math.abs(amount)}₡</b>}
  </span>
})

function Trail({ items, icons }: { items: RecapEntry[]; icons?: boolean }) {
  return items.map((item, i) => <Fragment key={item.at}>
    {!!i && <Glyph name="chevron" />}
    <ShortUpdate item={item} icon={icons} />
  </Fragment>)
}

const Summary = memo(function Summary({ item, open }: { item: RecapEntry; open: () => void }) {
  const language = useLanguage()
  const { t } = language
  const { entry, count, paid, payout, gained, net, drawn } = item
  const clicks = entry.clickCost && <LogClickCost cost={entry.clickCost} />
  // Page translation can move several inline elements under one wrapper.
  // Replace the sentence as a unit, keeping the log button and swipe target.
  // Older views without a log count have no positive caption ordinal.
  const caption = item.at > 0 ? item.at : JSON.stringify(entry.message)
  const total = net !== undefined ? { label: t('Net'), amount: (net < 0 ? '−' : '+') + Math.abs(net) + '₡' }
    : payout ? undefined
    : paid && (item.played || item.server || item.fullBreak) ? { label: t('Cost'), amount: paid + '₡' }
    : gained ? { label: t(item.refund ? 'Refund' : 'Credits'), amount: '+' + gained * count + '₡' }
    : drawn ? { label: t('Draw'), amount: '+' + drawn * count }
    : undefined
  return <div className="logSummary" onClick={e => {
    if (!(e.target as Element).closest('button, .statTip')) open()
  }}>
    <button className="bare logAction" aria-haspopup="dialog" aria-label={t('Match log')} onClick={open} title={t('Match log')}>
      <Icon name={symbol(item)} />
    </button>
    <div className="logCaption" key={language.locale + ':' + caption}>
      <div>{!payout && clicks}
        <LogText parts={displayLog(entry, language)} source={entry.raw} />
        {count > 1 && <b className="eventRepeat">×{count}</b>}
      </div>
      {payout && <div className="logAmounts">{clicks}−{paid}₡ <Glyph name="arrow" /> +{gained}₡</div>}
    </div>
    {total && <div className="logTotal">
      <span>{total.amount}</span>
      <small>{total.label}</small>
    </div>}
  </div>
})

function useRecapTimeout(ref: RefObject<HTMLElement | null>, lines: RecapEntry[], fold?: (lines: RecapEntry[]) => void) {
  useEffect(() => {
    if (!fold) return
    const notice = ref.current!
    let timer: number | undefined
    let pressed = false
    const update = () => {
      if (pressed || notice.querySelector(':focus-visible, :popover-open') || obscured(notice) ||
          document.querySelector('.chatPreview, .rewindNotice:popover-open')) {
        clearTimeout(timer)
        timer = undefined
      } else timer ??= window.setTimeout(() => fold(lines), 6000)
    }
    update()
    const stop = watchVisibility(update)
    const events = new AbortController()
    const { signal } = events
    notice.addEventListener('focusin', update, { signal })
    notice.addEventListener('focusout', update, { signal })
    const release = () => { pressed = false; update() }
    notice.addEventListener('pointerdown', () => { pressed = true; update() }, { signal })
    notice.addEventListener('pointerup', release, { signal })
    notice.addEventListener('pointercancel', release, { signal })
    notice.addEventListener('lostpointercapture', release, { signal })
    document.addEventListener('toggle', update, { signal, capture: true })
    return () => { clearTimeout(timer); stop(); events.abort() }
  }, [ref, lines, fold])
}

type RecapProps = { lines: RecapEntry[]; open: () => void; dismiss: () => void }
export type TurnUpdate = RecapProps & { quiet: () => void }

export function TurnActivity({ detail, clicks }: { detail: string; clicks: number }) {
  return <span className="turnActivity">
    <span>{detail}</span>
    <span role="img" aria-label={detail}>{clicks}<Glyph name="click" /></span>
  </span>
}

export const TurnRecap = memo(function TurnRecap({ lines, open, dismiss, quiet, heading, detail, clicks }: TurnUpdate & {
  heading: string; detail: string; clicks?: number
}) {
  const { t } = useLanguage()
  const ref = useRef<HTMLDivElement>(null)
  useRecapTimeout(ref, lines, quiet)
  const swipe = useRecapSwipe(lines, dismiss, true)
  const latest = lines.at(-1)!
  return <div className="turnUpdate" ref={ref} {...swipe}>
    <button className="bare turnRecap" aria-haspopup="dialog" onClick={open} title={t('Match log')}>
      <span className="turnLine"><b>{heading}</b><span>· {clicks === undefined ? <span>{detail}</span> : <TurnActivity detail={detail} clicks={clicks} />}</span></span>
      <span className="turnTrail">
        {lines.length > 1 && <span className="turnPast">
          <span role="img" aria-label={t('Earlier') + ' · ' + (lines.length - 1)}><Glyph name="archive" />{lines.length - 1}</span>
          <Trail items={lines.slice(0, -1)} /><Glyph name="chevron" />
        </span>}
        <ShortUpdate item={latest} key={latest.at} />
        <Glyph name="up" />
      </span>
    </button>
    <button className="bare logDismiss" onClick={dismiss} aria-label={t('Close')}><Icon name="close" /></button>
  </div>
})

export const LogRecap = memo(function LogRecap({ lines, open, dismiss }: RecapProps) {
  const { t } = useLanguage()
  const ref = useRef<HTMLDivElement>(null)
  const [folded, fold] = useState<RecapEntry[]>()
  // A new array means a fresh update, even if only the count changed.
  const compact = folded === lines
  const swipe = useRecapSwipe(lines, dismiss)
  useRecapTimeout(ref, lines, compact ? undefined : fold)
  const latest = lines.at(-1)!
  return <div ref={ref} className={'logNotice ' + (latest.entry.side ?? '')}
    data-compact={compact || undefined} {...swipe}>
    {compact ? <button className="bare logExpand" aria-expanded={false} onClick={e => {
      fold(undefined)
      if (!e.detail) requestAnimationFrame(() => ref.current?.querySelector<HTMLButtonElement>('.logAction')?.focus({ preventScroll: true }))
    }}>
      <Icon name="archive" /><Trail items={lines} /><Glyph name="down" />
    </button> : <>
      <Summary item={latest} open={open} />
      {lines.length > 1 && <button className="bare logEarlier" aria-haspopup="dialog" onClick={open}>
        <span><Glyph name="archive" />{t('Earlier')}</span>
        <Trail items={lines.slice(0, -1)} icons />
      </button>}
    </>}
    <button className="bare logDismiss" onClick={dismiss} aria-label={t('Close')}><Icon name="close" /></button>
  </div>
})
