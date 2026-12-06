import { useRef, useState } from 'react'
import { useLanguage } from './i18n/language.tsx'
import { Glyph } from './icons.tsx'
import './pagination.css'

export function clampPage(page: number, total: number, size: number) {
  return Math.max(0, Math.min(page, Math.ceil(total / size) - 1))
}

type Props = {
  label: string
  page: number
  size: number
  total: number
  select: (page: number) => void
  disabled?: boolean
}

// Pages are zero-based everywhere except the label and jump field. Keep
// the number of controls fixed even for directories with thousands of pages.
export function Pagination(props: Props) {
  if (props.total <= props.size) return null
  return <PageControls key={props.page} {...props} />
}

function PageControls({ label, page, total, size, select, disabled }: Props) {
  const { t, locale } = useLanguage()
  const [draft, edit] = useState<string>()
  const start = page * size + 1
  const last = Math.ceil(total / size)
  const heading = t('Page {page} of {total}')
    .replace('{page}', (page + 1).toLocaleString(locale))
    .replace('{total}', last.toLocaleString(locale))
  const range = t('{range} of {total}')
    .replace('{range}', start.toLocaleString(locale) + '–' + Math.min(total, start + size - 1).toLocaleString(locale))
    .replace('{total}', total.toLocaleString(locale))
  const target = Number(draft)
  const valid = Number.isInteger(target) && target >= 1 && target <= last
  const summary = useRef<HTMLButtonElement>(null)
  function cancel() {
    edit(undefined)
    requestAnimationFrame(() => summary.current?.focus({ preventScroll: true }))
  }
  function go() {
    if (!valid || disabled) return
    if (target === page + 1) cancel()
    else select(target - 1)
  }
  return <div className="pagination" role="group" aria-label={t(label)}>
    <button type="button" disabled={disabled || !page} aria-label={t('Previous page')} onClick={() => select(page - 1)}>
      <Glyph name="previous" /><span>{t('Previous')}</span>
    </button>
    {draft === undefined ? <button type="button" className="pageSummary" ref={summary} disabled={disabled}
      aria-label={t('Jump to page')} title={t('Jump to page')} aria-description={heading + ', ' + range}
      onClick={() => edit(String(page + 1))}>
      <span>{heading} <Glyph name="edit" /></span>
      <span>{range}</span>
    </button> : <div className="pageJump">
      <input autoFocus inputMode="numeric" aria-label={t('Page number')}
        aria-description={t('1 to {max}').replace('{max}', last.toLocaleString(locale))}
        aria-invalid={!valid} value={draft} disabled={disabled} maxLength={9}
        onFocus={e => e.currentTarget.select()} onChange={e => edit(e.target.value.replace(/\D/g, ''))}
        onKeyDown={e => {
          if (e.key !== 'Escape' && e.key !== 'Enter') return
          e.preventDefault()
          e.stopPropagation()
          if (e.key === 'Escape') cancel()
          else go()
        }} />
      <button type="button" disabled={disabled || !valid} onClick={go}>{t('Go')}</button>
      <button type="button" aria-label={t('Cancel page jump')} onClick={cancel}><Glyph name="close" /></button>
    </div>}
    <button type="button" disabled={disabled || page + 1 >= last} aria-label={t('Next page')} onClick={() => select(page + 1)}>
      <span>{t('Next')}</span><Glyph name="chevron" />
    </button>
  </div>
}
