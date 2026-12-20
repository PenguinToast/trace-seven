import { catalogKey, type Locale } from './i18n/messages.ts'
import type { Rulings, RulingTranslations } from './i18n/translator.ts'
import { browserDataEnabled, loadPack } from '../browserData.ts'
import { visibleLimit } from './disabled.ts'
import { UnavailableDetails } from './cards/Unavailable.tsx'
import { DownloadStatus, LocaleSettings, useLanguage } from './i18n/language.tsx'
import { createContext, useContext, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { catalogOnly, cards, historicalIds, type Card } from '../catalog.ts'
import { DetailsPrint, hasPrintChoices, PrintZoom } from './cards/PrintPicker.tsx'
import { printedFactions } from './cards/labels.ts'
import { cardStats } from './cards/cardStats.ts'
import { TokenSummary } from './cards/CardTokens.tsx'
import { AbilityLimitDetails } from './cards/AbilityLimits.tsx'
import { useCardArt } from './cards/artwork.ts'
import { CardPrint } from './cards/CardPrint.tsx'
import { fullArt } from './cards/cardArt.ts'
import { cardLabel } from './cards/names.ts'
import { cardLanguage } from './i18n/cards.ts'
import type { LocalizedTitle } from './i18n/slots.ts'
import { supported } from '../registry.ts'
import type { Face } from '../types.ts'
import { playSpeeds } from '../playSpeed.ts'
import type { useAnimationSpeed } from './animationSpeed.ts'
import { useMotionPreferences } from './motionPreferences.tsx'
import { OpponentHandSettings } from './opponentHandPreference.tsx'
import { ActionHandSettings } from './actionHand.tsx'
import { SettingsHelp } from './SettingsHelp.tsx'
import { AudioSettings } from './audio/Settings.tsx'
import type { useAudioSettings } from './audio.ts'
import { PrintedRules } from './cards/PrintedRules.tsx'
import { richText } from './richText.tsx'
import { displayKeywords, statText, subtypeText } from './table/keywordText.tsx'
import { Glyph, Icon } from './icons.tsx'
export { Icon, richText }
export { text } from './symbols.ts'

export { title, identityName } from './cards/names.ts'
export const two = (n: number) => String(n).padStart(2, '0')
export { Mark } from './Brand.tsx'

// Keep the native focus trap until the menu and its backdrop finish fading.
// Nested menus inherit the transition through portals (including Formats).
const Menu = createContext(false)
export function dismissMenu(control: HTMLElement | null, close: () => void) {
  const dialog = control?.closest('dialog')
  if (!dialog?.hasAttribute('data-menu')) return close()
  if (dialog.inert) return
  dialog.classList.add('menuClosing')
  const fades = dialog.getAnimations().filter(a => (a as CSSTransition).transitionProperty === 'opacity')
  if (!fades.length) return close()
  dialog.inert = true
  // Turning on Reduce motion during a transition cancels it.
  void Promise.allSettled(fades.map(a => a.finished)).then(() => {
    if (dialog.open) close()
  })
}
export function Modal({
  close,
  children,
  wide = false,
  label,
  menu,
}: {
  close: () => void
  children: ReactNode
  wide?: boolean
  label?: string
  menu?: boolean
}) {
  const { t } = useLanguage()
  const art = useCardArt()
  const nestedMenu = useContext(Menu)
  const ref = useRef<HTMLDialogElement>(null)
  useLayoutEffect(() => art.bindPreview?.(ref.current), [art])
  const dismiss = () => dismissMenu(ref.current, close)
  useLayoutEffect(() => {
    const d = ref.current!,
      prev = document.activeElement as HTMLElement
    d.showModal()
    return () => {
      d.close()
      prev?.focus({ preventScroll: true })
      // Unfolding can replace Menu with the app bar while a dialog is open.
      if (prev?.matches('.playMenu, nav button') && !prev.getClientRects().length) {
        const buttons = prev.closest('.tablePage')?.querySelectorAll<HTMLButtonElement>('.playMenu, .matchOptions, nav .appSettings')
        if (buttons) [...buttons].find(button => button.getClientRects().length)?.focus({ preventScroll: true })
      }
      // Escape restores keyboard focus. Leave the opener's help closed
      // so it doesn't cover the cards or controls the player returns to.
      const tip = prev instanceof HTMLButtonElement ? prev.popoverTargetElement : null
      if (tip instanceof HTMLElement && tip.matches('[role=tooltip]:popover-open')) tip.hidePopover()
    }
  }, [])
  return (
    <dialog
      ref={ref}
      data-art-corp={art.corp} data-art-runner={art.runner}
      data-menu={menu || nestedMenu || undefined}
      aria-label={label}
      className={wide ? 'wide' : ''}
      closedby="any"
      onCancel={(e) => {
        e.stopPropagation()
        e.preventDefault()
        dismiss()
      }}
    >
      <div>
        <button className="bare exit" aria-label={t('Close')} onClick={dismiss}>
          <Icon name="close" />
        </button>
        {menu ? <Menu value>{children}</Menu> : children}
      </div>
    </dialog>
  )
}
let rulingData: Promise<Rulings> | undefined
function RulingList({ id }: { id: string }) {
  const language = useLanguage()
  const { t, names, locale } = language
  const [rows, setRows] = useState<Rulings[string]>([])
  const [open, setOpen] = useState(false)
  const [answers, setAnswers] = useState<{ locale: Locale; text: RulingTranslations }>()
  const [downloading, setDownloading] = useState<Locale>()
  useEffect(() => {
    let current = true
    const request = rulingData ??= browserDataEnabled ? loadPack<Rulings>('rulings-en') : fetch('/rulings.json').then(r => {
      if (!r.ok) throw new Error(r.statusText)
      return r.json()
    })
    void request.then(data => {
      if (current) setRows(data[id] ?? [])
    }, () => {
      if (rulingData === request) rulingData = undefined
    })
    return () => { current = false }
  }, [id])
  useEffect(() => {
    if (!open || locale === 'en' || !browserDataEnabled || answers?.locale === locale) return
    let current = true
    setDownloading(locale)
    // The original stays readable on failure. Reopening the list retries.
    loadPack<RulingTranslations>('rulings-' + locale).then(
      text => { if (current) { setAnswers({ locale, text }); setDownloading(undefined) } },
      () => { if (current) setDownloading(undefined) },
    )
    return () => { current = false }
  }, [locale, open, answers])
  return rows.length ? (
    <details className="cardRulings" onToggle={e => setOpen(e.currentTarget.open)}>
      <summary>{t('NetrunnerDB rulings')} ({rows.length})</summary>
      <DownloadStatus locale={open && downloading === locale ? locale : undefined} />
      {open && rows.map(r => {
        const key = r.source ? 'ruling/' + r.row : r.value
        const full = 'ruling/full/' + r.row
        const answer = answers?.locale === locale ? answers.text[r.row] : undefined
        const text = answer?.[0] ?? (locale !== 'en' && language.hasKey(key) ? t(catalogKey(key)) : r.value)
        const fullText = answer?.[1] ?? (language.hasKey(full) ? t(catalogKey(full)) : undefined)
        return (
          <div key={r.row}>
            <small>
              {r.verified ? t('NSG verified') : t('Unverified ruling')} · {r.row}
              {r.source ? ' · ' + t('Trace Seven explanation')
                : text !== r.value && ' · ' + t('Trace Seven translation')}
            </small>
            <p className="rulesText">{displayKeywords(r.source ? language.rulingNames(text) : names(text), undefined, language, r.value)}</p>
            {r.source && locale !== 'en' && fullText && <details lang={locale}>
              <summary>{t('Full ruling')} · {t('Trace Seven translation')}</summary>
              <p className="rulesText">{richText(language.rulingNames(fullText))}</p>
            </details>}
            {(r.source || text !== r.value) && <details lang="en">
              <summary lang={locale}>{r.edited ? t('English ruling with corrections in brackets')
                : r.source ? t('Original ruling in English') : t('English')}</summary>
              <p className="rulesText">{richText(r.source ?? r.value)}</p>
            </details>}
            {r.tested && <small>{t('Engine test passed')}</small>}
          </div>
        )
      })}
    </details>
  ) : null
}

function PrintedStats({ card, face }: { card: Card; face?: Face }) {
  const { t, locale } = useLanguage()
  const costLabel = card.type === 'operation' || card.type === 'event' ? 'Play' : card.side === 'corp' ? 'Rez' : 'Install'
  const requirement = face?.advancement ?? card.advancement
  return (
    <div className="numbers">
      {card.type !== 'identity' && card.type !== 'agenda' &&
        <b>{statText(t(costLabel) + ' ' + (card.cost ?? 'X') + '₡', costLabel === 'Play' ? 'Play cost' : costLabel)}</b>}
      {face?.strength === undefined && card.strength != null && <b>{statText(t('Strength') + ' ' + card.strength, 'Strength')}</b>}
      {card.memory != null && <b>{statText((locale === 'en' ? 'Uses ' : '') + card.memory + '[mu]', 'Memory unit')}</b>}
      {requirement != null &&
        <b>{statText(locale === 'en' ? requirement + (requirement === 1 ? ' advancement' : ' advancements') + ' to score'
          : t('Advancement requirement') + ' · ' + requirement, 'Advancement requirement')}</b>}
      {card.points != null &&
        <b>{statText(locale === 'en' ? card.points + (card.points === 1 ? ' agenda point' : ' agenda points')
          : t('Agenda points') + ' · ' + card.points, 'Agenda points')}</b>}
      {card.trash != null && <b>{statText(t('Trash') + ' ' + card.trash + '₡', 'Trash cost')}</b>}
    </div>
  )
}

const english = cardLanguage('en')
const rebootEnglish = cardLanguage('en', undefined, undefined, true)

function InspectPrint({ card, art, name }: { card: Card; art: string; name: LocalizedTitle }) {
  const { t } = useLanguage()
  const [zoom, show] = useState(false)
  const multiple = !!card.faces.length
  const close = () => show(false)
  return <>
    <button type="button" className={multiple ? 'bare' : 'bare translatedPrint'}
      data-preview={multiple ? art : undefined} aria-haspopup="dialog"
      aria-label={t('View full card') + ' · ' + name} onClick={e => {
        e.currentTarget.focus({ preventScroll: true })
        show(true)
      }}>
      <CardPrint art={art} alt={name} reveal={!multiple && hasPrintChoices(card)} />
      {!multiple && <Glyph name="launch" />}
    </button>
    {zoom && (multiple ? <Modal close={close} label={name}>
      <CardPrint className="identityZoom" art={art} alt={name} />
    </Modal> : <PrintZoom card={card} art={art} close={close} />)}
  </>
}

function IdentityFaces({ card, face }: { card: Card; face?: Face }) {
  const cardArt = useCardArt()
  const { t, locale, card: localize, reboot } = useLanguage()
  const front = localize(card)
  const source = (reboot ? rebootEnglish : english).card(card)
  const faces = [front, ...front.faces]
  const current = face?.face && faces[face.face] ? face.face : 0
  const order = [current, ...faces.keys()].filter((i, position) => position === 0 || i !== current)
  return (
    <div className="identityFaces">
      {order.map(i => {
        const side = faces[i]
        const original = i ? source.faces[i - 1] : source
        const name = cardLabel(side.title)
        const translated = side.text !== original.text
        return <section key={i} data-active-face={i === current || undefined}>
          <InspectPrint card={card} art={cardArt(side.art)} name={name} />
          <div>
            <small>{t(i === current ? face ? 'Active face' : 'Starting face' : 'Other face')}</small>
            <h3>{name}</h3>
            <div className="rulesText printedRules">
              {translated && (i > 0 || front.gameTranslation) && <small>{t('Trace Seven translation')}</small>}
              <PrintedRules id={card.id} rules={original.text} face={i} />
              {(translated || original.title !== side.title) && <details lang="en">
                <summary lang={locale}>{t('English')}</summary>
                <strong className="englishTitle">{cardLabel(original.title)}</strong>
                <PrintedRules id={card.id} rules={original.text} face={i} english />
              </details>}
            </div>
          </div>
        </section>
      })}
    </div>
  )
}

export function Details({ card: c, face, actions, children }: { card?: Card; face?: Face; actions?: ReactNode; children?: ReactNode }) {
  const cardArt = useCardArt()
  const language = useLanguage()
  const { t, card: localize, locale } = language
  if (!c && face?.seenId) c = cards[face.seenId]
  const localized = c && localize(c)
  const name = localized && cardLabel(localized.title)
  const art = c && cardArt(c.art)
  const original = c && cards[c.id] && (language.reboot ? rebootEnglish : english).card(cards[c.id])
  const multiple = !!c?.faces.length
  const system = c?.set === 'heist'
  return (
    <div className={system ? 'details systemDetails' : 'details'}>
      {c && !multiple && art && (!system && (hasPrintChoices(c) || art !== c.art || fullArt(art) !== art)
        ? <InspectPrint key={c.id} card={c} art={art} name={name!} />
        : <CardPrint art={art} alt={name} />)}
      <div>
        <small>{c ? <>{statText(t(catalogKey(c.type)), c.type)}{subtypeText(c.subtypes)}</> : t('Encrypted')}</small>
        {multiple && c ? <IdentityFaces key={'faces-' + c.id} card={c} face={face} /> : <h2>{name || t('Facedown')}</h2>}
        {c?.collaboration && <small>{printedFactions(c, t)}</small>}
        {c && <PrintedStats card={c} face={face} />}
        {actions}
        {face && <TokenSummary face={face} stats={cardStats(face, { strength: true, hosted: true, language })} />}
        {face && <AbilityLimitDetails face={face} />}
        {face && <UnavailableDetails face={face} />}
        {!multiple && c && (c.text || original?.title !== localized?.title) && (
          <div className="rulesText printedRules">
            {!system && localized?.gameTranslation && <small>{t('Trace Seven translation')}</small>}
            <PrintedRules id={c.id} rules={c.text} />
            {!system && original && (localized?.text !== original.text || localized?.title !== original.title) && <details lang="en">
              <summary lang={locale}>{t('English')}</summary>
              <strong className="englishTitle">{cardLabel(original.title)}</strong>
              <PrintedRules id={c.id} rules={original.text} english />
            </details>}
          </div>
        )}
        {children}
        {c && !system && <RulingList key={'rulings-' + c.id} id={c.id} />}
        {c && !system && historicalIds.has(c.id) && !catalogOnly(c) && (
          <a href={'https://netrunnerdb.com/en/card/' + c.code} target="_blank" rel="noopener noreferrer">
            {t('NetrunnerDB rulings')} · {t('English')} ↗
          </a>
        )}
        {c && !system && <DetailsPrint key={'prints-' + c.id} card={c}
          status={supported.has(c.id) && !catalogOnly(c) ? t('Playable') : t('Catalog only')} />}
      </div>
    </div>
  )
}
export function Settings({ audio, animation, children }: {
  children?: ReactNode
  audio: ReturnType<typeof useAudioSettings>
  animation: ReturnType<typeof useAnimationSpeed>
}) {
  const { t } = useLanguage()
  const { reduce, setReduced, animateArt, setAmbient, systemReduced } = useMotionPreferences()
  return (
    <>
      <div className="settingsPicker">
        <LocaleSettings />
        <OpponentHandSettings />
        <ActionHandSettings />
      </div>
      <fieldset className="playSpeed" aria-label={t('Animation speed')} aria-describedby="speed-note">
        <legend><span className="settingName">
          {t('Animation speed')}
          <SettingsHelp id="speed" label={t('Animation speed')} help={t('Also sets the pace of your solo opponent.')} />
        </span></legend>
        <div>
          {playSpeeds.map(speed => (
            <label key={speed}>
              <input type="radio" name="speed" value={speed} checked={animation.speed === speed}
                onChange={() => animation.setSpeed(speed)} />
              {t(speed === 'relaxed' ? 'Relaxed' : speed === 'steady' ? 'Steady' : 'Quick')}
            </label>
          ))}
        </div>
      </fieldset>
      <label>
        <input type="checkbox" checked={reduce} onChange={e => setReduced(e.target.checked)} /> {t('Reduce motion')}
      </label>
      <div className="settingName">
        <label>
          <input type="checkbox" checked={animateArt} disabled={visibleLimit(reduce || systemReduced, 'status')}
            aria-describedby="art-note" onChange={e => setAmbient(e.target.checked)} />
          {t('Animate backgrounds and card art')}
        </label>
        <SettingsHelp id="art" label={t('Animate backgrounds and card art')}
          help={t(systemReduced ? 'Your device has reduced motion enabled.' :
            reduce ? 'Turn off Reduce motion to animate artwork.' :
            'Turn off to save battery while keeping play animations.')} />
      </div>
      <AudioSettings audio={audio} />
      {children}
      <p>
        {t('Trace Seven is an unofficial Netrunner game. Card design and illustrations belong to their respective creators. Rules and card data from Null Signal Games and NetrunnerDB.')}
      </p>
    </>
  )
}
