import { useLanguage } from '../i18n/language.tsx'
import { Readout } from './Readout.tsx'

export function logClock(locale: string) {
  return {
    short: new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit', hourCycle: 'h23' }),
    date: new Intl.DateTimeFormat(locale, { dateStyle: 'medium' }),
    time: new Intl.DateTimeFormat(locale, { timeStyle: 'long', hourCycle: 'h23' }),
  }
}

export function LogTime({ clock, first, last }: { clock: ReturnType<typeof logClock>; first?: number; last?: number }) {
  const { t } = useLanguage()
  const date = last === undefined ? undefined : clock.date.format(last)
  const short = last === undefined ? '—' : clock.short.format(last)
  const range = first !== last
  const sameDate = !range || first !== undefined && clock.date.format(first) === date
  const heading = date && sameDate ? date : t('Timestamps')
  const precise = (ms?: number) => ms === undefined ? t('Time not recorded')
    : (sameDate ? '' : clock.date.format(ms) + ' · ') + clock.time.format(ms)
  return <Readout className="eventTime" label={heading} localizedLabel icon="clock" preferAbove
    aria-label={date ? date + ' · ' + short : heading}
    help={<>{range && <>{precise(first)}<br />→ </>}{precise(last)}</>}>
    {last === undefined ? short : <time dateTime={new Date(last).toISOString()}>{short}</time>}
  </Readout>
}
