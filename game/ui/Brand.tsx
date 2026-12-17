import { useLanguage } from './i18n/language.tsx'
import { Seven, WordmarkArt } from './wordmark.ts'

export function Mark() {
  return (
    <svg viewBox="0 0 48 48" width="43" aria-hidden="true">
      <Seven />
    </svg>
  )
}

export function Wordmark({ caption = false }: { caption?: boolean }) {
  const { t } = useLanguage()
  return (
    <span className="wordmark">
      <WordmarkArt />
      {caption && <span>{t('Unofficial Netrunner game')}</span>}
    </span>
  )
}
