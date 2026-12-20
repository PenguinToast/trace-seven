import { createContext, useContext, useEffect, useLayoutEffect, useMemo, useState, type ReactNode } from 'react'
import { Select } from '../Select.tsx'
import { LoadingBar } from '../LoadingBar.ts'
import { SettingsHelp } from '../SettingsHelp.tsx'
import { local, useStored } from '../storage.ts'
import { languages, preferredLocale, type Locale } from './messages.ts'
import { language, loadLanguage, type Language } from './translator.ts'
import { browserDataEnabled } from '../../browserData.ts'
import { loadHistoricalRules, useHistoricalDemand } from '../cards/historicalRules.ts'
import { RebootNames, rebootFormat } from '../cards/artwork.ts'
import './language.css'
import './download.css'

const key = 'language'
const read = () => {
  const value = local.get(key)
  return value && Object.hasOwn(languages, value) ? value as Locale : undefined
}
export type LogClockFormat = 'auto' | '12' | '24'
type ActiveLanguage = Language & {
  loading?: boolean
  historicalReady?: boolean
  failed?: boolean
  retry?: () => void
}
type Settings = {
  downloading?: Locale
  preference?: Locale
  setLocale: (locale?: Locale) => void
  setLogClock: (format: LogClockFormat) => void
}
const english = { ...language('en'), historicalReady: !browserDataEnabled }
const LanguageContext = createContext<ActiveLanguage>(english)
const SettingsContext = createContext<Settings>({ setLocale: () => {}, setLogClock: () => {} })
const ClockContext = createContext<LogClockFormat>('auto')
export const useClockFormat = () => useContext(ClockContext)

const scoped = new WeakMap<ActiveLanguage, ActiveLanguage>()
export function useLanguage(format?: string) {
  const active = useContext(LanguageContext)
  const inherited = useContext(RebootNames)
  if (!(format === undefined ? inherited : rebootFormat(format))) return active
  let value = scoped.get(active)
  if (!value) {
    value = { ...active, ...active.withRebootNames() }
    scoped.set(active, value)
  }
  return value
}

// Device preference, including guests. Switching languages must not remount
// the account, reconnect the socket or discard an in-progress deck or move.
export function LanguageProvider({ children }: { children: ReactNode }) {
  const [preference, set] = useState(read)
  const [logClock, setLogClock] = useStored<LogClockFormat>('logClock', 'auto')
  const [browser, detect] = useState(() => navigator.languages)
  const locale = preferredLocale(preference, browser)
  const historical = useHistoricalDemand()
  // Wait for the first language before painting card art. On subsequent
  // changes keep the old screen and translator until all data is ready.
  const [strings, show] = useState(() => locale === 'en' ? english : undefined)
  const [failed, fail] = useState(false)
  const [attempt, retry] = useState(0)
  useEffect(() => {
    let current = true
    fail(false)
    if (locale === 'en' && !historical) show(english)
    else Promise.all([loadLanguage(locale, historical), historical && loadHistoricalRules()]).then(
      ([next]) => { if (current) show({ ...next, historicalReady: historical || !browserDataEnabled }) },
      () => {
        if (!current) return
        show(previous => previous ?? english)
        fail(true)
      },
    )
    return () => { current = false }
  }, [locale, historical, attempt])
  const downloading = !failed && (strings?.locale !== locale || historical && !strings?.historicalReady)
    ? locale : undefined
  // Keep card and board consumers on the same translator while a new
  // pack downloads. Changing the clock only updates settings and the log.
  const value = useMemo(() => ({
    ...(strings ?? english), loading: !strings, failed, retry: () => retry(n => n + 1),
  }), [strings, failed])
  const settings = useMemo(() => ({
    downloading, preference, setLogClock, setLocale(next?: Locale) {
      local.set(key, next ?? null)
      set(next)
    },
  }), [downloading, preference, setLogClock])
  useLayoutEffect(() => { document.documentElement.lang = value.locale }, [value.locale])
  useEffect(() => {
    const sync = (e: StorageEvent) => { if (!e.key || e.key === key) set(read()) }
    const change = () => detect(navigator.languages)
    window.addEventListener('storage', sync)
    window.addEventListener('languagechange', change)
    return () => {
      window.removeEventListener('storage', sync)
      window.removeEventListener('languagechange', change)
    }
  }, [])
  return <SettingsContext.Provider value={settings}>
    <ClockContext.Provider value={logClock}>
      <LanguageContext.Provider value={value}>{children}</LanguageContext.Provider>
    </ClockContext.Provider>
  </SettingsContext.Provider>
}

// Keep the live region mounted so it can announce the requested language.
// The control stays available if the player changes their mind.
export function DownloadStatus({ locale }: { locale?: Locale }) {
  const { t } = useLanguage()
  return <span className="downloadStatus" role="status">
    {locale && <>
      <span className="downloadLabel">{t('Loading…')} <span lang={locale}>{languages[locale]}</span></span>
      <LoadingBar />
    </>}
  </span>
}

export function LocaleSettings() {
  const { t, failed, retry } = useLanguage()
  const { preference, setLocale, downloading, setLogClock } = useContext(SettingsContext)
  const logClock = useClockFormat()
  return <>
    <span className="settingName">
      <label htmlFor="language">{t('Language')}</label>
      <SettingsHelp id="language" label={t('Language')}
        help={t('Story audio is in English. Subtitles and game text follow your language.')} />
    </span>
    <div className="localePicker">
      <Select id="language" value={preference ?? ''} aria-describedby="language-note" aria-busy={!!downloading}
        onChange={e => setLocale(e.target.value ? e.target.value as Locale : undefined)}>
        <option value="">{t('Use browser language')}</option>
        {Object.entries(languages).map(([tag, name]) => <option lang={tag} key={tag} value={tag}>{name}</option>)}
      </Select>
      <DownloadStatus locale={downloading} />
    </div>
    {failed && <button onClick={retry}>{t('Retry language download')}</button>}
    <label htmlFor="log-clock">{t('In-game clock')}</label>
    <Select id="log-clock" value={logClock} onChange={e => setLogClock(e.target.value as LogClockFormat)}>
      <option value="auto">{t('Browser default')}</option>
      <option value="12">{t('12-hour')}</option>
      <option value="24">{t('24-hour')}</option>
    </Select>
  </>
}
