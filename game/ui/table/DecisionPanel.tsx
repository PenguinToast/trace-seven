import { IceCascade, useIceCascade } from './Cascade.tsx'
import { TracePanel } from './TracePanel.tsx'
import { isTraceSpend } from './traceBids.ts'
import { AccessCard, accessLabel, useAccessScan } from './AccessCard.tsx'
import { IceStats, Subroutines, SubStatus } from './Subroutines.tsx'
import { ambushAsset, board, isCardPick } from './board.ts'
import { PrintedRules } from '../cards/PrintedRules.tsx'
import { cardStats } from '../cards/cardStats.ts'
import { TokenSummary } from '../cards/CardTokens.tsx'
import { choiceLabels, pickCompletion, pickVerb } from './choiceLabels.ts'
import { InstallPreference } from './InstallPreference.tsx'
import { installIntent } from './installIntent.ts'
import { cards } from '../../catalog.ts'
import { sparring } from '../../lists.ts'
import { sameJson } from '../storage.ts'
import { playerName } from '../playerName.ts'
import type { Action } from '../../types.ts'
import { OpponentStatus } from './OpponentStatus.tsx'
import { Glyph } from '../icons.tsx'
import { useBoardReferences } from './useBoardReferences.ts'
import { LessonText } from './LessonText.tsx'
import { OpenHand } from './OpenHand.tsx'
import { LessonReading } from './ReadingButton.tsx'
import { Readout } from './Readout.tsx'
import { Icon, richText, text, title } from '../shared.tsx'
import { RecentLog } from './matchLog.tsx'
import { TableTalk } from './tableTalk.tsx'
import { ViewingLinks } from './ViewingLinks.tsx'
import { ReviewControls } from './Review.tsx'
import { step } from '../../engine/timing.ts'
import { decisionLabel, passHelp } from '../../decisionLabels.ts'
import { capitalize, faceArt, fullBreakLabel, here, resourceTrashLabel, spec } from './presentation.ts'
import type { TableControls, TableProps } from './useTableControls.ts'
import { PuzzleDesk } from '../puzzles.tsx'

type Props = {
  match: TableProps
  controls: Pick<TableControls, 'board' | 'decision' | 'lesson' | 'options' | 'picker' | 'covered' | 'busy' | 'onMove' | 'back'>
}

export function DecisionPanel({ match, controls }: Props) {
  const { snap, waiting, command, retry, review } = match
  const { brief: b } = snap
  const { covered, busy, onMove, back } = controls
  const { instruction, scripted, tip } = controls.lesson
  const { more, setMore, advice, requestHint } = controls.options
  const { picks, showPicks } = controls.picker
  const { priority, phase, stage, focus, attention, choosingSite, pointer } = controls.decision
  const {
    v, chosen, guide, taught, menu, preview, control,
    pressed, select, cancel, open,
  } = controls.board
  const desk = useIceCascade(v, controls.board.timeline)
  const references = useBoardReferences(desk, v, chosen?.uid ?? taught?.card ?? advice?.action.card ?? attention?.card, snap.openHands && !review)
  const prose = (s: string, namesOnly = false) => <LessonText references={references} namesOnly={namesOnly}>{s}</LessonText>
  const cascade = !chosen && v.cascades?.at(-1)
  const trace = !chosen && !guide && v.traceBid
  const sub = trace && cascade && cascade.ice.uid === trace.uid && !cascade.standalone
    ? cascade.rows.findIndex(r => r.status === 'resolving') : -1
  const discardOnly = !instruction && !!controls.board.discard && !controls.board.actions.length && !chosen
  const our = v[v.side]
  const opening = onMove && v.phase === 'mulligan' && !chosen && !review && !b.chapter && !b.room && snap.decklist
    ? Object.values(sparring).find(d => d.identity === our.identity.id && sameJson(d.cards, snap.decklist))
    : undefined
  const targetSite = (a: Action) =>
    a.server ||
    (v.phase === 'choice' && a.kind === 'choice' ? v.servers.find((s) => s.label === a.label)?.id : undefined)
  const encountered =
    v.run?.ice && ['encounter-ice', 'approach-ice'].includes(v.run.phase)
      ? v.servers.flatMap((s) => s.ice).find((f) => f.uid === v.run?.ice)
      : undefined
  const liveSubs = encountered?.subs?.filter((s) => !s.broken && !s.fired).length
  const basicTurn = onMove && v.phase === 'action' && !v.prompt && !chosen && !review && !instruction
  const reading = guide?.back ? undefined : instruction?.reading
  const access = v.phase === 'access' && !chosen && !!focus?.id && focus.uid === v.focus?.uid
  const reveal = useAccessScan(snap, controls.board.timeline, access)
  const cascadeFocus = cascade && focus?.uid === cascade.ice.uid && !access
  const repeatTitle = focus && (access || (!v.prompt && focus.uid === encountered?.uid))
  const opponentMove = !onMove && !review && !v.winner && !instruction && !chosen
  const showStage = (!opponentMove || encountered?.id || (snap.spectator && v.prompt)) &&
    !basicTurn && (!review?.playback || v.winner || v.prompt || encountered)
  const availableList = guide
    ? guide.action
      ? board(v, v.actions, chosen).primary.filter((a) => a === taught || (!snap.openHands && !a.secondary))
      : []
    : more
    ? [...menu.primary, ...menu.extra]
    : menu.primary
  const { breaks } = controls.board
  const manual = !guide && !chosen && encountered?.subs
    ? availableList.filter(a => a.subIndex !== undefined && encountered.subs![a.subIndex])
    : []
  const picker = encountered?.subs && (manual.length || (encountered.subs.length > 1 && breaks.offers.length))
    ? encountered : undefined
  const coaching = tip && <p className="cue">{prose(tip)}</p>
  const coach = !chosen && !advice && coaching
  const inlineHeader = picker && !focus && !manual.length && !v.prompt
  const selecting = !!picker && !!breaks.picked.length
  const disabled = !!waiting || busy || !!snap.rewind
  const list = selecting ? [] : availableList.filter(a =>
    !(trace && isTraceSpend(a)) &&
    !(picker && !chosen && a.breakQuote && a.kind === 'runner-ability' && a.key !== advice?.action.key) &&
    !manual.includes(a) && !(picks?.automatic && !chosen && isCardPick(a)),
  )
  const notes = choiceLabels(v, list)
  const passDescription = priority && [passHelp, priority.detail].filter(Boolean).join(' ')
  const holdHint = v.holding
    ? 'A pause is set for your next chance to act. Select again to cancel (H).'
    : 'Pause once at your next chance to act, even if Smart would skip it (H).'
  function shortLabel(a: Action) {
    if (a.mode === 'decline') return pickCompletion(v, a)
    if (chosen && isCardPick(a) && a.card === chosen.uid) {
      const install = installIntent(v, a, controls.board.editInstall)
      if (install) return install.label
      if (a.installCost != null) return 'Install · ' + a.installCost + '₡'
      return pickVerb(v, a) ?? 'Choose this card'
    }
    if (a.kind === 'credit' && a.label === 'Gain 1 credit') return '+1 credit'
    if (a.kind === 'draw' && /^Draw \d+ cards?$/.test(a.label)) return a.label.replace(/ cards?$/, '')
    if (access && focus && a.access === 'steal') return a.label.replace(title(focus), 'agenda')
    if (a.kind === 'expend' && chosen?.uid === a.card)
      return 'Reveal and trash · 1 click · ' + (a.creditCost ?? 1) + '₡'
    if (a.kind === 'trash-resource' && a.card === chosen?.uid)
      return resourceTrashLabel(a)
    if (
      chosen?.id &&
      chosen.id === a.id &&
      ['play', 'score', 'rez', 'advance'].includes(a.kind)
    )
      return a.label.replace(' ' + title(chosen), '')
  }
  function btn(a: Action) {
    const short = shortLabel(a)
    const hint = a.emptyPurge ? 'No virus counters to remove or purge abilities to trigger.'
      : a.kind === 'continue' ? passDescription : undefined
    const fires = a.kind === 'continue' && priority?.fires
    const source = !chosen && a.id && ['ability', 'dynamic-ability'].includes(a.kind) &&
      !a.label.includes(cards[a.id].title) ? cards[a.id].title : undefined
    const move = a.dynamic === 'auto-pump-and-break' ? fullBreakLabel(a) : short ?? decisionLabel(v, a)
    const clicks = a.kind === 'play' && a.clickCost && a.clickCost > 1 ? a.clickCost + ' clicks' : undefined
    const label = a.emptyPurge
      ? a.clickCost ? 'Purge 0 virus counters · ' + a.clickCost + '\u00a0clicks' : 'Purge 0'
      : [source, move, notes.get(a), clicks].filter(Boolean).join(' · ')
    const spoken = a.kind === 'expend' && short ? short : a.kind === 'trash-resource' && chosen && a.card === chosen.uid
      ? resourceTrashLabel(a, chosen)
      : short && !notes.has(a) && a.mode !== 'decline'
        ? [isCardPick(a) ? short : undefined, a.label, clicks].filter(Boolean).join(' · ')
        : label
    return (
      <button
        className={
          fires
            ? 'warn'
            : a.kind === 'dynamic-ability' ||
              a.access === 'steal' ||
              ['keep', 'score', 'steal'].includes(a.kind) ||
              (!pointer && !choosingSite && list.length === 1) ||
              (a.kind === 'continue' && (v.phase === 'movement' || liveSubs === 0))
            ? 'primary'
            : ''
        }
        key={a.key}
        {...control(a)}
        data-kind={a.kind}
        data-empty-purge={a.emptyPurge}
        title={hint}
        aria-description={hint}
        data-access={a.access}
        data-preview={a.id ? faceArt(menu.cards.get(a) ?? { id: a.id, uid: '' }) : undefined}
        aria-label={text(spoken)}
        {...here(guide?.action === a.key)}
        disabled={!!guide && a !== taught}
        {...preview.link(targetSite(a), a.card)}
        onClick={(e) => { if (e.detail < 2 || !fires) pressed(a.key) }}
      >
        {a.kind === 'credit' ? <Icon name="credits" /> : a.kind === 'draw' ? <Icon name="deck" /> : null}
        {richText(label)}
      </button>
    )
  }
  const puzzle = match.puzzle && !review && (
    <PuzzleDesk puzzle={match.puzzle} snap={snap} press={pressed} log={() => open('log')} disabled={!!waiting || busy || (!!opponentMove && !snap.botError)} />
  )
  const resolution = cascade && <IceCascade key={cascade.seq} cascade={cascade}
    inspect={cascadeFocus ? () => open('detail') : undefined} />
  const compactLog = !review && (
    <button className="bare compactLog" aria-haspopup="dialog" aria-label="Match log"
      title="Match log (L)" onClick={() => open('log')}>
      <Icon name="log" />
    </button>
  )
  if (puzzle && v.winner) return <aside className="desk">{puzzle}</aside>
  return (
    <aside ref={desk} className="desk" inert={covered}>
      {puzzle}
      {!review?.playback && !focus && !puzzle && (!scripted || review) && <RecentLog view={v} open={() => open('log')} />}
      <div
        className={opponentMove ? 'task opponentTask ' + v.decision : 'task'}
        data-accessing={access || undefined}
        data-ice={encountered?.uid}
        data-unrezzed={encountered && !encountered.rezzed || undefined}
        tabIndex={-1}
        role="region"
        hidden={discardOnly || (!!review && !showStage && !focus && !resolution && !trace)}
        aria-label="Decision panel"
        key={opponentMove ? 'opponent' : chosen?.uid || (instruction ? 'lesson' + instruction.number : v.phase)}
      >
        {(!trace || opponentMove) && <div className="row">
          {opponentMove ? (
            <OpponentStatus
              view={v}
              phase={phase}
              name={snap.spectator?.[v.decision] ?? (b.opponent && playerName(b.opponent))}
              offline={match.opponentOnline === false}
              paused={waiting ? 'Reconnecting' : snap.rewind ? 'Rewind requested' : snap.botError ? 'Opponent needs a retry' : undefined}
            />
          ) : (
            <small>
              {b.room && waiting ? 'Reconnecting…' : instruction
                ? (snap.openHands ? '' : capitalize(v.side) + ' · ') + 'Step ' + instruction.number + ' / ' + instruction.total
                : chosen
                ? choosingSite && !menu.primary.length ? 'Install' : 'Card'
                : v.winner
                ? 'Final board'
                : review
                ? 'Replay'
                : access
                ? accessLabel(reveal)
                : priority
                ? <Readout className="lessonTerm" aria-label="Your chance to act"
                    label={v.window ? 'Priority · Rule ' + step(v.window, v.active) : 'Priority'} help={passDescription}>
                    Your chance to act
                  </Readout>
                : snap.independent || b.runId === 'lessons'
                ? 'Your choice' + (!v.mission ? ' · Play to ' + our.goal : '')
                : v.phase === 'action'
                ? 'Your turn'
                : 'Your decision'}
            </small>
          )}
          {instruction && !chosen && snap.openHands && <OpenHand controls={controls.board} compact />}
          {inlineHeader && (
            <div className="inlineIce"><strong>{prose(title(picker), true)}</strong>
              <small><IceStats ice={picker} /></small>
            </div>
          )}
          {basicTurn && (
            <strong className="clickCount">
              {our.clicks} {our.clicks === 1 ? 'click' : 'clicks'} left
            </strong>
          )}
          {compactLog}
          {chosen && (
            <button className="bare" onClick={back} data-guide={guide?.back}>
              {guide?.back ? 'Back to lesson' : 'Back'}
            </button>
          )}
        </div>}
        {focus && !trace && !(reading && reading.card === focus.id) && (
          <>
            {access ? (
              <AccessCard key={reveal?.at ?? focus.uid} face={focus} access={reveal} inspect={() => open('detail')} />
            ) : !cascadeFocus && (
              <button className="bare focusCard" data-preview={faceArt(focus)} onClick={() => open('detail')}>
                {faceArt(focus) && <img key={focus.id} src={faceArt(focus)} alt="" />}
                <div>
                  <h3>{title(focus)}</h3>
                  <small>View full card <Glyph name="launch" /></small>
                </div>
              </button>
            )}
            {chosen && <TokenSummary stats={cardStats(focus, { strength: true })} />}
            {focus.hosted?.map((f) => (
              <button key={f.uid} data-preview={faceArt(f)} onClick={() => select(f)}>
                {title(f)}
              </button>
            ))}
          </>
        )}
        {trace ? (
          <TracePanel key={controls.board.decisionId} board={controls.board} bid={trace} log={!opponentMove && compactLog}
            sub={sub >= 0 ? sub + 1 : undefined} actions={controls.board.actions} />
        ) : <div aria-live="polite">
          {showStage && (!chosen || (instruction ? !guide?.back : v.prompt && list.some(isCardPick))) && (!repeatTitle || instruction) && (
            <h3>
              {(instruction?.topic === 'tags' || instruction?.topic === 'badPub' || instruction?.topic === 'memory') &&
                <span className="lessonBadge"><Icon name={instruction.topic} /></span>}
              {v.winner
                ? capitalize(v.winner) + ' wins · ' + (v.reason || 'Finished')
                : instruction
                ? <span>{prose(instruction.title, true)}</span>
                : v.prompt
                ? prose(v.prompt)
                : encountered?.id
                ? prose(title(encountered), true)
                : v.run || priority
                ? prose(phase)
                : onMove && !review
                ? our.clicks
                  ? our.clicks + (our.clicks === 1 ? ' click left' : ' clicks left')
                  : 'Finish your turn'
                : stage}
            </h3>
          )}
          {opening && <p className="boardCue">{prose(opening.opening)}</p>}
          {instruction && !guide?.back && (
            <LessonReading lesson={reading}>{prose(instruction.text)}</LessonReading>
          )}
          {guide?.hint && (
            <div className="guideHint">
              <Glyph name="arrow" /> <span>{prose(guide.hint, true)}</span>
            </div>
          )}
          {!chosen && encountered?.id && (
            <small className="iceStats"><IceStats ice={encountered} /></small>
          )}
          {!picker && !chosen && !(cascade && !cascade.complete && cascade.ice.uid === encountered?.uid) && encountered?.subs?.map((sub, i) => <SubStatus key={i} sub={sub} index={i} />)}
        </div>}
        {picker && <Subroutines controls={controls.board} ice={picker} manual={manual} disabled={disabled} />}
        {v.pickProgress && !chosen && (
          <small role="status">{v.pickProgress.picked.length} / {v.pickProgress.limit} chosen</small>
        )}
        <InstallPreference view={v} actions={chosen ? menu.primary : controls.board.actions}
          editInstall={controls.board.editInstall} setEditInstall={controls.board.setEditInstall} />
        {pointer && !picker && !picks?.automatic && !guide && !advice && !(tip && attention?.kind === 'rez') && (
          <p className="boardCue" role="status">
            {prose(pointer)}
          </p>
        )}
        {snap.botError && (
          <p>
            {snap.botError} <button onClick={retry}>Retry</button>
          </p>
        )}
        {!picker && !access && coach}
        {advice && (
          <div className="hint">
            <b>{prose(decisionLabel(v, advice.action), true)}</b> {prose(advice.reason)}
          </div>
        )}
        {basicTurn && resolution}
        <fieldset className="commands" disabled={disabled}
          data-pair={list.length === 2 && list.every(a => a.kind === 'choice' && a.label.length <= 12) || undefined}>
          {!chosen && picks && (picks.automatic || picks.items.length > 4) && (
            <button className={picks.automatic ? 'primary' : 'bare'} onClick={() => showPicks(true)}>
              {picks.automatic ? 'Choose a card' : 'View eligible cards'} · {picks.items.length}
            </button>
          )}
          {list.map((a) =>
            a.kind === 'select' && a.id && !chosen ? (
              <div className="candidate" key={a.key}>
                {btn(a)}
                <button
                  title={'Inspect ' + cards[a.id].title}
                  aria-label={'Inspect ' + cards[a.id].title}
                  onClick={() => select({ id: a.id, uid: a.card! })}
                >
                  <Glyph name="info" />
                </button>
              </div>
            ) : (
              btn(a)
            ),
          )}
          {!guide && !selecting && !!menu.extra.length && (
            <button aria-expanded={more} onClick={() => setMore(!more)}>
              {more ? 'Fewer options' : 'More options'}
            </button>
          )}
        </fieldset>
        {chosen && ambushAsset(chosen.id) && list.some(a => a.kind === 'rez') && (
          <p className="cue">{prose('This ambush works while facedown. Rezzing reveals it to the Runner.')}</p>
        )}
        {!basicTurn && (trace && resolution
          ? <details className="traceSubs"><summary>Subroutines</summary>{resolution}</details>
          : resolution)}
        {(picker || access) && coach}
        {chosen && !advice && (!guide || guide.back) && (!chosen.id || spec(chosen)?.text) && (
          <div className="rulesText printedRules">
            {chosen.id ? <PrintedRules id={chosen.id} face={chosen.face} rules={spec(chosen)!.text} /> : 'Facedown'}
          </div>
        )}
      </div>
      {discardOnly && coaching && <div className="task" role="status">{coaching}</div>}
      {review && <>
        {review.playback && <RecentLog view={v} replay={match.logReplay} open={() => open('log')} />}
        {snap.rewind && <TableTalk snap={snap} offline={waiting} />}
        <ReviewControls b={b} online={!waiting} review={review} log={() => open('log')} prose={prose} />
      </>}
      <div className="tools" hidden={!!review}>
        {match.viewingControls}
        {snap.perspective === 'omni' && <OpenHand controls={controls.board} compact />}
        {command && snap.viewing && <ViewingLinks snap={snap} offline={waiting} />}
        {discardOnly &&
          <button className="bare compactLog" aria-label="Match log" onClick={() => open('log')}><Icon name="log" /></button>}
        {command && !v.winner && (
          <>
            {snap.undo && !puzzle && (
              <button disabled={!!snap.rewind || waiting || busy} onClick={() => pressed('undo')}>
                <Glyph name="undo" /> Undo
              </button>
            )}
            <TableTalk snap={snap} offline={waiting} opponentOnline={match.opponentOnline} />
            {scripted && (
              <button disabled={!!waiting || busy} onClick={() => open('free')}>
                Free play
              </button>
            )}
            {!scripted && (
              <>
                <button
                  disabled={!!snap.rewind}
                  aria-pressed={!!v.holding}
                  title={holdHint}
                  aria-description={holdHint}
                  aria-keyshortcuts="H"
                  onClick={() => pressed('hold')}
                >
                  {v.holding && <Glyph name="check" />} Pause next
                </button>
                {v.stops && (
                  <button
                    title="Choose when play pauses for abilities"
                    disabled={!!snap.rewind}
                    onClick={() => open('timing')}
                  >
                    Timing
                  </button>
                )}
                {onMove && !controls.board.discard && !b.room && !puzzle && (
                  <button onClick={advice ? cancel : requestHint} aria-pressed={!!advice}>
                    {advice ? 'Hide hint' : 'Hint'}
                  </button>
                )}
              </>
            )}
          </>
        )}
        {match.navigation && (
          <button className="playMenu" aria-haspopup="dialog" title={match.navigation.warning}
            aria-description={match.navigation.warning} onClick={() => open('menu')}>
            Menu
          </button>
        )}
        {!snap.spectator && <button className="matchOptions" aria-haspopup="dialog" onClick={() => open('match')}>
          Match
        </button>}
      </div>
    </aside>
  )
}
