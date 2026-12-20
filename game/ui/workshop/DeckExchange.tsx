import { formatLabel } from '../formatLabel.ts'
import { pending, visibleLimit } from '../disabled.ts'
import { useLanguage } from '../i18n/language.tsx'
import { usePoolArtwork } from '../cards/artwork.ts'
import { secondaryIdentity } from '../cards/names.ts'
import { useEffect, useMemo, useRef, useState } from 'react'
import { cards, deckStats, formatSpec, validate, type Deck } from '../../catalog.ts'
import { deckEndpoint, exportOctgn, fetchDeck, isRetekiEndpoint, readDeck } from '../deckExchange.ts'
import { AmbiguousCard, canShareOnReteki, exportList, identifiesReboot, parseList } from '../deckText.ts'
import { opaque } from '../../engine/messageFormat.ts'
import { FormatPicker, SeatEdition } from '../formatRules.tsx'
import { chosenFormat, type RuleChoice } from '../../ruleChoice.ts'
import { useRuleChoices } from '../useRuleChoices.ts'
import type { WorkshopRoom } from '../deckDraft.ts'
import { DisabledButton } from '../DisabledButton.tsx'
import { Glyph } from '../icons.tsx'
import { Modal } from '../shared.tsx'
import type { LocalizeCard } from './search.ts'
import { errorMessage } from '../../engine/messageError.ts'
import { importProblem } from './messages.ts'
import './exchange.css'

const maxLength = 256 * 1024
const tooLarge = 'Choose a single deck under 256 KB.'
const message = (e: unknown) => e instanceof AmbiguousCard ? e : e instanceof Error ? errorMessage(e) : 'Couldn’t read this deck.'

function Summary({ deck, showFormat, issues = validate(deck).length }: { deck: Deck; showFormat?: boolean; issues?: number }) {
  const cardArt = usePoolArtwork(deck.format, deck.format)
  const { t, card, quantity } = useLanguage(deck.format)
  const identity = card(cards[deck.identity])
  const subtitle = secondaryIdentity(deck.name, identity.title, cards[deck.identity])
  return <div className={'exchangeSummary ' + deck.side}>
    <img src={cardArt(identity.art)} alt="" />
    <div>
      <h3>{deck.name || t('Untitled deck')}</h3>
      {subtitle && <span>{subtitle}</span>}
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

function fromReboot(input: string) {
  if (input.length > maxLength) return false
  if (identifiesReboot(input)) return true
  try { return isRetekiEndpoint(deckEndpoint(input) ?? '') }
  catch { return false } // preview reports malformed links
}

export function ImportDeck({ room, draftFormat, load, focusField, close }: {
  room?: WorkshopRoom
  draftFormat: string
  focusField: boolean
  load: (deck: Deck, choice: RuleChoice) => void
  close: () => void
}) {
  const { deckChoice } = useRuleChoices()
  const [choice, setChoice] = useState<RuleChoice>(() => room ? { exact: room.format }
    : formatSpec(draftFormat)?.pool.family === 'reboot' ? { exact: draftFormat } : deckChoice)
  const format = chosenFormat(choice)
  const language = useLanguage(format)
  const { t, reboot } = language
  const card = language.locale === 'en' && !reboot ? undefined : language.card
  const [input, edit] = useState('')
  const [sourceFile, setSourceFile] = useState<{ filename: string; deckName: string }>()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<ReturnType<typeof message>>('')
  const request = useRef<AbortController | null>(null)
  const file = useRef<HTMLInputElement>(null)
  const field = useRef<HTMLTextAreaElement>(null)
  const result = useMemo(() => preview(input, format, card, sourceFile?.deckName), [input, format, card, sourceFile])
  const reteki = result.endpoint && isRetekiEndpoint(result.endpoint)
  const wrongSide = (deck?: Deck) => room && deck && deck.side !== room.side
    ? room.side === 'corp' ? 'Import a Corp deck for this seat.' : 'Import a Runner deck for this seat.'
    : undefined
  const seatIssue = wrongSide(result.deck)
  const problem = error || result.error || seatIssue
  const issues = useMemo(() => result.deck ? validate(result.deck).length : undefined, [result.deck])
  const use = room && !room.blocked && (result.endpoint || issues === 0)
  useEffect(() => {
    if (focusField) field.current?.focus()
    return () => request.current?.abort()
  }, [focusField])

  function change(text: string) {
    if (!room && !reboot && fromReboot(text) && !fromReboot(input)) setChoice({ current: 'reboot' })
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
      const target = !room && fromReboot(text) ? chosenFormat({ current: 'reboot' }) : format
      const deck = readDeck(text, target, source.name, card)
      setSourceFile({ filename: source.name, deckName: deck.name })
      change(exportList(deck))
    } catch (e) {
      change('')
      setError(message(e))
    }
    finally { setBusy(false) }
  }
  async function submit() {
    if (busy || seatIssue) return
    if (result.deck) return load(result.deck, choice)
    if (!result.endpoint) return
    const controller = request.current = new AbortController()
    const timeout = setTimeout(() => controller.abort('timeout'), 12000)
    setBusy(true)
    setError('')
    try {
      const deck = await fetchDeck(result.endpoint, format, controller.signal, card)
      if (!controller.signal.aborted) {
        const issue = wrongSide(deck)
        if (issue) setError(issue)
        else load(deck, choice)
      }
    } catch (e) {
      setError(!reteki && controller.signal.reason === 'timeout' ? 'NetrunnerDB timed out. Try again or paste the list.' : message(e))
    } finally {
      clearTimeout(timeout)
      setBusy(false)
    }
  }

  return <Modal label={t('Import deck')} close={close}>
    <div className="deckExchange">
      <h2>{t('Import deck')}</h2>
      <p>{t('Paste a decklist or a public link from NetrunnerDB or RetekiDB. For plain RetekiDB lists, select Reboot.')}</p>
      <textarea ref={field} aria-label={t('Deck link or decklist')} spellCheck={false} autoCapitalize="off"
        readOnly={busy} value={input} onChange={e => change(e.target.value)}
        onPaste={() => setSourceFile(undefined)}
        placeholder={(reboot ? 'https://nrdb.reteki.fun/en/decklist/…' : 'https://netrunnerdb.com/en/decklist/…')
          + '\n\n' + t('or paste an identity and card quantities')}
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
        {input && !busy && <button className="bare" onClick={() => { change(''); field.current?.focus() }}>{t('Clear')}</button>}
        {(sourceFile || !input) && <span>{sourceFile?.filename || t('Text, Markdown, OCTGN or JSON')}</span>}
      </div>
      <div className="exchangeResult" aria-live="polite">
        {problem ? <p role="alert">{importProblem(problem, language)}</p>
          : result.deck ? <Summary deck={result.deck} issues={issues} />
          : reteki ? <p>{t('Import will request this published list from RetekiDB.')}</p>
          : result.endpoint ? <p>{t('Import will request this')} {result.endpoint.includes('/decklist/') ? t('published list') : t('shared deck')} {t('from NetrunnerDB.')}</p>
          : !room && <p>{t('Opens as a new draft. Your saved decks stay intact.')}</p>}
      </div>
      <footer>
        {room ? <SeatEdition seat={room} /> :
          <fieldset disabled={pending(busy)}><FormatPicker choice={choice} onChange={setChoice} /></fieldset>}
        {seatIssue ? <DisabledButton label={t('Import deck')} reason={t(seatIssue)}>{t('Import deck')}</DisabledButton> :
          <button className="primary" disabled={pending(busy) || visibleLimit(!(result.deck || result.endpoint), 'input')} onClick={submit}>
            {t(busy ? 'Reading…' : use ? 'Import & use' : 'Import deck')} <Glyph name="arrow" />
          </button>}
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
  const reboot = formatSpec(deck.format)?.pool.family === 'reboot'
  const canShare = !reboot || canShareOnReteki(deck)
  const site = opaque(reboot ? 'RetekiDB' : 'NetrunnerDB')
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
      <p aria-live="polite">{copy === 'manual' ? t('Copy the selected text manually, then paste it into {site}.', { site: canShare ? site : opaque('Trace Seven') })
        : canShare ? t('Sign in to {site}, paste the list and enter the deck name separately.', { site })
          : t('RetekiDB can’t import every card in this draft. Keep this list in Trace Seven.')}</p>
      <footer>
        <button className="primary" onClick={copyList}>
          <Glyph name={copy === 'copied' ? 'check' : 'copy'} /> {t(copy === 'copied' ? 'Copied' : 'Copy list')}
        </button>
        {canShare && <a href={reboot ? 'https://nrdb.reteki.fun/en/deck/import' : 'https://netrunnerdb.com/en/deck/import'} target="_blank" rel="noreferrer">
          {t('Open {site}', { site })} <Glyph name="launch" />
        </a>}
      </footer>
    </div>
  </Modal>
}
