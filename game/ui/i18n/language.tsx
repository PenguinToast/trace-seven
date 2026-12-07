import { createContext, useContext, useEffect, useLayoutEffect, useMemo, useState, type ReactNode } from 'react'
import { Select } from '../Select.tsx'
import { local } from '../storage.ts'
import { languages, preferredLocale, type Locale } from './messages.ts'
import { language, loadLanguage, type Language } from './translator.ts'
import './language.css'

const key = 'language'
const read = () => {
  const value = local.get(key)
  return value && Object.hasOwn(languages, value) ? value as Locale : undefined
}
type Settings = Language & {
  failed?: boolean
  retry?: () => void
  preference?: Locale
  setLocale: (locale?: Locale) => void
}
const LanguageContext = createContext<Settings>({ ...language('en'), setLocale: () => {} })
export const useLanguage = () => useContext(LanguageContext)

// Device preference, including guests. Switching languages must not remount
// the account, reconnect the socket or discard an in-progress deck or move.
export function LanguageProvider({ children }: { children: ReactNode }) {
  const [preference, set] = useState(read)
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
    ...strings, preference, failed, retry: () => retry(n => n + 1), setLocale(next?: Locale) {
      local.set(key, next ?? null)
      set(next)
    },
  }), [strings, preference, failed])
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

export function LanguagePicker() {
  const { t, preference, setLocale, failed, retry } = useLanguage()
  return <div className="languagePicker">
    <label htmlFor="language">{t('Language')}</label>
    <Select id="language" value={preference ?? ''} aria-describedby="language-note"
      onChange={e => setLocale(e.target.value ? e.target.value as Locale : undefined)}>
      <option value="">{t('Use browser language')}</option>
      {Object.entries(languages).map(([tag, name]) => <option lang={tag} key={tag} value={tag}>{name}</option>)}
    </Select>
    <p id="language-note">{failed
      ? <button onClick={retry}>{t('Retry language download')}</button>
      : t('Story audio is in English. Subtitles and game text follow your language.')}</p>
  </div>
}
