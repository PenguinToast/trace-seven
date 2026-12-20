import { memo, useEffect, useMemo, useState, type ReactNode } from 'react'
import { useClockFormat, useLanguage, type LogClockFormat } from '../i18n/language.tsx'
import { Readout } from './Readout.tsx'
import './logTime.css'

function logClock(locale: string, timed: boolean, live: boolean, format: LogClockFormat) {
  const browser = new Intl.DateTimeFormat(undefined, { hour: 'numeric' }).resolvedOptions()
  const device = new Intl.Locale(browser.locale)
  const game = new Intl.Locale(locale)
  const local = device.language === game.language && device.maximize().script === game.maximize().script
    ? device.baseName : locale
  // Keep the player's clock even if the game language differs from the browser.
  const hour12 = format === 'auto' ? browser.hour12 : format === '12'
  const hourCycle = hour12 ? 'h12' : 'h23'
  const time = new Intl.DateTimeFormat(local, { timeStyle: 'long', hourCycle })
  return {
    timed, live, hour12,
    // Keep the compact clock the same width across regional variants.
    short: new Intl.DateTimeFormat(locale, { hour: hour12 ? 'numeric' : '2-digit', minute: '2-digit', hourCycle }),
    date: new Intl.DateTimeFormat(local, { dateStyle: 'medium' }),
    relative: new Intl.RelativeTimeFormat(local),
    // Some WebKit locales put a numeric UTC offset directly against the hour.
    time: (ms: number) => time.formatToParts(ms).map(({ type, value }, i, parts) =>
      (type === 'hour' || type === 'dayPeriod') && parts[i - 1]?.type === 'timeZoneName' ? ' ' + value : value
    ).join(''),
  }
}

export function useLogClock(timed: boolean, live: boolean) {
  const { locale } = useLanguage()
  const format = useClockFormat()
  return useMemo(() => logClock(locale, timed, live, format), [locale, timed, live, format])
}

export type LogClock = ReturnType<typeof logClock>

type Props = {
  clock: LogClock
  first?: number
  last?: number
  className?: string
  label?: string
  children?: ReactNode
}

export const LogTime = memo(function LogTime({ clock, first, last, className, label, children }: Props) {
  const { t } = useLanguage()
  const [visible, show] = useState(false)
  const [, tick] = useState(0)
  // Only an open tip ticks. Replays and finished games keep their original clock.
  const elapsed = visible && clock.live && last !== undefined ? Date.now() - last : -1
  const recent = elapsed >= 0 && elapsed < 3_600_000
  const unit = elapsed < 60_000 ? 1000 : 60_000
  const n = Math.floor(elapsed / unit)
  useEffect(() => {
    if (!recent) return
    const delay = elapsed < 5000 ? 5000 - elapsed : unit - elapsed % unit
    const timer = setTimeout(() => tick(value => value + 1), delay)
    return () => clearTimeout(timer)
  }, [recent, last, elapsed, unit])
  const age = recent && (elapsed < 5000 ? t('Just now') : clock.relative.format(-n, unit === 1000 ? 'second' : 'minute'))
  const range = first !== last
  const date = last === undefined ? undefined : clock.date.format(last)
  const short = last === undefined ? '—' : clock.short.format(last)
  const precise = (ms?: number) => ms === undefined ? t('Time not recorded') : clock.time(ms)
  const firstDate = visible && range && first !== undefined ? clock.date.format(first) : undefined
  const when = date ? date + ' · ' + short : t('Time not recorded')
  const trigger = className ?? (clock.timed ? 'eventWhen eventTime' : 'eventWhen')
  return <Readout className={'timeReadout ' + trigger} preferAbove
    onTipChange={show} icon={visible ? 'clock' : undefined}
    localizedLabel label={label ? label + ' · ' + when : when}
    heading={visible && (date ?? t('Timestamps'))}
    help={visible && <span className="eventTimes">
      {range && <span>{t('Last')}</span>}
      <span className="eventLast">{precise(last)}</span>
      {age && <span className="eventAge">{age}</span>}
      {range && <>
        <span className="eventFirst">{t('First')}</span>
        <span className="eventFirst">{precise(first)}
          {firstDate && firstDate !== date && <span className="eventDate">{firstDate}</span>}
        </span>
      </>}
    </span>}>
    {children ?? (clock.timed && (last === undefined ? short : <time dateTime={new Date(last).toISOString()}>{short}</time>))}
  </Readout>
})
