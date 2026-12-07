// Order of the translations in each message row. English is the source key.
export const translated = ['ca', 'de', 'es', 'fr', 'it', 'ja', 'ko', 'pl', 'pt', 'ru', 'zh-Hans', 'zh-Hant'] as const
export type Locale = 'en' | typeof translated[number]
export const languages: Record<Locale, string> = {
  en: 'English', ca: 'Català', de: 'Deutsch', es: 'Español', fr: 'Français', it: 'Italiano',
  ja: '日本語', ko: '한국어', pl: 'Polski', pt: 'Português', ru: 'Русский',
  'zh-Hans': '简体中文', 'zh-Hant': '繁體中文',
}

export function preferredLocale(saved: unknown, preferences: readonly string[]): Locale {
  if (typeof saved === 'string' && Object.hasOwn(languages, saved)) return saved as Locale
  for (const tag of preferences) {
    try {
      const locale = new Intl.Locale(tag)
      const lang = locale.language
      if (lang === 'zh') return locale.maximize().script === 'Hant' ? 'zh-Hant' : 'zh-Hans'
      if (Object.hasOwn(languages, lang)) return lang as Locale
    } catch { /* Ignore malformed language tags and try the next preference. */ }
  }
  return 'en'
}

type Row = readonly string[] & { length: typeof translated.length }
type Messages = Record<string, Row>
export function messages(rows: Messages) { return rows }

// Interpolate only after lookup. Names and other user input can contain
// dollar signs or even another placeholder, and must stay literal.
export type MessageValues = Record<string, string | number>
export function formatMessage(text: string, values?: MessageValues) {
  if (!values) return text
  return text.replace(/\{(\w+)\}/g, (slot, name) =>
    Object.hasOwn(values, name) ? String(values[name]) : slot)
}
export type Translate = typeof formatMessage

export function translator(locale: Locale, rows: Messages): Translate {
  if (locale === 'en') return formatMessage
  const index = translated.indexOf(locale)
  return (text, values) => formatMessage(Object.hasOwn(rows, text) ? rows[text][index] || text : text, values)
}
