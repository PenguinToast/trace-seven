import { createContext, useContext, useEffect, useLayoutEffect, useMemo, useState, type ReactNode } from 'react'
import { Select } from '../Select.tsx'
import { local } from '../storage.ts'
import { languages, preferredLocale, translator, type Locale } from './messages.ts'
import { actionCaption, cardLanguage } from './cards.ts'
import { common } from './common.ts'
import { shell } from './shell.ts'
import { workshop } from './workshop.ts'
import { lobby } from './lobby.ts'
import { table } from './table.ts'
import './language.css'

const rows = { ...common, ...shell, ...workshop, ...lobby, ...table, Identity: common.identity }
const key = 'language'
const read = () => {
  const value = local.get(key)
  return value && Object.hasOwn(languages, value) ? value as Locale : undefined
}
function language(locale: Locale) {
  const t = translator(locale, rows)
  const { title, card } = cardLanguage(locale)
  const caption = (value: string, id?: string) => locale === 'en' ? value : actionCaption(value, id, t, card)
  return {
    locale, t, card, caption,
    title: (f: Parameters<typeof title>[0]) => f.id || f.title ? title(f) : t('Facedown'),
  }
}
type Settings = ReturnType<typeof language> & {
  preference?: Locale
  setLocale: (locale?: Locale) => void
}
const Language = createContext<Settings>({ ...language('en'), setLocale: () => {} })
export const useLanguage = () => useContext(Language)

// Device preference, including guests. Switching languages must not remount
// the account, reconnect the socket or discard an in-progress deck or move.
export function LanguageProvider({ children }: { children: ReactNode }) {
  const [preference, set] = useState(read)
  const [browser, detect] = useState(() => navigator.languages)
  const locale = preferredLocale(preference, browser)
  const strings = useMemo(() => language(locale), [locale])
  const value = useMemo(() => ({
    ...strings, preference, setLocale(next?: Locale) {
      local.set(key, next ?? null)
      set(next)
    },
  }), [strings, preference])
  useLayoutEffect(() => { document.documentElement.lang = locale }, [locale])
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
  return <Language.Provider value={value}>{children}</Language.Provider>
}

export function LanguagePicker() {
  const { t, preference, setLocale } = useLanguage()
  return <div className="languagePicker">
    <label htmlFor="language">{t('Language')}</label>
    <Select id="language" value={preference ?? ''} aria-describedby="language-note"
      onChange={e => setLocale(e.target.value ? e.target.value as Locale : undefined)}>
      <option value="">{t('Use browser language')}</option>
      {Object.entries(languages).map(([tag, name]) => <option lang={tag} key={tag} value={tag}>{name}</option>)}
    </Select>
    <p id="language-note">{t('Some cards and game text are only available in English.')}</p>
  </div>
}
