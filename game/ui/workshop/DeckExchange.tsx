import { formatLabel } from '../formatLabel.ts'
import { pending, visibleLimit } from '../disabled.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useCardArt } from '../cards/artwork.ts'
import { useEffect, useMemo, useRef, useState } from 'react'
import { cards, deckStats, fixedList, validate, type Deck } from '../../catalog.ts'
import { deckEndpoint, exportOctgn, fetchDeck, readDeck } from '../deckExchange.ts'
import { AmbiguousCard, exportList, parseList } from '../deckText.ts'
import { defaultFormat, FormatPicker } from '../formatRules.tsx'
import { Glyph } from '../icons.tsx'
import { Modal } from '../shared.tsx'
import type { LocalizeCard } from './search.ts'
import { errorMessage } from '../../engine/messageError.ts'
import { importProblem } from './messages.ts'
import './exchange.css'

const maxLength = 256 * 1024
const tooLarge = 'Choose a single deck under 256 KB.'
const message = (e: unknown) => e instanceof AmbiguousCard ? e : e instanceof Error ? errorMessage(e) : 'Couldn’t read this deck.'

function Summary({ deck, showFormat }: { deck: Deck; showFormat?: boolean }) {
  const cardArt = useCardArt()
  const { t, card, quantity } = useLanguage()
  const identity = card(cards[deck.identity])
  const issues = validate(deck).length
  return <div className={'exchangeSummary ' + deck.side}>
    <img src={cardArt(identity.art)} alt="" />
    <div>
      <h3>{deck.name || t('Untitled deck')}</h3>
      <span>{identity.title}</span>
      <div>{quantity(deckStats(deck).size, 'card')}{showFormat && ' · ' + formatLabel(deck.format, t)} · {issues
        ? <span className="ws-warning">{quantity(issues, 'issue')}</span>
        : <b><Glyph name="check" /> {t('Legal')}</b>}</div>
    </div>
  </div>
}

function preview(input: string, format: string, card?: LocalizeCard, name?: string) {
  if (!input.trim()) return {}
  try {
    if (input.length > maxLength) throw Error(tooLarge)
    const endpoint = deckEndpoint(input)
    return endpoint ? { endpoint } : { deck: name ? parseList(input, format, name, card) : readDeck(input, format, '', card) }
  } catch (e) { return { error: message(e) } }
}

export function ImportDeck({ initialFormat, load, focusField, close }: {
  focusField: boolean
  initialFormat: string
  load: (deck: Deck) => void
  close: () => void
}) {
  const language = useLanguage()
  const { t } = language
  const card = language.locale === 'en' ? undefined : language.card
  const [format, setFormat] = useState(fixedList(initialFormat) ? defaultFormat : initialFormat)
  const [input, edit] = useState('')
  const [sourceFile, setSourceFile] = useState<{ filename: string; deckName: string }>()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<ReturnType<typeof message>>('')
  const request = useRef<AbortController | null>(null)
  const file = useRef<HTMLInputElement>(null)
  const field = useRef<HTMLTextAreaElement>(null)
  const result = useMemo(() => preview(input, format, card, sourceFile?.deckName), [input, format, card, sourceFile])
  const problem = error || result.error
  useEffect(() => {
    if (focusField) field.current?.focus()
    return () => request.current?.abort()
  }, [focusField])

  function change(text: string) {
    edit(text)
    if (!text.trim()) setSourceFile(undefined)
    setError('')
  }
  async function openFile(source: File) {
    setBusy(true)
    try {
      if (source.size > maxLength) throw Error(tooLarge)
      const text = await source.text()
      if (!text.trim()) throw Error('This file is empty. Choose another deck.')
      const deck = readDeck(text, format, source.name, card)
      setSourceFile({ filename: source.name, deckName: deck.name })
      change(exportList(deck))
    } catch (e) {
      change('')
      setError(message(e))
    }
    finally { setBusy(false) }
  }
  async function submit() {
    if (busy) return
    if (result.deck) return load(result.deck)
    if (!result.endpoint) return
    const controller = request.current = new AbortController()
    const timeout = setTimeout(() => controller.abort('timeout'), 12000)
    setBusy(true)
    setError('')
    try {
      const deck = await fetchDeck(result.endpoint, format, controller.signal, card)
      if (!controller.signal.aborted) load(deck)
    } catch (e) {
      setError(controller.signal.reason === 'timeout' ? 'NetrunnerDB timed out. Try again or paste the list.' : message(e))
    } finally {
      clearTimeout(timeout)
      setBusy(false)
    }
  }

  return <Modal label={t('Import deck')} close={close}>
    <div className="deckExchange">
      <h2>{t('Import deck')}</h2>
      <p>{t('Paste a published or shared NetrunnerDB link. For a private deck, paste the list or open an exported file.')}</p>
      <textarea ref={field} aria-label={t('NetrunnerDB link or decklist')} spellCheck={false} autoCapitalize="off"
        readOnly={busy} value={input} onChange={e => change(e.target.value)}
        onPaste={() => setSourceFile(undefined)}
        placeholder={'https://netrunnerdb.com/en/decklist/…\n\n' + t('or paste an identity and card quantities')}
        onKeyDown={e => {
          if (e.key !== 'Enter' || e.nativeEvent.isComposing) return
          if (result.endpoint || (result.deck && (e.ctrlKey || e.metaKey))) {
            e.preventDefault()
            void submit()
          }
        }} />
      <div className="exchangeFiles">
        <input hidden type="file" accept=".txt,.md,.json,.o8d,text/plain" ref={file} onChange={e => {
          const selected = e.target.files?.[0]
          e.target.value = ''
          if (selected) void openFile(selected)
        }} />
        <button onClick={() => file.current?.click()} disabled={pending(busy)}><Glyph name="folder" /> {t('Open file')}</button>
        <span>{sourceFile?.filename || t('Text, Markdown, OCTGN or JSON')}</span>
        {input && !busy && <button className="bare" onClick={() => { change(''); field.current?.focus() }}>{t('Clear')}</button>}
      </div>
      <div className="exchangeResult" aria-live="polite">
        {problem ? <p role="alert">{importProblem(problem, language)}</p>
          : result.deck ? <Summary deck={result.deck} />
          : result.endpoint ? <p>{t('Import will request this')} {result.endpoint.includes('/decklist/') ? t('published list') : t('shared deck')} {t('from NetrunnerDB.')}</p>
          : <p>{t('Opens as a new draft. Your saved decks stay intact.')}</p>}
      </div>
      <footer>
        <fieldset disabled={pending(busy)}><FormatPicker format={format} onChange={setFormat} /></fieldset>
        <button className="primary" disabled={pending(busy) || visibleLimit(!(result.deck || result.endpoint), 'input')} onClick={submit}>
          {t(busy ? 'Reading…' : 'Import deck')} <Glyph name="arrow" />
        </button>
      </footer>
    </div>
  </Modal>
}

function download(deck: Deck, type: 'txt' | 'o8d') {
  const link = document.createElement('a')
  const name = deck.name.trim().replace(/[\\/:*?"<>|]/g, '-') || 'Deck'
  link.download = name + '.' + type
  const text = type === 'txt' ? exportList(deck) : exportOctgn(deck)
  link.href = URL.createObjectURL(new Blob([text], { type: type === 'txt' ? 'text/plain' : 'application/octgn' }))
  link.click()
  setTimeout(() => URL.revokeObjectURL(link.href), 2000)
}

export function ExportDeck({ deck, close }: { deck: Deck; close: () => void }) {
  const { t } = useLanguage()
  const text = exportList(deck)
  const field = useRef<HTMLTextAreaElement>(null)
  const [copy, setCopy] = useState<'idle' | 'copied' | 'manual'>('idle')
  async function copyList() {
    try {
      await navigator.clipboard.writeText(text)
      setCopy('copied')
    } catch {
      field.current?.focus()
      field.current?.select()
      setCopy('manual')
    }
  }
  return <Modal label={t('Export deck')} close={close}>
    <div className="deckExchange">
      <h2>{t('Export deck')}</h2>
      <Summary deck={deck} showFormat />
      <textarea ref={field} aria-label={t('Decklist to copy')} readOnly value={text} spellCheck={false}
        onFocus={e => e.target.select()} />
      <div className="exchangeFiles">
        <button onClick={() => download(deck, 'txt')}><Glyph name="download" /> {t('Text')}</button>
        <button onClick={() => download(deck, 'o8d')}><Glyph name="download" /> {t('OCTGN')}</button>
        <span>{t('OCTGN keeps exact card IDs.')}</span>
      </div>
      <p aria-live="polite">{t(copy === 'manual'
        ? 'Copy the selected text manually, then paste it into NetrunnerDB.'
        : 'Sign in to NetrunnerDB, paste the list and enter the deck name separately.')}</p>
      <footer>
        <button className="primary" onClick={copyList}>
          <Glyph name={copy === 'copied' ? 'check' : 'copy'} /> {t(copy === 'copied' ? 'Copied' : 'Copy list')}
        </button>
        <a href="https://netrunnerdb.com/en/deck/import" target="_blank" rel="noreferrer">
          {t('Open NetrunnerDB')} <Glyph name="launch" />
        </a>
      </footer>
    </div>
  </Modal>
}
