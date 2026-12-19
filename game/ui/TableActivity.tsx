import { display } from './i18n/slots.ts'
import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from 'react'
import { useLanguage } from './i18n/language.tsx'
import { Glyph } from './icons.tsx'
import './tableActivity.css'

export const ActivityClock = createContext<{ now: number; relative: Intl.RelativeTimeFormat } | undefined>(undefined)

// One minute timer for the visible directory. Hide stale presence while reconnecting.
export function DirectoryClock({ online, children }: { online: boolean; children: ReactNode }) {
  const { locale } = useLanguage()
  const relative = useMemo(() => new Intl.RelativeTimeFormat(locale, { numeric: 'auto', style: 'narrow' }), [locale])
  const [now, tick] = useState(Date.now)
  useEffect(() => {
    if (!online) return
    tick(Date.now())
    const timer = setInterval(() => tick(Date.now()), 60_000)
    return () => clearInterval(timer)
  }, [online])
  return <ActivityClock.Provider value={online ? { now, relative } : undefined}>{children}</ActivityClock.Provider>
}

export function TableActivity({ count, at, mobile }: { count?: number; at?: number; mobile?: boolean }) {
  const { t } = useLanguage()
  const clock = useContext(ActivityClock)
  if (!clock) return null
  const { now, relative } = clock
  const minutes = at === undefined ? 0 : Math.floor((now - at) / 60_000)
  const time = minutes < 1 ? relative.format(0, 'second')
    : minutes < 60 ? relative.format(-minutes, 'minute')
    : minutes < 1440 ? relative.format(-Math.floor(minutes / 60), 'hour')
    : relative.format(-Math.floor(minutes / 1440), 'day')
  return <>
    {count !== undefined && <span className="mpOnline" data-count={count} data-mobile={!count && mobile || undefined}>
      {count ? t('{count} online', { count }) : t(mobile ? 'Mobile' : 'Offline')}
    </span>}
    {at !== undefined && <time dateTime={new Date(at).toISOString()} aria-label={t('Active {time}', { time: display(time) })}>
      <Glyph name="clock" />{time}
    </time>}
  </>
}
