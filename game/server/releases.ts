import { readFileSync } from 'node:fs'
import type { Client } from 'pg'
import type { Release, ReleaseInfo, ReleaseNotes } from '../protocol.ts'
import { releaseNumber } from '../version.ts'

// Edit these player-facing highlights before publishing a change. The serving
// replica snapshots them so future edits can't rewrite a previous release.
const notes: ReleaseNotes = {
  title: 'Play solo as a guest and keep your progress when you sign up',
  changes: [
    'Play solo as a guest. New guest games expire 30 days after the last move. Match history shows the deadline. Create an account in the same browser to keep your games, decks and campaign.',
    'Sign in for multiplayer, spectating and bug reports. Player profile now lets you sign out of Trace Seven on all devices.',
    'Drag Jailbreak to HQ or R&D, or Conduit straight to R&D. During the run, both players can see the source card, its effect and the current server. Tap its name to read the full card.',
    'Drag cards to play or install on the board, including programs that host on ice. On touch, start by dragging up. Slide to the edge to reach more servers, or release outside a target to cancel.',
    'When play pauses for abilities, the button names the next step. Start turn costs no click and still lets your opponent respond. Hover or tap Your chance to act to see what happens next.',
    'Use Pause next to stop at your next opportunity. Card choices show actions such as Trash or Derez, and inspecting a card keeps the question in view.',
    'Choose Report a bug in Settings, Match or Menu, or on the result screen. You can link the exact position in your game or replay for the server operator to review privately.',
    'On public servers you can have 2,000 unexpired matches, including up to 16 in progress. Expired games free up a slot.',
    'Browse Match history 30 games at a time. Search finds matches across every page, and returning from a replay brings you back to your place.',
    'In Match history, download a finished match or choose Import replay to watch a file on this device. Each file contains the private cards and decisions visible in the view you chose.',
    'With an account, recordings are available for 90 days after a match ends. Your results and scores stay in Match history. Unfinished games have no time limit.',
    'The game has a new name and logo. Your matches, decks and Second Shift campaign progress are right where you left them.',
    'The original N card back returns as Classic. Choose Classic, Trace, Orbit or Koi under Settings → Your card back, or tap the card beside your name before you ready up. Your choice syncs to your account. Opponents and spectators see it on your cards.',
    'Corp opponents now wait to reveal income assets until their first payout and keep defenses hidden until they can affect the run. Learn to play shows why leaving Nico Campaign facedown can save two credits.',
    'Choose Easy, Medium, Hard or Adaptive directly in Skirmish and campaign briefings. Create room shows each spectator option and lets you compare formats before choosing.',
    'Switch between Corp, Runner and Both with one tap in shared replays and when spectating with a full-info link. Open Moves → Points to see every move that gained agenda points.',
    'Replay uses less data to load a match. Open Moves → Export replay to save the selected perspective as a compressed .json.gz file or plain JSON.',
    'Trace decisions show both strengths and what’s at stake. As Runner, select Match to pay exactly enough to tie. The beam locks on or retracts and the match log records the result.',
    'Enlarged cards in Guide & decklist now keep their printed proportions, even in short windows.',
    'In Replay, pause and scroll up in the sidebar to read earlier events. The log fills the available space and follows the move you select.',
    'Play a replay or step forward to see and hear moves as you would at the table. The controls stay in place during runs and accesses. Scrub or step back to see the board immediately.',
    'In Skirmish and multiplayer, compare identity abilities and game plans before choosing a deck. Search for a card you want to play or a tactic you want to face.',
    'Find a game in Match history by identity, opponent or mode. Resume it, see the result or go straight to Replay.',
    'In Replay, open Moves to browse a turn or jump to a gain in agenda points. Set the playback speed and switch available perspectives without losing your place.',
    'In the deck workshop, compare identities by ability, faction and deck limits. Try searching for tags or draw. Select the art to read the full card.',
    'Select your format to compare card pools and bans. In Filters, see how many cards match each faction, subtype or set before you choose.',
    'Adaptive now moves in half steps. As Runner you can also face an Intro Corp that favors cheap ice and protects its scoring server first. Check the opponent’s name for the current level.',
    'In the workshop and multiplayer, find System Gateway and Gateway + Elevation under Boxed sets. Standard and Startup remain tournament choices.',
    'Architect now combines scoring operations, saves tags to recover stolen agendas and plans for damage on a successful run. Choose a Worlds list under All decks to try these tactics.',
    'In Advanced sparring, Mercury now gets a click back with Swift. AU Co. protects its servers with Byte and Manegarm Skunkworks.',
    'Invite spectators to a multiplayer room. Both players choose whether to share just the public board or also allow a private link with Corp, Runner and both-sides views.',
    'Start Learn to play with both hands visible. Steal Offworld Office as the Runner, then defend it as the Corp. From lesson 3, hands are private.',
    'Try Advanced sparring in Skirmish, Standard multiplayer or the deck workshop. Each faction has a second deck with an opening plan and combinations to practice.',
    'Architect plans mid-run installs, holds back lethal self-damage and looks for ways to score an agenda from hand or recover one from Archives.',
    'Purge dims and shows 0 when there are no virus counters to clear and no card would react. You can still select it.',
    'Try lesson 4 in Learn to play. Choose what to discard, then face a sentry and a barrier on the same run. Open the field guide for examples of all three common ice types and their breakers.',
    'With coaching on in Runner lessons, the discard tray warns when you’re about to lose your last fracter, decoder or killer. In free play, the choice is yours.',
    'Find HQ, R&D and Archives in the Corp panel by the same icons and colors you see on the board. The field guide shows each pile beside its Runner counterpart.',
    'Solid badges take the named action. Outlined badges with an arrow open a choice, such as Score or Advance. Use the info button to read a card and see its other plays without paying.',
    'Scored agendas now say what their abilities do. Forfeiting an agenda takes an explicit choice. Back from a card in Archives, the Heap or a score area returns to that pile.',
    'When Advance and Rez are both available, click the card to advance it facedown. Select the info icon to choose either action. Rezzing an ambush asset always takes an explicit choice, even after your last click.',
    'Open the three-dot menu beside any saved deck to rename, duplicate or delete it. In the workshop, more of your deck fits on screen. Each colored dot is one influence per copy.',
    'Start with a blank deck, edit a copy or return to an unfinished list. Adjust quantities in the catalog and see cards, influence and agenda points update as you build. Select the totals to see what needs fixing.',
    'Try “criminal decoder” or “agenda points=2” in the new workshop search. Filter by faction, subtype, set and cost, or switch to a gallery of full cards.',
    'New decks, multiplayer rooms and Skirmish default to Standard. Select the format info icon to compare card pools, point targets and ban lists.',
    'Multiplayer now groups your games, rooms and rematch offers separately from public seats. First game and Boosted starter come with preset decks. In other formats, browse legal decks by identity and faction.',
    'See who you’re waiting for and keep chatting after the result. Offer a rematch on the same sides or swap Corp and Runner by agreement. Decklists stay private.',
    'The music picks up during runs and settles under dialogue. Listen for ice rezzing, subroutines breaking and distinct endings for a successful run, a jack out or a stop.',
    'Settings → Audio lets you balance music, effects and campaign voices. Turn off button sounds to hear just the game actions, or mute everything without losing your mix.',
    'Select Rewind on the result screen to try a different move. In multiplayer, both players must agree. Rewind closes once you both share the full replay or agree to a rematch.',
    'Follow Iara and Beto from the accident to the voice on the line. All ten chapters have revised dialogue, voices and briefings. The first two matches now track the clues you recover.',
    'Your campaign keeps its chapter, choices and matches. If you were partway through a scene, it starts from the first line of the revised version.',
    'Server and icebreaker highlights respond faster on crowded boards. Your chosen animation speed stays the same.',
    'Hover, focus or tap a solid-underlined card name in a lesson to highlight it on the board. Server names also point to the server.',
    'Dotted underlines explain terms in card text, ice encounters and guides. When choosing which subroutines to break, use the info button beside a line to read it without selecting it.',
    'Your memory tracker uses the chip printed on programs and consoles. Hover or tap it to see how many units you’ve used. Prices and scores also use the symbols on the cards.',
    'Select Explain to highlight the cost, type or ability on a printed card. In Build your toolkit, try both ways of running R&D to see why Conduit reveals extra cards.',
    'When the Runner is tagged, the Corp sees Trash and the credit cost on the resource. Select it to review the cost before confirming.',
    'Gold gently pulses around your next move. Blue draws attention to what’s changing. On a small screen the board glides to your next control. Reduce motion keeps the highlights steady.',
    'The inspect button stays at the card’s edge as it lifts. Balances, costs and credit counters use the gem printed on the cards.',
    'Your opponent’s events and operations flip faceup. Follow the card to Archives or the Heap when it resolves, or watch it close between two violet lines when it leaves the game.',
    'Open Removed, Resolving or Set aside on a player’s panel to inspect those cards. Recent changes keeps the destination even when you skip the animation.',
  ],
}

export async function recordRelease(db: Client, release: Release): Promise<Release[]> {
  const { number, commit, notes } = release
  // Concurrent pods and retries of one workflow must keep the first timestamp.
  await db.query(`
    INSERT INTO game_releases(number, commit_sha, notes) VALUES ($1, $2, $3)
    ON CONFLICT (number) DO NOTHING`, [number, commit, notes])
  const { rows } = await db.query<{
    number: string; commit_sha: string; notes: ReleaseNotes; first_live: Date
  }>(`SELECT number, commit_sha, notes, first_live FROM game_releases
      WHERE number <= $1 ORDER BY number DESC LIMIT 8`, [number])
  if (rows[0]?.commit_sha !== commit) throw Error('Build number reused for a different commit')
  return rows.map(row => ({
    number: Number(row.number), commit: row.commit_sha, notes: row.notes, firstLive: row.first_live.getTime(),
  }))
}

// Called once after the socket starts listening. Local games don't require
// a release ledger; their start time is explicitly labeled as such.
export async function servingRelease(db?: Client): Promise<ReleaseInfo> {
  const commit = process.env.GAME_COMMIT_SHA ?? ''
  if (commit && !/^[0-9a-f]{40}$/.test(commit)) throw Error('Invalid GAME_COMMIT_SHA')
  const current = { number: releaseNumber, commit, notes }
  const started = Date.now()
  // A fresh standalone checkout can run the server tests without building UI assets.
  let browser: string | undefined
  try {
    browser = JSON.parse(readFileSync(new URL('../public/manifest.json', import.meta.url), 'utf8')).browser
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code !== 'ENOENT') throw error
  }
  const [live, ...earlier] = db && releaseNumber ? await recordRelease(db, current) : [current]
  return { live, earlier, started, browser }
}
