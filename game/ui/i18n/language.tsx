import { createContext, useContext, useEffect, useLayoutEffect, useMemo, useState, type ReactNode } from 'react'
import { Select } from '../Select.tsx'
import { SettingsHelp } from '../SettingsHelp.tsx'
import { local, useStored } from '../storage.ts'
import { languages, preferredLocale, type Locale } from './messages.ts'
import { language, loadLanguage, type Language } from './translator.ts'
import './language.css'

const key = 'language'
const read = () => {
  const value = local.get(key)
  return value && Object.hasOwn(languages, value) ? value as Locale : undefined
}
export type LogClockFormat = 'auto' | '12' | '24'
type Settings = Language & {
  failed?: boolean
  retry?: () => void
  preference?: Locale
  setLocale: (locale?: Locale) => void
  logClock: LogClockFormat
  setLogClock: (format: LogClockFormat) => void
}
const LanguageContext = createContext<Settings>({
  ...language('en'), setLocale: () => {}, logClock: 'auto', setLogClock: () => {},
})
export const useLanguage = () => useContext(LanguageContext)

// Device preference, including guests. Switching languages must not remount
// the account, reconnect the socket or discard an in-progress deck or move.
export function LanguageProvider({ children }: { children: ReactNode }) {
  const [preference, set] = useState(read)
  const [logClock, setLogClock] = useStored<LogClockFormat>('logClock', 'auto')
  const [browser, detect] = useState(() => navigator.languages)
  const locale = preferredLocale(preference, browser)
  // Keep the old screen mounted while switching languages. Ignore a
  // slower response if the player has since chosen another language.
  const [strings, show] = useState(() => language(locale))
  const [failed, fail] = useState(false)
  const [attempt, retry] = useState(0)
  useEffect(() => {
    let current = true
    fail(false)
    if (locale === 'en') show(language('en'))
    else loadLanguage(locale).then(
      next => { if (current) show(next) },
      () => { if (current) { show(language(locale)); fail(true) } },
    )
    return () => { current = false }
  }, [locale, attempt])
  const value = useMemo(() => ({
    ...strings, preference, failed, logClock, setLogClock, retry: () => retry(n => n + 1), setLocale(next?: Locale) {
      local.set(key, next ?? null)
      set(next)
    },
  }), [strings, preference, failed, logClock])
  useLayoutEffect(() => { document.documentElement.lang = strings.locale }, [strings.locale])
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
  return <LanguageContext.Provider value={value}>{children}</LanguageContext.Provider>
}

export function LocaleSettings() {
  const { t, preference, setLocale, failed, retry, logClock, setLogClock } = useLanguage()
  return <>
    <span className="settingName">
      <label htmlFor="language">{t('Language')}</label>
      <SettingsHelp id="language" label={t('Language')}
        help={t('Story audio is in English. Subtitles and game text follow your language.')} />
    </span>
    <Select id="language" value={preference ?? ''} aria-describedby="language-note"
      onChange={e => setLocale(e.target.value ? e.target.value as Locale : undefined)}>
      <option value="">{t('Use browser language')}</option>
      {Object.entries(languages).map(([tag, name]) => <option lang={tag} key={tag} value={tag}>{name}</option>)}
    </Select>
    {failed && <button onClick={retry}>{t('Retry language download')}</button>}
    <label htmlFor="log-clock">{t('Match log clock')}</label>
    <Select id="log-clock" value={logClock} onChange={e => setLogClock(e.target.value as LogClockFormat)}>
      <option value="auto">{t('Browser default')}</option>
      <option value="12">{t('12-hour')}</option>
      <option value="24">{t('24-hour')}</option>
    </Select>
  </>
}
