import { Fragment, useEffect, useLayoutEffect, useRef, useState, type RefObject } from 'react'
import type { PricedLog } from './logReceipts.ts'
import { LogClickCost } from './LogClickCost.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { displayLog } from '../i18n/log.ts'
import { Icon } from '../shared.tsx'
import { richPart } from '../richText.tsx'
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

export function useLogRecap(desk: RefObject<HTMLElement | null>, incoming: PricedLog[] | undefined,
  timeline: string, reading: boolean, layout: string) {
  const [pending, setPending] = useState<Line[]>()
  useLayoutEffect(() => setPending(undefined), [timeline])
  useLayoutEffect(() => {
    if (incoming) setPending(old => incoming.length ? append(old ?? [], incoming) : [])
  }, [incoming])
  useLayoutEffect(() => {
    if (reading) setPending(undefined)
  }, [incoming, reading])
  // A chat split or a tall decision can leave just the log heading.
  // Only watch while there are unseen events, including after the fade.
  useLayoutEffect(() => {
    if (!pending) return
    const stream = desk.current?.querySelector<HTMLElement>('.recentStream')
    if (!stream) return
    const check = () => {
      if (stream.clientHeight >= 26 && getComputedStyle(stream).visibility === 'visible') setPending(undefined)
    }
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
  const [held, hold] = useState(false)
  const [fading, fade] = useState(false)
  useEffect(() => {
    fade(false)
    if (held) return
    let timer: number | undefined, finish: number | undefined
    const update = () => {
      if (obscured(ref.current) || document.querySelector('.chatPreview, .rewindNotice:popover-open')) {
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
    document.addEventListener('toggle', update, true)
    return () => { clearTimeout(timer); clearTimeout(finish); stop(); document.removeEventListener('toggle', update, true) }
  }, [lines, held])
  return <div ref={ref} className={'logNotice ' + (lines.at(-1)!.entry.side ?? '')} data-fading={fading || undefined}
    onFocus={() => hold(true)} onBlur={() => hold(false)}>
    <button className="bare logRecap" aria-haspopup="dialog" onClick={open} title={t('Match log')}>
      <Icon name="log" />
      <span>{lines.map(({ entry, count }, i) => (
        <span key={i}>{entry.clickCost && <LogClickCost cost={entry.clickCost} />}
          {displayLog(entry, language).map((part, j) => <Fragment key={j}>{richPart(part)}</Fragment>)}
          {count > 1 && <b className="eventRepeat">×{count}</b>}
        </span>
      ))}</span>
    </button>
    <button className="bare" onClick={dismiss} aria-label={t('Close')}><Icon name="close" /></button>
  </div>
}
