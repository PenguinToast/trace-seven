import { rigCard } from '../../engine/visitRig.ts'
import { display } from '../i18n/slots.ts'
import { msg, serverName, type Message } from '../../engine/messages.ts'
import { puzzleServerLimit } from '../../puzzles/types.ts'
import { DisabledButton } from '../DisabledButton.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { ChoiceBadge } from './ChoiceBadge.tsx'
import { createContext, useContext, useMemo, useState, type CSSProperties, type PointerEvent, type ReactNode } from 'react'
import { bonusTargets } from './raidGoals.ts'
import { isHoverMove } from '../device.ts'
import { Glyph } from '../icons.tsx'
import { Icon, richText } from '../shared.tsx'
import { board, hostDrop, installFollowup, playDrop, runConfirmation, runDestination } from './board.ts'
import { actionHelp } from './ActionReason.tsx'
import { useCardDrag } from './useCardDrag.ts'
import { centrals, drawOrder, here, priceLabel } from './presentation.ts'
import { TurnRibbon } from './TurnRibbon.tsx'
import { BoardCard } from './BoardCard.tsx'
import type { BoardControls } from './useTableControls.ts'
import { useShallowStable } from './useTableEvents.ts'
import type { RigPreview } from './rigDrag.ts'
import { rigRows } from './rigOrder.ts'
import { typeLabel } from '../cards/labels.ts'
import { titleMessage } from '../cards/names.ts'
import type { Action } from '../../types.ts'
import { installIntent } from './installIntent.ts'
import { DiscardHand } from './DiscardHand.tsx'
import { Hand } from './Hand.tsx'
import { RunTracer } from './RunTracer.tsx'
import { ServerMark } from './ServerMark.tsx'
import { ArchivesReceipt } from './ArchivesReview.tsx'
import { ActivePlayPlate } from './ActivePlayPlate.tsx'
import { useServerMotion } from './serverMotion.ts'
import { ServerFlights } from './serverFlights.ts'
import { ServerTabs, destinationLabel, serverStatus } from './ServerTabs.tsx'
import './installActions.css'
import './rootStack.css'
import { copyKey, copyGroups, remoteGroups } from './duplicateGroups.ts'
import { rigCopies } from './choiceLabels.ts'
import './duplicateStack.css'
import './remoteStack.css'

// A pending move changes card shortcuts, quick menus and drag hints.
// If none of the server cards has its own offers, keep the whole row.
// Destination presses still pass through the current command guard.
function serverControls(controls: BoardControls): BoardControls {
  const { disabled, repeatOffer, installed, menu, v } = controls
  if (!disabled && !repeatOffer) return controls
  for (const { uid } of installed) {
    if (menu.plays.has(uid) || menu.warnedCards.has(uid) || v.unavailable?.[uid]?.length) return controls
  }
  return { ...controls, disabled: false, repeatOffer: undefined }
}

function Servers({ controls, intro, play }: Pick<Props, 'controls' | 'intro'> & { play?: Action }) {
  const language = useLanguage()
  const { t, phrase, label: actionLabel, text, quantity, translate } = language
  useServerMotion(controls)
  const {
    v, menu, siteRow, preview, drag, guide, guidedPile,
    control, pressed, inspect, playAt,
  } = controls
  const side = v.side
  function aimRun(e: React.SyntheticEvent<HTMLElement>) {
    if ((e.target as Element).closest('.sitename, .archivesReceiptTab, .icebank .cardWrap')) preview.clear()
    else preview.show(e)
  }
  const hosts = hostDrop(play, controls.taught)?.iceHosts
  const goals = v.heist?.systems && v.actions.some(a => a.mode === 'push')
    ? bonusTargets(v.heist) : v.heist?.targets
  const sites = useMemo(() => remoteGroups(
    intro ? v.servers.filter(s => intro.includes(s.id)) : v.servers, side, controls.stackCopies,
    [...controls.links.separate, ...(v.mission?.targets ?? []), ...(v.heist?.targets ?? []), ...(v.heist?.systems ? bonusTargets(v.heist) : [])],
  ), [intro, v.servers, side, controls.stackCopies, controls.links, v.mission?.targets, v.heist])
  const { editor } = controls
  const newRemote = menu.targets.get('new')
  const newPrice = newRemote && priceLabel(newRemote)
  const layers = Math.max(0, ...sites.map(({ item }) => item.ice.length))
  const layout = {
    // Two slim columns take about the space of one ordinary server.
    '--count': sites.reduce((n, g) => n + (g.index === g.size - 1 ? 1 : .55), 0),
    '--layers': layers,
  } as CSSProperties
  return (
    <div className="serverrow" ref={siteRow}>
      <ServerFlights key={controls.timeline} row={siteRow} view={v} />
      {side === 'corp' && play && <PlayTarget action={play} />}
      {/* Keep row-wide layout selectors independent of changes inside a card. */}
      <div className="sites" style={layout} data-iced={layers > 0 || undefined}
        data-hosted-root={sites.some(({ item }) => item.root.some(f => f.hosted?.length)) || undefined}
        data-roots={sites.some(({ item }) => item.root.length) || undefined}
        data-crowded={sites.length > 3 || undefined} data-drag={!!drag || undefined}>
        {sites.map(({ item: s, index, size }) => {
          const missionTarget = v.mission?.targets.includes(s.id) || goals?.includes(s.id)
          const dest = menu.targets.get(s.id)
          const run = dest && runDestination(dest)
          const help = run ? actionHelp(language, dest) : undefined
          const prohibited = !dest ? v.prohibitedRuns?.[s.id] : undefined
          const confirm = !!dest && !!runConfirmation(dest, controls.actions.length)
          const install = installIntent(v, dest)
          const installHint = install && translate(install.hintMessage)
          const required = dest?.serverInstall?.required
          const replaceHost = required?.length === 1 && menu.rootHosts.has(required[0])
            ? s.root.find(f => f.uid === required[0]) : undefined
          const replaceLabel = replaceHost && translate(msg('Replace {0}…', titleMessage(replaceHost)))
          const siteName = serverName(s.label)
          const name = translate(siteName)
          const runHint = dest?.runTargets || dest?.pickPurpose === 'run'
            ? translate(msg('Run {0}', siteName)) + (dest.runTargets?.length ? ' · ' + text(actionLabel(dest)) : '') : undefined
          const destination = dest && { action: dest, site: s.id, runHint, description: help?.description, confirm }
          const archives = s.id === 'archives'
          const available = archives && !dest && menu.piles.corp.size > 0
          const central = centrals[s.id]
          const group = controls.links.groups.get('server:' + s.id)
          const affected = controls.lockdown?.servers.has(s.id)
          const publicZone = s.id === 'hq' ? v.corp.hand : archives ? v.corp.discard : undefined
          const count = s.id === 'rd' ? v.corp.deck : (publicZone ?? s.root).length
          const zoneLabel = central && phrase(central.zone, archives ? 'Discard pile' : undefined)
          const contents = (zoneLabel ?? t('Root')) + ' · ' + quantity(count, 'card')
          // Ice is stored from the root out. At the Corp seat the Runner
          // enters from above, so the outermost ice is first on screen.
          const ice = side === 'corp' ? s.ice.slice().reverse() : s.ice
          const progress = v.run?.server === s.id && v.run.phase !== 'run-end' ? v.run.traversal : undefined
          const status = serverStatus(v.run, s.id)
          function iceState(i: number) {
            if (!progress) return
            const depth = side === 'corp' ? ice.length - i : i + 1
            if (depth === progress.iceAhead) return 'current'
            if (depth > progress.iceAhead) return 'behind'
          }
          const showDeck = s.id === 'rd'
          const inspectSite = () => {
            if (editor) {
              if (s.id === 'hq' || s.id === 'rd' || s.id === 'archives') return editor.zone(s.id)
              return editor.zone('root', s.id)
            }
            if (showDeck) return v.corp.deckOrder ? inspect(drawOrder('R&D', v.corp.deckOrder)) : controls.open('rd')
            inspect({
              title: s.label,
              faces: run && publicZone ? publicZone : [...s.root, ...s.ice, ...(publicZone || [])],
              discard: archives ? 'corp' : undefined,
            })
          }
          const armed = dest && dest.kind !== 'run'
          return (
            <section
              key={s.id}
              data-site={s.id}
              data-run-site={run || undefined}
              data-run-warning={help?.warning || undefined}
              data-run-prohibited={!!prohibited || undefined}
              data-lockdown={affected || undefined}
              data-choice-end={group?.key}
              data-copy-group={size > 1 ? (index === 0 ? 'first' : index + 1 === size ? 'last' : 'middle') : undefined}
              data-copy-strip={index + 1 < size || undefined}
              data-drop={drag && drag === dest?.card ? dest.key : undefined}
              data-drop-label={replaceLabel}
              data-central={central ? s.id : undefined}
              data-replacement={status?.role}
              data-server-install={dest?.serverInstall?.zone}
              data-objective={missionTarget || undefined}
              className={
                'site ' +
                (v.run?.server === s.id ? 'invasion ' : '') +
                (dest ? 'reachable ' : '') +
                (available ? 'pileReady ' : '') +
                (armed ? 'target ' : '') +
                (guide?.server === s.id ? 'aimed' : '')
              }
              {...preview.link(dest && s.id)}
              {...(run && !drag && { onPointerEnter: undefined, onPointerOver: aimRun, onFocus: aimRun })}
              onClick={(e) => {
                e.stopPropagation()
                if (e.detail > 1 && !installFollowup(e.detail, dest, controls.chosen)) return
                if (dest && !e.shiftKey) playAt(dest, s.id)
                else inspectSite()
              }}
            >
              {archives && <ArchivesReceipt key={controls.timeline} view={v} />}
              {s.marked && <ServerMark />}
              <button
                className="bare sitename"
                {...control(run ? undefined : dest)}
                onClick={run ? e => { e.stopPropagation(); inspectSite() } : undefined}
                data-discard={archives && !dest ? 'corp' : undefined}
                aria-haspopup={run || !dest || install?.dialog || confirm ? 'dialog' : undefined}
                aria-details={affected ? 'lockdown-effect' : undefined}
                {...here((!run && guide?.server === s.id) || (available && guidedPile === 'corp'))}
                aria-label={
                  replaceLabel ? replaceLabel + ' · ' + name
                    : dest && !run
                    ? runHint ?? (dest.kind === 'choice' ? t('Select') + ' ' : '') + text(actionLabel(dest))
                    : available
                    ? translate(msg('Open Archives, {0} available', menu.piles.corp.size))
                    : editor ? t('Edit') + ' ' + name : t('Inspect {0}', { 0: name })
                }
                aria-description={[installHint, group?.note, status && translate(status.label), contents,
                  t('{n} ice', { n: s.ice.length }), s.marked && t('Runner mark'), missionTarget && t('Part of your goal')].filter(Boolean).join(' · ')}
              >
                {missionTarget && <i className="objectivePin" aria-hidden="true" />}
                <span>{name}</span>
                <small title={showDeck && side === 'corp' && !dest ? t('Inspect cards left in R&D') : contents}>{count}</small>
                {status?.role && <span className="runStamp" aria-hidden="true">{translate(status.label)}</span>}
              </button>
              {dest?.kind === 'run' && <span className="runOffer" aria-hidden="true">{destinationLabel(dest, t)}</span>}
              {!!s.root.length && <ChoiceBadge group={group} controls={controls} />}
              <div className={s.root.length > 1 ? 'roots rootStack' : 'roots'}>
                {s.root.length ? (
                  s.root.map(f => {
                    const host = menu.rootHosts.get(f.uid)
                    return <BoardCard key={f.uid} face={f} controls={controls}
                      destination={host ? { action: host, site: host.server! } : destination} />
                  })
                ) : (
                  <div className="node">
                    <span aria-hidden="true">
                      <Icon name={central?.icon ?? 'lobby'} />
                    </span>
                    {group ? <ChoiceBadge group={group} controls={controls} /> :
                      <small aria-hidden="true">{zoneLabel ?? t('Empty')}</small>}
                  </div>
                )}
              </div>
              <span className="serverDivider" aria-hidden="true" />
              <div className={ice.length > 1 ? 'icebank iceStack' : 'icebank'}>
                {ice.length ? (
                  ice.map((f, i) => {
                    const host = hosts?.includes(f.uid)
                    return <div key={f.uid} data-run-ice={iceState(i)}
                      data-ice-host={host ? f.uid : undefined} data-drop={host ? play?.key : undefined}>
                      <BoardCard face={f} controls={controls} destination={run ? undefined : destination} inspectIce={run} />
                    </div>
                  })
                ) : (
                  editor ? <button className="bare pbIce" aria-haspopup="dialog"
                    aria-label={t('Add cards') + ' · ' + name + ' · ' + t('ice')}
                    onClick={e => { e.stopPropagation(); editor.zone('ice', s.id) }}>＋ {t('ice')}</button>
                    : <small><Glyph name="outlineDiamond" /> {t('No ice')}</small>
                )}
              </div>
              {progress && <RunTracer progress={progress} count={ice.length} fromTop={side === 'corp'} />}
              <ServerTabs controls={controls} name={s.label} dest={dest} install={install} replaceHost={replaceHost} compact={size > 1}
                run={run ? { label: runHint ?? text(actionLabel(dest)), confirm, guided: guide?.server === s.id } : undefined}
                pile={available} status={status} help={help} prohibited={prohibited} />
              {affected && <i className="lockdownPin" aria-hidden />}
              <span className="siteFrame" aria-hidden="true" />
              {central && <span className="siteRim" aria-hidden="true" />}
            </section>
          )
        })}
        {editor && !editor.newServer ? (
          <DisabledButton className="site addSite pbNewServer" label={t('New server')}
            reason={display(t('Limit') + ' · ' + puzzleServerLimit + ' ' + t('servers'))}>
            <strong><Glyph name="plus" /></strong> {t('New server')}
          </DisabledButton>
        ) : (newRemote || editor) && (
          <button
            className={'site target addSite' + (editor ? ' pbNewServer' : '')}
            aria-haspopup={editor ? 'dialog' : undefined}
            data-site="new"
            {...control(newRemote)}
            aria-label={newRemote ? text(actionLabel(newRemote)) : undefined}
            {...here(guide?.server === 'new')}
            {...preview.link('new')}
            onClick={newRemote ? () => pressed(newRemote.key) : editor?.newServer}
            data-drop={drag && drag === newRemote?.card ? newRemote.key : undefined}
          >
            <strong><Glyph name="plus" /></strong> {t(editor ? 'New server' : 'New remote')}
            {newPrice && <span className="siteEdge" aria-hidden="true">
              <span className="siteVerb">{t('Install')} · {newPrice}</span>
            </span>}
          </button>
        )}
      </div>
    </div>
  )
}

type Props = { intro?: readonly string[]; controls: BoardControls; covered: boolean; stage: Message }

function PlayTarget({ action: a }: { action: Action }) {
  const { label: actionLabel, t } = useLanguage()
  return <span className="playDrop" data-drop={a.key}>
    <span>{richText(actionLabel(a))}{a.iceHosts?.length ? ' · ' + t('Choose ice') : ''}</span>
  </span>
}

// Switching from a mouse to a tap on a raised card must keep the same
// button under the finger through the click that follows pointerup.
function releaseHandLift({ currentTarget: mat }: PointerEvent<HTMLElement>) {
  if (mat.dataset.lift !== 'pressed') return
  requestAnimationFrame(() => {
    if (mat.dataset.lift === 'pressed') delete mat.dataset.lift
  })
}

// A hand refit can change one sleeve without rerendering the rig or servers.
export const FarHand = createContext<ReactNode>(null)
function FarHandSlot() {
  return useContext(FarHand)
}

export function Arena({ controls: live, intro, covered, stage }: Props) {
  const { t } = useLanguage()
  const { v, drag, actions, taught } = live
  // Only the mat previews a drag. Opening the card panel mid-gesture
  // would resize the mat and move the destination under the finger.
  const selection = useMemo(() => {
    if (!drag) return
    const chosen = v[v.side].hand.find(f => f.uid === drag) ?? rigCard(v, drag)
    if (chosen) return { chosen, menu: board(v, actions, chosen, !!taught, live.menu) }
  }, [v, drag, actions, taught, live.menu])
  const controls = selection ? { ...live, ...selection } : live
  const [arranging, arrange] = useState<RigPreview>()
  const dragControls = useCardDrag(controls, arrange)
  const side = v.side
  const play = playDrop(v, actions, drag)
  const hostPlay = hostDrop(play, taught)
  const programPlay = controls.memoryControls && play?.programTargets?.length ? play : undefined
  const copies = useMemo(() => rigCopies(v.rig), [v.rig])
  const { groupRig, rigOrder, stackCopies, payCards, links } = controls
  const settledRows = useMemo(() => rigRows(v.rig, groupRig, rigOrder), [v.rig, groupRig, rigOrder])
  const arrangement = useMemo(() => arranging?.rows ? rigRows(v.rig, groupRig, rigOrder, arranging.rows) : settledRows,
    [arranging?.rows, settledRows, v.rig, groupRig, rigOrder])
  const rows = useMemo(() => arrangement.map(row => row.map(([type, faces]) => ({
    type, stacks: copyGroups(faces, f => stackCopies && !payCards.has(f.uid) && !links.groups.has(f.uid) ? copyKey(f) : undefined),
  }))), [arrangement, stackCopies, payCards, links])
  const reorder = !intro && rows.flatMap(row => row.flatMap(section => section.stacks)).length > 1
  const servers = useShallowStable(serverControls(controls))
  const corp = useMemo(() => <Servers controls={servers} intro={intro} play={play} />, [servers, intro, play])
  const { lockdown, current } = controls
  const warning = lockdown && <ActivePlayPlate key={lockdown.face.uid} lockdown={lockdown} warning />
  const rig = (!intro || v.rig.length > 0 || (side === 'runner' && drag)) && (
    <div className="rig" data-dense={!intro && (v.rig.length > 6 || settledRows.length > 1) || undefined}
      data-arranging={!!arranging || undefined} data-rows={rows.length > 1 || undefined}>
      {side === 'runner' && play && <PlayTarget action={play} />}
      {v.rig.length ? (
        <div className="rigGroups" style={{ '--rig-count': v.rig.length } as CSSProperties}>
          {rows.map((sections, index) => <div className="rigRow" key={index}>
            {sections.map(({ type, stacks }, position) => {
              const label = type === 'all' ? t('Runner rig') : type === 'facedown' ? t('Facedown')
                : type === 'program' ? t('Programs') : type === 'resource' ? t('Resources') : typeLabel(type, t)
              const occurrence = sections.slice(0, position).filter(g => g.type === type).length
              return <div key={type + occurrence} className="rigGroup" data-type={type} role="group" aria-label={label}>
                {!intro && type !== 'all' && <span className="rigLabel" tabIndex={reorder ? 0 : undefined}
                  aria-keyshortcuts={reorder ? 'Alt+ArrowLeft Alt+ArrowRight Alt+ArrowUp Alt+ArrowDown' : undefined}>{label}</span>}
                <div className="rigCards" data-reorder={reorder ? type : undefined}>
                  {stacks.map(stack => (
                    <div className="rigStack" key={stack[0].uid}
                      data-moving={arranging?.moving.includes(stack[0].uid) || undefined}
                      data-insert={arranging?.rows && arranging.moving.includes(stack[0].uid) || undefined}>
                      {stack.map((item, index) => (
                        <BoardCard key={item.uid} face={item} controls={controls} owner="runner" rigDrop={hostPlay}
                          programDrop={programPlay?.programTargets?.includes(item.uid) ? programPlay : undefined}
                          copyNumber={copies.get(item.uid)}
                          stack={stack.length > 1 ? index === stack.length - 1 ? 'front' : 'strip' : undefined} />
                      ))}
                    </div>
                  ))}
                </div>
              </div>
            })}
          </div>)}
          <span className="rigNewRow" data-landing={arranging?.newRow || undefined} aria-hidden="true">＋ {t('New row')}</span>
        </div>
      ) : (
        controls.editor
          ? <button className="bare" aria-haspopup="dialog" onClick={() => controls.editor?.zone('rig')}>＋ {t('Runner rig')}</button>
          : <small>{'—\u2003'}{t('Runner rig')}{'\u2003—'}</small>
      )}
    </div>
  )
  return <>
    {current && <ActivePlayPlate key={current.uid} current={current} covered={covered} links={controls.links.links} />}
    {lockdown && <ActivePlayPlate key={lockdown.face.uid} lockdown={lockdown} covered={covered} />}
    <main
      className="arena"
      inert={covered}
      {...dragControls}
      // One input owner for all stacks. Tab takes over from a parked
      // pointer, and a touch tap never leaves a card stuck in front.
      onPointerMoveCapture={e => {
        if (e.currentTarget.dataset.lift !== 'hover' && isHoverMove(e))
          e.currentTarget.dataset.lift = 'hover'
      }}
      onPointerDownCapture={e => {
        const mat = e.currentTarget
        if (e.pointerType === 'mouse') mat.dataset.lift = 'hover'
        else if (mat.dataset.lift === 'hover' && (e.target as Element).closest('.hand .cardWrap:hover'))
          mat.dataset.lift = 'pressed'
        else delete mat.dataset.lift
      }}
      onPointerUpCapture={releaseHandLift}
      onPointerCancelCapture={releaseHandLift}
      onFocusCapture={e => { if (e.target.matches(':focus-visible')) e.currentTarget.dataset.lift = 'focus' }}
    >
      <FarHandSlot />
      {side === 'runner' ? corp : rig}
      {side === 'runner' && warning}
      <TurnRibbon controls={controls} stage={stage} handOnly={!!intro && !intro.includes('hq')} />
      {side === 'corp' && warning}
      {side === 'runner' ? rig : corp}
      {controls.discard
        ? <DiscardHand key={controls.decisionId} controls={controls} />
        : <Hand controls={controls} />}
    </main>
  </>
}
