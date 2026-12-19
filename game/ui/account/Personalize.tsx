import { editPrintings, type PrintingEdits } from '../../poolPrintings.ts'
import { PrintGallery, printHelp } from '../cards/PrintPicker.tsx'
import { display } from '../i18n/slots.ts'
import { visibleLimit } from '../disabled.ts'
import { useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from 'react'
import { banners, characterPortraits, corpPortraits, illustrations, isCharacterPortrait, isIllustration,
  isLocationMat, locationThumb, playmats, portraitCards, runnerPortraits,
  type Appearance, type LocationMat, type Playmat, type ProfileArt } from '../../appearance.ts'
import { cards } from '../../catalog.ts'
import { mediaUrl } from '../../mediaUrl.ts'
import type { Side } from '../../types.ts'
import { AnimationPicker, animationHelp, animationSummary } from '../cards/AnimationPicker.tsx'
import { animatedCards } from '../../cardAnimations.ts'
import { BackGallery, cardBackHelp } from '../cards/CardBackSettings.tsx'
import { Sleeve } from '../cards/Sleeve.tsx'
import { ArtworkContext, useCardArt } from '../cards/artwork.ts'
import { identityName } from '../cards/names.ts'
import { ChoiceGroup } from '../ChoiceGroup.tsx'
import { Glyph } from '../icons.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { useMotionPreferences } from '../motionPreferences.tsx'
import type { Navigation } from '../navigation.ts'
import { Modal, dismissMenu } from '../shared.tsx'
import { Readout } from '../table/Readout.tsx'
import type { PlayerProfile } from './player.tsx'
import './personalize.css'

const locations = {
  'New Angeles': 'The Beanstalk at sunset',
  Heinlein: 'A lunar mining colony',
  Mumbad: 'Kala Ghoda after the rain',
  'Station One': 'A maglev hub on Mars',
} as const satisfies Record<LocationMat, string>

export function playmatStyle(name: Playmat, thumb = false): CSSProperties {
  const path = thumb && isLocationMat(name) ? locationThumb(name) : playmats[name]
  return { '--playmat-art': path ? 'url(' + mediaUrl(path) + ')' : 'none' } as CSSProperties
}

export function Portrait({ name }: { name: string }) {
  if (isCharacterPortrait(name)) return <img loading="lazy" src={mediaUrl(characterPortraits[name])} alt="" />
  if (isIllustration(name)) {
    const [url, position] = illustrations[name]
    return <img loading="lazy" src={mediaUrl(url)} style={{ objectPosition: position }} alt="" />
  }
  return <span className="pcPortraitCard"><img loading="lazy" src={cards[name]?.art} alt="" /></span>
}

// Only the editor keeps the previous backdrop. Match its crop and shading
// until the next painting decodes, without moving the portrait or cards.
function SceneFade({ scene }: { scene: Playmat }) {
  const layer = useRef<HTMLSpanElement>(null)
  const previous = useRef<{ backgroundImage: string; backgroundPosition: string }>(null)
  const { reduce, systemReduced } = useMotionPreferences()
  useLayoutEffect(() => {
    const cover = layer.current!
    const { backgroundImage, backgroundPosition } = getComputedStyle(cover.parentElement!)
    const next = { backgroundImage, backgroundPosition }
    const from = previous.current
    if (reduce || systemReduced || !from || from.backgroundImage === backgroundImage) {
      previous.current = next
      return
    }
    const fade = cover.animate([{ ...from, opacity: 1 }, { ...from, opacity: 0 }],
      { duration: 240, easing: 'ease-out' })
    const path = playmats[scene]
    if (path) {
      fade.pause()
      const image = new Image()
      image.src = mediaUrl(path)
      const reveal = () => {
        if (fade.playState !== 'paused') return
        previous.current = next
        fade.play()
      }
      void image.decode().then(reveal, reveal)
    } else previous.current = next
    return () => fade.cancel()
  }, [scene, reduce, systemReduced])
  return <span className="pcSceneFade" ref={layer} aria-hidden="true" />
}

export function ProfileBanner({ name, art, editing, status, tools, children }: {
  name: string; art: ProfileArt; editing?: boolean; status?: ReactNode; tools?: ReactNode; children?: ReactNode
}) {
  return <header>
    <div className="pcBanner pcPerson" data-scene={art.banner} style={playmatStyle(art.banner)}>
      {editing && <SceneFade scene={art.banner} />}
      <div className="pcFrame"><div className="pcPortrait"><Portrait key={art.portrait} name={art.portrait} /></div></div>
      <div className="pcName"><h1 translate="no">@{name}</h1>{status}</div>
    </div>
    {(tools || children) && <div className="pcNav">
      {tools && <div className="pcActions">{tools}</div>}
      {children}
    </div>}
  </header>
}

const portraitGroups = { art: 'Illustrations', runner: 'Runner', corp: 'Corp' } as const

export function usePortraitLabel() {
  const { t, card } = useLanguage()
  return (name: string) => isCharacterPortrait(name) ? name : isIllustration(name) ? t(name)
    : identityName(card(cards[name]).title, cards[name].title)
}

function PortraitPicker({ current, select }: { current: string; select: (name: string) => void }) {
  const { t } = useLanguage()
  const label = usePortraitLabel()
  const [group, setGroup] = useState<keyof typeof portraitGroups>(() =>
    cards[current]?.side ?? (Object.hasOwn(corpPortraits, current) ? 'corp'
      : Object.hasOwn(runnerPortraits, current) ? 'runner' : 'art'))
  const options = group === 'art' ? [...Object.keys(characterPortraits), ...Object.keys(illustrations)]
    : Object.keys(group === 'corp' ? corpPortraits : runnerPortraits)
  const cardLabel = t(group === 'corp' ? 'Corp cards' : 'Runner cards')
  function grid(names: string[], title: string) {
    return <div key={group} className="pcPortraits" role="group" aria-label={title}>
      {names.map(n => <button key={n} aria-pressed={n === current} onClick={() => select(n)}>
        <span className="pcPortrait"><Portrait name={n} />{n === current && <Glyph name="check" />}</span>
        <span translate={isCharacterPortrait(n) ? 'no' : undefined}>{label(n)}</span>
      </button>)}
    </div>
  }
  return <section className="pcArtGroup">
    <div className="pcArtChoices" role="group" aria-label={t('Portrait')}>
      {(['art','runner','corp'] as const).map(value => <button key={value}
        aria-pressed={group === value} onClick={() => setGroup(value)}>{t(portraitGroups[value])}</button>)}
    </div>
    {grid(options, t(portraitGroups[group]))}
    {group !== 'art' && <>
      <h3>{cardLabel}</h3>
      {grid(portraitCards.filter(c => c.side === group).map(c => c.id), cardLabel)}
    </>}
  </section>
}

function Landscapes<T extends Playmat>({ options, label, current, select }: {
  options: Record<T, string | null>; label: string; current: T; select: (name: T) => void
}) {
  const { t } = useLanguage()
  return <div className="pcLandscapes" role="group" aria-label={label}>
    {(Object.keys(options) as T[]).map(name => <button key={name}
      aria-pressed={name === current} onClick={() => select(name)}>
      {options[name] && <img loading="lazy" src={mediaUrl(isLocationMat(name) ? locationThumb(name) : options[name])} alt="" />}
      <span>{t(name)}</span>{name === current && <Glyph name="check" />}
    </button>)}
  </div>
}

function TablePreview({ side, pick, design }: { side: Side; pick: (side: Side) => void; design: Appearance }) {
  const { t } = useLanguage()
  const [zoom, setZoom] = useState(false)
  const mat = design.playmat
  const path = playmats[mat]
  const caption = isLocationMat(mat) ? t(locations[mat]) : ''
  const art = useCardArt()
  const runner = side === 'runner'
  function sample(id: string, credits?: number) {
    return <span className="pcSample">
      <img src={art(cards[id].art)} alt="" />{credits && <span>{credits} ₡</span>}
    </span>
  }
  return <section className={'pcTablePreview ' + side}>
    <div className="pcArtRow"><h3>{t('Table preview')}</h3>
      <div className="pcArtChoices" role="group" aria-label={t('Preview as')}>
        {(['runner', 'corp'] as const).map(s => <button key={s} className={s} aria-pressed={side === s}
          onClick={() => pick(s)}>{t(s === 'runner' ? 'Runner' : 'Corp')}</button>)}
      </div>
    </div>
    <div className="pcBoard" aria-hidden="true" data-location-mat={isLocationMat(mat) || undefined} style={playmatStyle(mat)}>
      <SceneFade scene={mat} />
      <div><div className="pcPile"><Sleeve key={side + design.cardBack} side={side} back={design.cardBack} /></div>{t(runner ? 'Stack' : 'R&D')}</div>
      <div><div key={side} className="pcInstalled">{runner ? <>{sample('cleaver')}{sample('pennyshaver', 3)}</> :
        sample('regolith_mining_license', 9)}</div>{runner ? t('Rig') : t('Server {n}', { n: 1 })}</div>
    </div>
    <div className="pcArtRow pcMatCaption">
      <h3>{t(mat)}</h3>
      {path && <button className="bare pcViewArt" aria-label={t('View artwork')} title={t('View artwork')} aria-haspopup="dialog" onClick={() => setZoom(true)}>
        <Glyph name="launch" /><span>{t('View artwork')}</span>
      </button>}
    </div>
    {zoom && path && <Modal menu label={t(mat)} close={() => setZoom(false)}>
      <div className="pcFullMat">
        <header><h2>{t(mat)}</h2>{caption && <p>{caption}</p>}</header>
        <img src={mediaUrl(path)} alt={caption || t(mat)} />
      </div>
    </Modal>}
  </section>
}

type CategoryId = keyof Appearance | 'printings'
const visibility: Record<CategoryId, string> = {
  portrait: 'Players and spectators can see your portrait in multiplayer rooms and live games.',
  banner: 'Anyone who can open your profile sees this artwork.',
  cardBack: cardBackHelp,
  printings: printHelp,
  playmat: 'Only you see this playmat on the game board, whether you play Corp or Runner.',
  cardAnimations: animationHelp,
}

type Category = readonly [CategoryId, string, string, ReactNode]

function Categories({ options, tab, pick }: {
  options: readonly Category[]; tab: CategoryId; pick: (tab: CategoryId) => void
}) {
  const { t } = useLanguage()
  const [choosing, choose] = useState(false)
  const opener = useRef<HTMLButtonElement>(null)
  useLayoutEffect(() => {
    if (choosing || !opener.current) return
    // After a rotation the compact picker may have given way to the full row.
    if (!opener.current.getClientRects().length) opener.current.closest('.pcToolbar')
      ?.querySelector<HTMLButtonElement>('.pcCategory[aria-pressed=true]')?.focus()
    opener.current = null
  }, [choosing])
  const [, label, value, thumb] = options.find(([key]) => tab === key)!
  const title = t('Choose a category')
  return <ChoiceGroup className="pcToolbar" value={tab} role="group" aria-label={t('Personalize')}>
    {options.map(([key, label, value, thumb]) =>
      <Readout key={key} className="pcCategory" label={label} localizedLabel aria-pressed={key === tab}
        aria-describedby={'pc-' + key} heading={label + ' · ' + value}
        help={visibility[key]} open={key === tab ? undefined : () => pick(key)}>
        <span className="pcThumb">{thumb}</span>
        <span>{label}<span hidden id={'pc-' + key}>{value}</span></span>
        {key === tab && <Glyph name="info" />}
      </Readout>)}
    <div className="pcCompact">
      <button className="pcSwitch" aria-label={label + ' · ' + title} aria-description={value}
        aria-haspopup="dialog" aria-expanded={choosing}
        onClick={e => { opener.current = e.currentTarget; e.currentTarget.focus({ preventScroll: true }); choose(true) }}>
        <span className="pcThumb" key={tab}>{thumb}</span>{label}<Glyph name="chevron" />
      </button>
      <Readout className="pcCategoryHelp" label={label} localizedLabel aria-label={t('{0} details', { 0: display(label) })}
        aria-describedby={'pc-' + tab} heading={label + ' · ' + value} help={visibility[tab]}>
        <Glyph name="info" />
      </Readout>
    </div>
    {choosing && <Modal menu label={title} close={() => choose(false)}>
      <h2>{title}</h2>
      <div className="pcCategories">
        {options.map(([key, label, value, thumb]) =>
          <button key={key} aria-pressed={key === tab} aria-label={label} aria-description={value}
            onClick={e => { pick(key); dismissMenu(e.currentTarget, () => choose(false)) }}>
            <span className="pcThumb">{thumb}</span>
            <span>{label}<small>{value}</small></span>
            {key === tab && <Glyph name="check" />}
          </button>)}
      </div>
    </Modal>}
  </ChoiceGroup>
}

export function Personalize({ name, profile, nav }: { name: string; profile: PlayerProfile; nav: Navigation }) {
  const { t } = useLanguage()
  const portraitLabel = usePortraitLabel()
  const [tab, setTab] = useState<CategoryId>('portrait')
  const [side, setSide] = useState<Side>('runner')
  // Only write edited fields. Other settings can change in another tab while this editor is open.
  const [edits, set] = useState<Partial<Appearance>>({})
  const patch = (change: Partial<Appearance>) => set(prev => ({ ...prev, ...change }))
  const saved = { ...profile.art, cardBack: profile.cardBack, cardAnimations: profile.cardAnimations, playmat: profile.playmat }
  const design = { ...saved, ...edits, cardAnimations: { ...saved.cardAnimations, ...edits.cardAnimations } }
  const [printEdits, changePrints] = useState<PrintingEdits>({})
  const art = useCardArt()
  const printings = useMemo(() => editPrintings(profile.printings, printEdits), [profile.printings, printEdits])
  const preview = useMemo(() => art.withPrintings?.(printings) ?? art, [art, printings])
  const count = Object.keys(printings).length
  const changedPrints = Object.keys(printEdits).some(id => printings[id] !== profile.printings[id])
  const changedAppearance = (Object.keys(edits) as (keyof Appearance)[]).some(k => k === 'cardAnimations'
    ? animatedCards.some(id => design.cardAnimations[id] !== saved.cardAnimations[id])
    : design[k] !== saved[k])
  const changed = changedPrints || changedAppearance
  const [pending, prompt] = useState<() => void>()
  const { confirmLeave } = nav
  useLayoutEffect(() => {
    if (!changed) return
    confirmLeave.current = leave => prompt(prev => prev ?? leave)
    const warn = (e: BeforeUnloadEvent) => { if (confirmLeave.current) e.preventDefault() }
    window.addEventListener('beforeunload', warn)
    return () => {
      confirmLeave.current = undefined
      window.removeEventListener('beforeunload', warn)
    }
  }, [changed, confirmLeave])
  function finish(save: boolean) {
    if (save && changedAppearance) profile.setAppearance(edits)
    if (save && changedPrints) profile.setPrintings(printEdits)
    confirmLeave.current = undefined
    if (pending) pending()
    else nav.leaveProfileTab()
  }
  const options = [
    ['portrait', t('Portrait'), portraitLabel(design.portrait), <span className="pcPortrait"><Portrait name={design.portrait} /></span>],
    ['banner', t('Banner'), t(design.banner), <span className="pcMatThumb" style={playmatStyle(design.banner, true)} />],
    ['cardBack', t('Card back'), t(design.cardBack), <Sleeve side={side} back={design.cardBack} />],
    ['playmat', t('Playmat'), t(design.playmat), <span className="pcMatThumb" style={playmatStyle(design.playmat, true)} />],
    ['printings', t('Card art'), count ? t('Pinned') + ' · ' + count : t('Follow card pool'),
      <span className="pcPlayThumb"><Glyph name="deck" /></span>],
    ['cardAnimations', t('Card animations'), t(animationSummary(design.cardAnimations)), <span className="pcPlayThumb"><Glyph name="play" /></span>],
  ] as const
  return <ArtworkContext.Provider value={preview}><section className="pcArtEditor" aria-label={t('Personalize')}>
    <Categories options={options} tab={tab} pick={setTab} />
    {tab === 'portrait' || tab === 'banner' ? <div className="pcProfileLayout">
      <div className="pcProfilePreview">
        <ProfileBanner name={name} art={design} editing />
      </div>
      <div className="pcGalleries" key={tab}>
        {tab === 'portrait'
          ? <PortraitPicker current={design.portrait} select={portrait => patch({ portrait })} />
          : <Landscapes options={banners} label={t('Banner')} current={design.banner} select={banner => patch({ banner })} />}
      </div>
    </div> : tab === 'printings' ? <PrintGallery printings={printings}
      setPrintings={change => changePrints(prev => ({ ...prev, ...change }))} />
    : tab === 'cardAnimations' ? <AnimationPicker rewards={profile.rewards} current={design.cardAnimations} side={side}
      select={change => patch({ cardAnimations: { ...edits.cardAnimations, ...change } })} /> : <div className="pcTableLayout">
      <TablePreview side={side} pick={setSide} design={design} />
      <div className="pcGalleries" key={tab}>
        <section className="pcArtGroup">
          {tab === 'cardBack'
            ? <BackGallery current={design.cardBack} side={side} select={cardBack => patch({ cardBack })} />
            : <Landscapes options={playmats} label={t('Playmat')} current={design.playmat} select={playmat => patch({ playmat })} />}
        </section>
      </div>
    </div>}
    <div className="pcArtButtons">
      <button className="bare" onClick={() => finish(false)} aria-label={t('Cancel')} title={t('Cancel')}>
        <Glyph name="close" /><span>{t('Cancel')}</span>
      </button>
      <button className="primary" disabled={visibleLimit(!changed, 'unchanged')} onClick={() => finish(true)}>{t('Save')}</button>
    </div>
    {pending && <Modal menu label={t('Unsaved changes')} close={() => prompt(undefined)}>
      <h2>{t('Save changes?')}</h2>
      <div className="pcLeaveActions">
        <button onClick={e => dismissMenu(e.currentTarget, () => prompt(undefined))}>{t('Keep editing')}</button>
        <button className="primary" onClick={() => finish(true)}>{t('Save')}</button>
        <button className="bare" onClick={() => finish(false)}>{t('Discard changes')}</button>
      </div>
    </Modal>}
  </section></ArtworkContext.Provider>
}
