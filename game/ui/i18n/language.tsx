import { createContext, useContext, useEffect, useLayoutEffect, useMemo, useState, type ReactNode } from 'react'
import { Select } from '../Select.tsx'
import { local } from '../storage.ts'
import { languages, preferredLocale, translator, type Locale } from './messages.ts'
import { actionCaption, cardLanguage } from './cards.ts'
import { loadCatalog, proseTranslator, type Catalog } from './prose.ts'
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
function language(locale: Locale, catalog?: Catalog) {
  const base = translator(locale, rows)
  const t = catalog ? proseTranslator(catalog, base) : base
  const { title, card } = cardLanguage(locale, t)
  const caption = (value: string, id?: string) => locale === 'en' ? value : actionCaption(value, id, t, card)
  return {
    locale, t, card, caption,
    title: (f: Parameters<typeof title>[0]) => f.id || f.title ? title(f) : t('Facedown'),
  }
}
type Settings = ReturnType<typeof language> & {
  failed?: boolean
  retry?: () => void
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
  // Keep the old screen mounted while switching languages. Ignore a
  // slower response if the player has since chosen another language.
  const [strings, show] = useState(() => language(locale))
  const [failed, fail] = useState(false)
  const [attempt, retry] = useState(0)
  useEffect(() => {
    let current = true
    fail(false)
    if (locale === 'en') show(language('en'))
    else loadCatalog(locale).then(
      catalog => { if (current) show(language(locale, catalog)) },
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
  return <Language.Provider value={value}>{children}</Language.Provider>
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
