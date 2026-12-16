import { useEffect, useLayoutEffect, useRef, useState, type RefObject } from 'react'
import type { PricedLog } from './logReceipts.ts'
import { LogClickCost } from './LogClickCost.tsx'
import { LogText } from './LogTextParts.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { displayLog } from '../i18n/log.ts'
import { Icon } from '../shared.tsx'
import { obscured, watchVisibility } from '../visibility.ts'
import { observeLayout } from './observeLayout.ts'

type Line = { entry: PricedLog; count: number }

// Only keep lines already projected for this seat. Consecutive identical
// actions share a count, just as they do in the full log.
function append(lines: Line[], incoming: PricedLog[]) {
  const next = lines.slice()
  for (const entry of incoming) {
    const last = next.at(-1)
    if (last?.entry.raw === entry.raw && last.entry.clickCost === entry.clickCost) next[next.length - 1] = { entry, count: last.count + 1 }
    else next.push({ entry, count: 1 })
  }
  return next.slice(-2)
}

function readable(stream?: HTMLElement | null) {
  return !!stream && stream.clientHeight >= 26 && getComputedStyle(stream).visibility === 'visible'
}

export function useLogRecap(desk: RefObject<HTMLElement | null>, incoming: PricedLog[] | undefined,
  timeline: string, reading: boolean, layout: string) {
  const [pending, setPending] = useState<Line[]>()
  useLayoutEffect(() => setPending(undefined), [timeline])
  useLayoutEffect(() => {
    if (!incoming) return
    // A visible feed already shows this event. Avoid mounting an unread
    // notice and committing a second update to remove it before paint.
    if (readable(desk.current?.querySelector<HTMLElement>('.recentStream'))) setPending(undefined)
    else setPending(old => incoming.length ? append(old ?? [], incoming) : [])
  }, [desk, incoming])
  useLayoutEffect(() => {
    if (reading) setPending(undefined)
  }, [incoming, reading])
  // A chat split or a tall decision can leave just the log heading.
  // Only watch while there are unseen events, including after the fade.
  useLayoutEffect(() => {
    if (!pending) return
    const stream = desk.current?.querySelector<HTMLElement>('.recentStream')
    if (!stream) return
    const check = () => { if (readable(stream)) setPending(undefined) }
    const stop = observeLayout(check, stream)
    const observer = new MutationObserver(check)
    observer.observe(desk.current!, { subtree: true, attributeFilter: ['data-log-hidden'] })
    return () => { stop(); observer.disconnect() }
  }, [desk, layout, pending])
  return { lines: pending, dismiss: () => setPending([]) }
}

export function LogRecap({ lines, open, dismiss }: { lines: Line[]; open: () => void; dismiss: () => void }) {
  const language = useLanguage()
  const { t } = language
  const ref = useRef<HTMLDivElement>(null)
  const [fading, fade] = useState(false)
  useEffect(() => {
    fade(false)
    const notice = ref.current!
    let timer: number | undefined, finish: number | undefined
    const update = () => {
      if (notice.querySelector(':focus-visible, :popover-open') || obscured(notice) ||
          document.querySelector('.chatPreview, .rewindNotice:popover-open')) {
        clearTimeout(timer)
        clearTimeout(finish)
        timer = undefined
        fade(false)
      } else timer ??= window.setTimeout(() => {
        fade(true)
        finish = window.setTimeout(dismiss, 320)
      }, 6000)
    }
    update()
    const stop = watchVisibility(update)
    const events = new AbortController()
    const { signal } = events
    notice.addEventListener('focusin', update, { signal })
    notice.addEventListener('focusout', update, { signal })
    document.addEventListener('toggle', update, { signal, capture: true })
    return () => { clearTimeout(timer); clearTimeout(finish); stop(); events.abort() }
  }, [lines])
  return <div ref={ref} className={'logNotice ' + (lines.at(-1)!.entry.side ?? '')} data-fading={fading || undefined}>
    <div className="logRecap" onClick={e => {
      if (!(e.target as Element).closest('button')) open()
    }}>
      <button className="bare" aria-haspopup="dialog" aria-label={t('Match log')} onClick={open} title={t('Match log')}>
        <Icon name="log" />
      </button>
      <span>{lines.map(({ entry, count }) => (
        <span key={entry.clickCost + '/' + entry.raw}>{entry.clickCost && <LogClickCost cost={entry.clickCost} />}
          <LogText parts={displayLog(entry, language)} source={entry.raw} />
          {count > 1 && <b className="eventRepeat">×{count}</b>}
        </span>
      ))}</span>
    </div>
    <button className="bare" onClick={dismiss} aria-label={t('Close')}><Icon name="close" /></button>
  </div>
}
