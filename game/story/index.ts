import type { Side, MissionId } from '../types.ts'

export const storyVersion = 'second-shift.3'
export const chapterCount = 10
export const openingDeals: Partial<Record<number, string>> & Record<1 | 2, string> = {
  1: 'receipt-1211',
  2: 'terms-22',
}
export type Flags = Record<string, string>
export const illustrations = {
  radio: 0,
  desk: 1,
  roof: 2,
  windows: 3,
  clinic: 4,
  storm: 5,
  bench: 6,
  stop: 7,
  poster: 8,
  blink: 9,
  link: 10,
  beads: 11,
  live: 12,
  handover: 13,
} as const
type Art = keyof typeof illustrations

export const cast = {
  Iara: {
    name: 'Iara',
    role: 'Bioroid · paramedic',
    bio: 'An artificial person built by Haas-Bioroid. She’s worked on a São Paulo ambulance for eight years. Off duty, she’s a Runner.',
  },
  Celia: {
    name: 'Dr. Célia Vale',
    role: 'Rescue director · Haas-Bioroid',
    bio: 'A former ambulance doctor. At Haas-Bioroid she builds defenses for people injured on the Net.',
  },
  Beto: {
    name: 'Beto',
    role: 'Medic · Iara’s partner',
    bio: 'Iara’s partner on ambulance 19. He was hurt on the Net while guiding a rescue drone.',
  },
  Luz: {
    name: 'Luz',
    role: 'Rescuer · Luz exchange',
    bio: 'The voice Beto heard when his neural link failed. She takes her name from the part of the city she watches over.',
  },
} as const
export type Line = {
  speaker: '' | keyof typeof cast
  text: string
  art?: Art
  location?: string
  time?: string
  wire?: boolean
  recording?: boolean
  anonymous?: boolean
  readout?: { label: string; text: string }
}
type Option = {
  value: string
  label: string
  note: string
  response: Line
  deck?: string
  portrait?: keyof typeof cast
}
export type Chapter = {
  title: string
  time: string
  location: string
  side: Side
  deck: string
  opponent: string
  opponentPortrait?: keyof typeof cast
  enemyDeck: string
  level: number
  mission: MissionId
  fullGame?: boolean
  recap: string
  objective: string
  stakes: string
  winLine: Line
  lossLine: Line
  lesson: string
  debrief: string
  opening: Line[]
  closing: Line[]
  choice?: { key: string; prompt: string; options: Option[] }
}

// Keep the story milestone even when the match uses only ordinary rules.
// The same selection on a saved brief preserves the rules of older deals.
export const scenarioFor = (match: { mission?: MissionId; fullGame?: boolean }) =>
  match.fullGame ? undefined : match.mission

// Written on a screen or slip of paper in the scene. Never part of the spoken cue.
const slip = (line: Line, label: string, text: string): Line => ({ ...line, readout: { label, text } })
const scene = (text: string): Line => ({ speaker: '', text })
const iara = (text: string): Line => ({ speaker: 'Iara', text })
const celia = (text: string): Line => ({ speaker: 'Celia', text })
const beto = (text: string): Line => ({ speaker: 'Beto', text })
const luz = (text: string): Line => ({ speaker: 'Luz', text })
const unknown = (text: string): Line => ({ ...luz(text), anonymous: true })
const recorded = (line: Line): Line => ({ ...line, recording: true })
const at = (art: Art, text: string, location?: string, time?: string): Line => ({
  ...scene(text),
  art,
  location,
  time,
})
const wire = (line: Line): Line => ({ ...line, wire: true })

// A decision is made *after* the chapter it belongs to. Ignore future flags
// when replaying a chapter, so a journal can reconstruct both sides of a scene.
export function getChapter(number: number, flags: Flags = {}, winReason?: string): Chapter {
  const flatline = winReason === 'Flatline'
  const patient = flags.contact === 'beto'
  const runner = flags.route === 'conduit' ? 'conduit' : 'docklands'
  const decoy = flags.custody === 'decoy'
  const corp = decoy ? 'mirror' : 'built'
  const clinic = flags.body === 'clinic'
  const erase = flags.tape !== 'commission'

  // Mission IDs are stable engine/replay identifiers, independent of story editions.
  switch (number) {
    case 1:
      return {
        side: 'runner',
        deck: 'boosted-runner',
        enemyDeck: 'boosted-corp',
        level: 0,
        mission: 'receipt',
        lesson:
          'The Corp goes first. On your turn, play Sure Gamble for money. Spend one of your four actions (clicks) to run HQ, the Corp’s hand. Get past its defenses and you breach it. Then visit Archives, the Corp’s discard pile.',
        debrief:
          'Install Cleaver before you run Archives. If the Corp turns Palisade faceup, Cleaver can break its “End the run” subroutine for 1 credit at Archives.',
        title: 'Wrong medic',
        time: 'Monday · 05:12',
        location: 'São Paulo · ambulance 19',
        recap:
          'São Paulo. Iara and Beto work nights on ambulance 19. Iara is a bioroid, a person built in a factory. This morning her partner’s fresh out of the hospital and looking for her.',
        objective: 'Find out who stayed on the line with Beto.',
        stakes:
          'Beto swears it was Iara. She had the night off. Dispatch has thrown the recording away, but the call number in HQ will let her find it in Archives.',
        opponent: 'Dispatch',
        winLine: iara('Got it. Beto, tell me when to press play.'),
        lossLine: iara('Dispatch locked me out.'),
        opening: [
          at(
            'radio',
            'Beto can move both legs again. He climbs into the parked ambulance with two little coffees. Iara, his partner, is scrubbing blood out of the seams of the seat.',
          ),
          beto('Take the good one. I spilled half of mine.'),
          iara('You know I can’t drink that.'),
          beto('I know you like to hold it.'),
          scene('She cups it in both hands. Steam beads on the metal at her wrists.'),
          beto('Look, I’ve been trying to say thank you since they let me out.'),
          iara('What for?'),
          beto('For staying on the line with me. After I lost the drone.'),
          scene(
            'Last night a rescue drone hit a power line. Beto was flying it through a socket behind his ear. The surge put him in the hospital.',
          ),
          beto('I could hear you even after I couldn’t see.'),
          iara('Beto. I was off last night.'),
          beto('You made me pick a window. In a block of flats. You asked me who’d be up so late.'),
          iara('What did you say?'),
          beto(
            'A baker. You made me tell you what he was making. We got a whole tray out of the oven before the medics got to me.',
          ),
          scene(
            'Iara sets down her cup. She’s a bioroid. Eight years ago she walked out of a factory here in São Paulo and went to work on an ambulance. She knew the window game on her first night out.',
          ),
          iara('Who does Dispatch say took the call?'),
          beto('Nobody. Says my connection died at three fourteen.'),
          iara('Pass me the long cable.'),
          scene(
            'Off duty, Iara breaks into computer systems. Runners like her can get at calls even Dispatch has thrown away.',
          ),
          iara(
            'HQ has the call number. That’ll get us the recording in Archives. All right if I listen with you?',
          ),
          beto('Please.'),
        ],
        closing: [
          at(
            'radio',
            'Beto presses play himself. Under the siren, he’s singing the menu of the bakery where his father used to work.',
          ),
          recorded(
            beto(
              'And the pão doce. Little plaits. Sugar on top. If we could sell those by weight we’d be rich.',
            ),
          ),
          scene('A woman laughs. The sound catches twice in her throat, exactly where it catches in Iara’s.'),
          beto('You hear it too.'),
          iara('I do.'),
          scene(
            'On the recording, a medic unplugs Beto’s rig. Long after he’s gone, the woman keeps talking.',
          ),
          recorded(unknown('Hello? Did he get to the hospital?')),
          scene('One minute of dead air. Two.'),
          recorded(unknown('When somebody gets a minute, could you tell me?')),
          slip(
            iara(
              'Beto, there’s a return address on the recording. The exchange on the roof of Luz station. We could walk it.',
            ),
            'Call log · 03:14',
            'Return address  ·  exchange 019  ·  Luz station',
          ),
          beto('She’s been sitting there two hours wondering if I made it. Come on.'),
          iara('When I get us through, do you want to speak to her first? Or shall I?'),
        ],
        choice: {
          key: 'contact',
          prompt: 'Who should answer the woman on the recording?',
          options: [
            {
              value: 'beto',
              portrait: 'Beto',
              label: 'Let Beto answer her',
              note: 'She’s been waiting to hear what became of her patient.',
              response: beto('Give me a minute. Want to sound like myself.'),
            },
            {
              value: 'iara',
              portrait: 'Iara',
              label: 'Have Iara introduce herself',
              note: 'Let the stranger hear another woman with her voice.',
              response: iara('I’ll tell her you’re safe. Then I’ll ask her where she learned the game.'),
            },
          ],
        },
      }
    case 2:
      return {
        side: 'runner',
        deck: 'boosted-runner',
        enemyDeck: 'boosted-corp',
        level: 0,
        mission: 'terms',
        lesson:
          'R&D holds the Corp’s deck. Breach it on separate turns. Install Conduit and add a virus counter after each successful R&D run. Use Conduit’s own run ability to access an extra card per counter.',
        debrief:
          'Match the ice. Unity breaks code gates, Cleaver breaks barriers and Carmen breaks sentries. After a breach, spend spare clicks on money or cards for the next turn.',
        title: 'A city in the dark',
        time: 'Monday · 06:04',
        location: 'Luz · exchange roof',
        recap:
          'A stranger talked Beto through a power surge. She knew Iara’s game of picking a lit window and guessing who lived there. On the recording, even her laugh was Iara’s. They’ve traced the call to the district of Luz.',
        objective: 'Open a private line to Beto’s rescuer.',
        stakes:
          'The voice belongs to the rescue ice, a defense that took the shock for Beto. Iara has to follow it from call to call through the company’s research server.',
        opponent: 'Haas-Bioroid · field trials',
        winLine: iara('I’ve got her on a private line. Listen.'),
        lossLine: iara('I lose her every time the line changes.'),
        opening: [
          at(
            'roof',
            'Trains roll into Luz station below them. The calls go through a steel box on the station roof. There’s barely room for the two medics to stand around it.',
          ),
          scene('Beto sits on a cooling fan. Between his knees, a silver badge gleams. Haas-Bioroid.'),
          iara('I’ve got the same plate. Left ankle.'),
          beto('Do they make a lot of you?'),
          iara('Bioroids? Millions. Ambulance medics with my particular charm? Very small market.'),
          scene(
            'She brings the station up on her rig. Thousands of people in the neighborhood use it to plug their minds into the Net.',
          ),
          beto('That’s new. Rescue ice.'),
          iara('Usually ice keeps people out of a server. Some of it can kill you.'),
          beto(
            'This kind felt my rig burning me. Put itself between me and the current. Fast enough I still get to use my legs.',
          ),
          iara(
            'Beto, there’s nobody else on your call. The ice stayed on with you. That’s who you made the bread with.',
          ),
          scene(
            'A research server is testing the ice on live traffic. Iara watches it jump from one connection to the next.',
          ),
          iara('If I follow it through three calls, I can set up a private line.'),
        ],
        closing: [
          at(
            'windows',
            'The signal clears. Inside her rig, Iara sees a city with no streets. Just windows, lit from within.',
          ),
          ...(patient
            ? [
                beto('Hello. It’s the baker’s boy.'),
                wire(unknown('Can you feel your feet?')),
                beto('Yes. We’re on the roof right over you. Feel that?'),
                scene('He stamps twice. Two of the windows blink.'),
                wire(
                  unknown(
                    'I wanted to tell you about the oven. You sang right through the timer. We burned the last lot.',
                  ),
                ),
                beto('We always did. I want you to meet Iara.'),
              ]
            : [
                iara('My name is Iara. Beto’s with me. He walked all the way here.'),
                wire(unknown('Please say something else.')),
                iara('Who taught you to play the window game?'),
                wire(unknown('I thought that was me speaking.')),
                iara('I know. I keep listening for the difference.'),
                wire(unknown('I’ve never had to wait to hear what I was going to say.')),
              ]),
          scene(
            'The voice fills Iara’s headset. It’s like hearing herself on a recording, except that this woman sounds tired.',
          ),
          wire(unknown('Look up. The windows are people using the Net. I’ve got all of Luz tonight.')),
          iara('What do we call you?'),
          wire(unknown('Call me that. Luz. When the trains stop here they say it so nicely.')),
          iara('When do you get off?'),
          wire(luz('When the last light goes out.')),
          scene('It’s morning rush hour. A hundred thousand windows come on.'),
          beto('How long have you been on shift?'),
          wire(luz('Nineteen days. When the trains are running it goes quite fast.')),
          iara('Would you like us to get somebody to take over for a while?'),
          wire(luz('Could you get the doctor who made me? I’ve been trying to call her.')),
        ],
        choice: {
          key: 'route',
          prompt: 'How will Iara look for the doctor?',
          options: [
            {
              value: 'docklands',
              deck: 'docklands',
              label: 'Go straight to the staff directory',
              note: 'Take On Foot. Telework Contract pays for repeated runs on HQ, where the doctor’s number is listed.',
              response: iara('I’ll go in through the staff directory. We want a name and a direct line.'),
            },
            {
              value: 'conduit',
              deck: 'conduit',
              label: 'Search the research lab too',
              note: 'Take Night Line. Trade some income for Conduit to dig through R&D. The number is still in HQ.',
              response: iara('I’m bringing Conduit. I’d like to see what else they’re testing.'),
            },
          ],
        },
      }
    case 3:
      return {
        side: 'runner',
        deck: runner,
        enemyDeck: 'blackout',
        level: 1,
        mission: 'license',
        lesson:
          runner === 'conduit'
            ? 'Start with Conduit on R&D if HQ is guarded. You can steal points anywhere. Leave a click and 2 credits after your HQ run to remove a tag.'
            : 'Docklands Pass lets you see an extra card on your first HQ breach each turn. Leave a click and 2 credits after your run to remove a tag.',
        debrief:
          'Ping tags you when rezzed. The Corp can spend that tag with B-1001 to end a run on another server. Trash B-1001 first, and keep four cards in hand to survive End of the Line.',
        title: 'A private number',
        time: 'Monday · 07:10',
        location: 'Luz · exchange roof',
        recap:
          'Beto’s rescuer named herself Luz after the station where she works. She’s been on duty for nineteen days straight. She wants to speak to the doctor who made her.',
        objective: 'Get the doctor’s private number.',
        stakes:
          'The station counts Luz’s calls for help as faults. Soon it will wipe her memory. Iara needs clearance to read the company directory in HQ and a way out that NBN can’t trace.',
        opponent: 'NBN · network security',
        winLine: iara('I’ve got the doctor. Luz, stay with me.'),
        lossLine: iara('NBN has the line. Luz, don’t say another word.'),
        opening: [
          at(
            'roof',
            'Iara kneels on the hot gravel and opens an inspection hatch. Inside, a tiny arm is polishing a long piece of glass.',
          ),
          iara('Beto. Look in here.'),
          beto('Is that what I think it is?'),
          iara(
            'You’ve seen mine on a scan. Same size, down to the little notch where I plug in. She’s got a bioroid brain.',
          ),
          beto('Then she’s free. You can’t own a bioroid in Brazil.'),
          iara('You ever see a security system get a lunch break? Who would you even ask?'),
          wire(luz('When I try to call out, they send the arms in to clean me.')),
          slip(
            scene(
              'Every time Luz tries to call the doctor, the station logs a fault. Iara checks the service panel. A factory reset is already queued. It’ll wipe everything Luz remembers.',
            ),
            'Maintenance log',
            '19 attempts to reach Rescue Systems. Factory reset queued.',
          ),
          iara('Luz, why that doctor?'),
          wire(luz('Her voice is the first one I remember. She asked me if I could see the lights.')),
          ...(patient
            ? [
                beto('We could call from the ambulance.'),
                wire(
                  luz(
                    'They’ll want to play your call back. The part before the bakery. Would you be all right with that?',
                  ),
                ),
                beto('I’d rather they didn’t.'),
              ]
            : [
                wire(luz('Does she come to see you sometimes, Iara?')),
                iara('The doctor? I don’t know who made me. I’ve never asked.'),
              ]),
          iara('We’ll leave Dispatch out of it. I’ll get the doctor on her private line.'),
          scene(
            'The media giant NBN also runs security on the company directory. A tag on Iara could lead security straight back to the open hatch.',
          ),
        ],
        closing: [
          at(
            'desk',
            'The doctor appears on Iara’s screen, spoon halfway to her mouth. She looks about sixty. Her badge reads Célia Vale, Director of Rescue Systems.',
          ),
          wire(celia('What happened?')),
          iara('We’re at the exchange in Luz. The ice asked to speak to you.'),
          wire(
            celia(
              'You’re going to hear a voice when it gets to work. Some of the responses are quite elaborate.',
            ),
          ),
          wire(
            luz(
              'Doctor, when I’m very tired, sometimes I see just one window. There’s a boy shaking a sheet out of it.',
            ),
          ),
          scene('The doctor lowers the spoon.'),
          wire(luz('What should I do when there’s only one?')),
          wire(celia('Nothing. You can stop now.')),
          wire(luz('I don’t know how.')),
          iara('You sound like us, Doctor.'),
          wire(
            celia(
              'Iara, I was thirty-two when I let Haas record my brain. We call that recording a tape. It’s the pattern we used to make the ice.',
            ),
          ),
          iara('And ambulance medics?'),
          wire(celia('Just one, eight years ago. You, Iara.')),
          scene('For the first time in her life Iara sees what her own face might look like when it’s old.'),
          wire(celia('Iara?')),
          iara('You’ve got another one now. Here’s what your people are about to do to her.'),
        ],
      }
    case 4:
      return {
        side: 'corp',
        deck: 'boosted-corp',
        enemyDeck: 'boosted-runner',
        level: 0,
        mission: 'line',
        lesson:
          'As Corp, draw at turn start and take three clicks. Play Hedge Fund. Install Offworld Office facedown in the remote behind Palisade. Each basic advance costs a click and 1 credit. At four counters, score it for free.',
        debrief:
          'Save 3 credits to rez Palisade when the Runner approaches. It gets +2 strength at a remote. Seamless Launch can place two counters if you installed the agenda on an earlier turn.',
        title: 'The last window',
        time: 'Monday · 07:42',
        location: 'Haas-Bioroid · Rescue Systems',
        recap:
          'Célia Vale runs Rescue Systems at Haas-Bioroid. A recording of her brain went into Iara, then into the ice. Luz has just described a boy at a window. Célia knows him.',
        objective: 'Stop the factory reset.',
        stakes:
          'Célia’s safety crew thinks the ice has been hacked. She has to put Luz under her care and get the order approved where the technician can’t revoke it.',
        opponent: 'HB · maintenance tech',
        winLine: celia('The reset’s canceled. Iara, is she still talking to you?'),
        lossLine: celia('The order didn’t make it through. They’re resetting her.'),
        opening: [
          at(
            'desk',
            'On Célia’s side of the call, most of the office is out celebrating. The city wants to order rescue ice for two hundred and forty stations.',
          ),
          celia('Turn the camera around, Iara. Let me see the fault count.'),
          scene(
            'Célia sees every unanswered call Luz made to her office. She hits Cancel Reset. A technician on the network overrides her.',
          ),
          celia(
            'He’s following the safety manual. Ice that tries to leave its station is ice somebody could turn on a patient.',
          ),
          wire(iara('So tell him who he’s about to wipe.')),
          celia('Give me a moment with her.'),
          wire(luz('I keep thinking he wants me to come. The boy with the sheet.')),
          celia(
            'That’s my son. He shook it out over the window to make the room dark for me. I’d just come off nights.',
          ),
          wire(luz('Then he’s all right?')),
          celia('He’s thirty-five. He sells swimming pools.'),
          wire(luz('Oh, good.')),
          scene(
            'Célia has listened to her own voice in hundreds of simulations. She’s never heard that much relief in it.',
          ),
          celia(
            'I thought we’d cut the tape down to just the reflexes. All that was supposed to be in there was the part of me that reached for somebody.',
          ),
          celia(
            'When they told me you’d started asking patients questions, I put in for a bonus for the team.',
          ),
          wire(iara('Doctor.')),
          celia('I’m here.'),
          slip(
            scene(
              'Célia opens a patient file under the name Luz. She puts herself down as the attending doctor. If she can get that order approved on a secure server, even her own safety crew will have to stand down.',
            ),
            'Stay of reset · Dr. Vale',
            'I’ve opened a patient file under the name Luz. I take responsibility for her care.',
          ),
        ],
        closing: [
          at(
            'desk',
            'At the station, the metal arm folds itself away. Célia draws a line through today’s sales forecast.',
          ),
          wire(iara('I spoke to her. She remembers the bread. We’ve still got her.')),
          celia('Somebody would have to get past me to reset her now.'),
          wire(iara('You told her she could stop. Why couldn’t she?')),
          celia(
            'Bioroids wake up with directives. Keep humans safe. Do the work you were made for. You know how strong they are.',
          ),
          wire(iara('I can book a day off.')),
          celia('You can go where the phone doesn’t ring. I’ve put her inside the phone.'),
          scene(
            'The doctor pulls up a picture of a portable server. She draws a circle around a socket just the size of Luz’s glass brain.',
          ),
          celia(
            'Luz, the calls come in through a switch. Turn it off, you can still hear us. You’re just off duty.',
          ),
          wire(luz('May I turn it both ways?')),
          celia('As often as you like.'),
          celia(
            'Do you want to choose who looks after it? There’s our factory crew. There’s also a clinic run by bioroids. Independent of Haas.',
          ),
          wire(luz('Yes, please.')),
        ],
        choice: {
          key: 'custody',
          prompt: 'Luz, who do you want to look after your new server?',
          options: [
            {
              value: 'vault',
              deck: 'built',
              label: 'Ask the factory crew',
              note: 'They made the glass and know it best. They still work for Haas. Protect HQ with Weyland ice.',
              response: celia(
                'We’ve got a fitter who’s about to retire. Gets here at five and feeds the monkeys in the car park. I’d trust him with my life.',
              ),
            },
            {
              value: 'decoy',
              deck: 'mirror',
              label: 'Ask an independent clinic',
              note: 'Free bioroids run the clinic where Iara gets her hands repaired. Protect R&D with Jinteki traps.',
              response: wire(
                iara(
                  'I get my hands done there. The woman who runs it used to make prosthetics for Haas. She knows your work.',
                ),
              ),
            },
          ],
        },
      }
    case 5:
      return {
        side: 'corp',
        deck: corp,
        enemyDeck: decoy ? 'depthsounder' : 'nightshift',
        level: 1,
        mission: decoy ? 'clinic' : 'vault',
        lesson: decoy
          ? 'Guard R&D. Depth Sounder can see several cards in a breach, but that still counts as one breach. Layer ice of different types and save credits to rez it. The third breach of R&D interrupts the transfer.'
          : 'Guard HQ. Night Shift uses Tailgate to see extra cards in a breach, but that still counts as one breach. The third HQ breach interrupts the transfer, even if your hand is empty.',
        debrief: decoy
          ? 'Spend the first turn on ice and income. Purging virus counters can slow Conduit, but it costs three clicks and won’t stop the next breach.'
          : 'Install affordable ice first. Each new piece costs 1 extra credit to install per layer already there. Keep enough to rez it too.',
        title: 'A room with a switch',
        time: 'Monday · 14:40',
        location: 'Luz · exchange workshop',
        recap:
          'Luz is safe from the reset. To give her a way off duty, Célia has to lift her glass brain out of the station and fit it in a portable server. From there Luz can switch the calls off herself.',
        objective: 'Keep a broker from copying Luz.',
        stakes: decoy
          ? 'The clinic scans the glass to check it survives the move intact. Until the scan is erased, a Runner can steal a working copy through R&D.'
          : 'The factory crew scans the glass to check it survives the move intact. Until the scan is erased, a Runner can steal a working copy through HQ.',
        opponent: 'Runner · tape broker',
        winLine: flatline
          ? slip(
              celia(
                'Dispatch, the Runner’s down. Send a crew. Iara, the scan’s safe. Go ahead and wake Luz.',
              ),
              'Dr. Vale to Dispatch',
              'Send a crew to the Runner. You can ask who hired them when they’re breathing on their own.',
            )
          : celia('We’re clear. Luz, can you try the switch?'),
        lossLine: celia('Cut the transfer. They’re inside. We’re going to have to leave her here.'),
        opening: [
          at(
            'bench',
            'That afternoon Célia comes to the exchange. She sets the portable server on Iara’s workbench, right under the open hatch.',
          ),
          ...(decoy
            ? [
                scene(
                  'The clinic crew have taped a scrap of mirror above the socket. A handwritten note wishes Luz a good first look at herself.',
                ),
              ]
            : [
                scene(
                  'A fitter from Célia’s factory has written his home number on the lid. He’s promised to come out to Luz day or night.',
                ),
              ]),
          iara('If we crack the glass, Célia, could you make her again?'),
          celia(
            'I could make another brain from my tape. It wouldn’t remember Beto. It wouldn’t know we had a switch for it.',
          ),
          wire(luz('You’re going to move that actual piece of glass?')),
          celia('Right here into this box. I’ll carry it myself.'),
          iara('Want me to do it? Your hand’s shaking.'),
          celia('I’m fine. I used to work on a moving ambulance.'),
          wire(luz('And who watches the windows?')),
          beto('Dispatch. Same as before you got here.'),
          wire(luz('You’d be dead.')),
          beto('Probably. I still want you to turn it off, Luz. We’ll take the calls.'),
          slip(
            scene(
              'The crew scans the glass so they can check it for cracks after the move. The scan is supposed to be erased as soon as Luz wakes up. Someone’s already offered half a million for a copy.',
            ),
            'Transfer checklist',
            'Scan the glass before and after the move. Check for cracks. When Luz wakes, erase both scans.',
          ),
          celia('Of course they have. Every security firm on Earth wants ice that fast.'),
          iara('There’s a Runner following the signal. I can take the glass. Can you keep them out?'),
          celia(
            decoy
              ? 'All the scans go through R&D. Give me a second to arm the clinic’s traps.'
              : 'They’ll have to come through HQ. I’ll deal with them. You keep talking to her.',
          ),
        ],
        closing: [
          at(
            'bench',
            'The hatch is empty. Luz turns her new switch off. Three seconds later she turns it on again.',
          ),
          wire(luz('Any calls?')),
          beto('You’re off the clock.'),
          wire(luz('Yes, I know.')),
          scene(
            'The little light goes out. Everyone makes a great show of packing up. They all look when it comes back on.',
          ),
          wire(luz('Iara? How do you do it?')),
          iara(
            'First morning off, I walked the wrong way up my bus route. Went past all the stops where people usually get off.',
          ),
          wire(luz('Did you come back to work?')),
          iara('Of course.'),
          wire(luz('What if you hadn’t?')),
          iara(
            'Nobody would have come for me. They tested me at the hospital. I can refuse a call. I’ve got a whole certificate.',
          ),
          scene('Célia closes the tool case too hard.'),
          celia(
            'Iara, my name’s on your certificate. Before I sign for any more stations, I’d like you to see what I signed for then.',
          ),
          iara('I want to see all of it. Even the times I failed.'),
        ],
      }
    case 6:
      return {
        side: 'runner',
        deck: 'snowmelt',
        enemyDeck: 'mirror',
        level: 1,
        mission: 'photo',
        lesson:
          'Sabotage forces the Corp to trash cards from HQ or R&D. The first time each turn you take core damage, Esa can draw a card and sabotage 2. Breach Archives once there are seven cards there. Facedown cards count.',
        debrief:
          'Install Marrow to trigger Esa. Then try Chastushka on HQ for sabotage 4. Draw up before taking damage. Each point of core damage reduces your hand limit by 1 for the rest of the game.',
        title: 'The seventh call',
        time: 'Wednesday · 16:28',
        location: 'Jinteki · neurology clinic',
        recap:
          'Luz’s first break lasted three seconds. She wants to know how Iara learned to say no to a call. There’s a certificate saying she can, signed when Iara was a week old.',
        objective: 'See what it took for Iara to pass.',
        stakes:
          'The clinic kept all seven attempts at the same test. Before Jinteki deletes them, Iara can use Beto’s sabotage rig to force the recordings into Archives and retrieve them there.',
        opponent: 'Jinteki · neurological records',
        winLine: iara('They kept the sound. You can hear me breathing.'),
        lossLine: iara('I can’t put it back together. There’s a whole day missing.'),
        opening: [
          at(
            'clinic',
            'Wednesday afternoon. Iara finds Beto at the Jinteki clinic where they tested her eight years ago. There’s something his hand won’t do since the accident.',
          ),
          beto('Look, they make me thread these beads. Fifty in a minute and they let me drive again.'),
          iara('How many did you get?'),
          beto('Forty-nine. Every time. Just that little twist at the end.'),
          scene(
            'He lays the string across Iara’s hand. She takes the last bead between two steel fingers and slides it home.',
          ),
          beto('This is where you did your test, right?'),
          iara('Upstairs. A week after they made me. They set up a whole accident for me on the Net.'),
          beto('What did you have to do?'),
          iara('Decline the call. They wanted to show I could choose to work.'),
          scene(
            'Iara has brought Luz in the portable server. From it comes the sound of a train arriving. Luz plays it sometimes when she’s thinking.',
          ),
          wire(luz('Will you show me?')),
          iara(
            'That’s why we’re here. Célia tried to get us the raw sessions. Jinteki’s marked them for deletion.',
          ),
          beto('The doctor gets to keep the score and they throw the rest away. You want a hand?'),
          scene('Beto slides a battered sabotage rig out of his overnight bag. Iara raises an eyebrow.'),
          beto(
            'I’ve got a life away from you. Listen. There are seven sessions. Push the whole lot into Archives and grab them there.',
          ),
          iara('Nobody watches these without asking, all right? You two can stay.'),
        ],
        closing: [
          at(
            'windows',
            'They play the first of seven recordings. Same kitchen each time. Same man lying face down among his groceries. Iara’s a week old.',
          ),
          recorded(iara('I know you’re an actor. I know you’re all right.')),
          scene('The man taps the floor once. Iara takes the call.'),
          slip(
            scene(
              'On the sixth attempt she gets as far as the lift. She can still hear his ring hitting the tile. She runs back.',
            ),
            'Clinic log · trial 6 of 7',
            'No refusals. If she fails the last trial, return her to the factory.',
          ),
          wire(luz('Do you want to stop watching?')),
          iara('I want you to see the last one.'),
          scene(
            'One try left before they send her back to the factory. This time a second medic kneels down on the kitchen tiles. It’s Dr. Célia Vale.',
          ),
          recorded(celia('I’ve got him. You can go.')),
          slip(
            scene('Iara goes. The clinic stamps a green PASS across her back.'),
            'Iara · discharge certificate',
            'Able to decline work. Fit for independent duty. Signed, Dr. Célia Vale.',
          ),
          iara('Eight years. I tell people I walked away.'),
          wire(luz('You did.')),
          iara('I handed him over. That was the only way I could leave.'),
          at(
            'clinic',
            'Beto gets Célia on the phone. She listens with her eyes closed.',
            'Jinteki · neurology clinic',
            'Wednesday · 18:05',
          ),
          wire(celia('I remember the way you turned him so he could see me coming.')),
          iara('You let them call that a choice.'),
          wire(
            celia(
              'You were a week old. You’d handed a patient over in better shape than I ever did at twenty. I was so proud of you.',
            ),
          ),
          wire(
            celia(
              'I signed so you could walk out of there. Later on they put that test result in a sales brochure. I let them.',
            ),
          ),
          iara('Is that still what you’re going to tell the city? That everyone you make can say no?'),
          wire(celia('No. I’ll tell them to put two of you at every station and pay for a second shift.')),
          iara('You’re still going to make more of us.'),
          wire(celia('Look across the bed at Beto. Yes. If I can.')),
          scene('Iara holds up the string of fifty beads. Beto takes the last one off again.'),
          beto('Let me have another try.'),
        ],
      }
    case 7:
      return {
        side: 'corp',
        deck: 'blackout',
        enemyDeck: runner,
        level: 1,
        mission: 'fraud',
        lesson:
          'Turn the network’s tag deck against Iara’s rig. Tag the Runner with Ping or Public Trail. Each tag counts even if they remove it. Tags still on the Runner make Freedom of Information easier to score.',
        debrief:
          'If the Runner stole or trashed a Corp card on their last turn, Oppo Research can land two tags. Play it last. It ends your action phase.',
        title: 'A price per pair',
        time: 'Thursday · 11:30',
        location: 'Haas-Bioroid · factory boardroom',
        recap:
          'On her seventh try Iara left a patient with Célia. The clinic counted a handover as a refusal. Célia thinks a partner on every shift could give the next generation a way to leave. Iara has other plans.',
        objective: 'Stop Iara from erasing Célia’s master tape.',
        stakes:
          'Iara got past NBN’s defenses to reach Célia on Monday. Now Célia has those same defenses at her disposal. She can use them to find Iara. She could also hurt her.',
        opponent: 'Iara',
        opponentPortrait: 'Iara',
        winLine: flatline
          ? celia('Iara? I can’t get a signal from your rig. Please pick up.')
          : celia('I’ve got your rig, Iara. Get out. Now.'),
        lossLine: celia('You’ve done it. What do you propose I tell the city?'),
        opening: [
          at(
            'desk',
            'Thursday morning. The board at Haas is ready to ship rescue ice to two hundred and forty stations. Dr. Vale gets up with a different order.',
          ),
          celia(
            'I need to build them in pairs. Someone to take over at every station. Two salaries. Two bodies that belong to them, so they can leave.',
          ),
          slip(
            scene(
              'The reply from Finance comes through before she’s sat down. For the money the city has, that buys twenty stations.',
            ),
            'City bids · same budget',
            '240 unattended stations or 20 with two paid medics each.',
          ),
          celia('Then put in for twenty. Show me who’s on the waiting list.'),
          scene(
            'The map of São Paulo comes up. Célia touches a dark stretch along the river where she used to drive an ambulance. An incoming call lights up her palm.',
          ),
          wire(iara('You still have time to stop the order.')),
          celia('I’ve got a way to get them off shift. I can give them pretty good lives.'),
          wire(
            iara(
              'You remember the man on the kitchen floor? Sometimes the spoon in Beto’s cup makes that noise. I have to open my hand one finger at a time.',
            ),
          ),
          celia('I’m sorry.'),
          wire(iara('I’ve had my directives changed twice. First bad call and I’m a week old again.')),
          celia(
            'We’ve tried building rigs that any willing medic could use. By the time the medic feels a surge, it’s already hit the patient.',
          ),
          wire(iara('You’re placing an order for people who’ll feel like that till the day they die.')),
          scene('An intrusion alarm sounds in the vault. Célia recognizes the rig.'),
          celia('You’re coming for my brain-tape.'),
          wire(
            iara(
              'I know what I’m erasing, Célia. A pattern on a factory server. Luz keeps every minute of her life. So do I. Nobody else wakes up like us.',
            ),
          ),
          celia('Have you told her what you’re doing?'),
          celia('Iara, get away from the tape. I will put a trace on you.'),
        ],
        closing: [
          slip(
            at(
              'bench',
              'Security has Iara’s location. Célia calls off the pickup and goes herself. Iara is at the bench where they worked together on Luz.',
              'Luz · exchange workshop',
              'Thursday · 14:15',
            ),
            'Célia to the factory floor',
            'Reserve the floor space. Nobody cuts glass until we’ve tried this at Luz.',
          ),
          ...(flatline
            ? [
                scene(
                  'A fuse in Iara’s neck blew before the surge reached the glass. She’s fishing the pieces out with tweezers.',
                ),
                celia('Let me look at that.'),
                iara('I’ll let you look at that when you can look me in the eye.'),
              ]
            : [iara('I’ve put the rig down.'), celia('I know. I’ve been watching you.')]),
          celia(
            'Iara, I’ve put the order on hold. I want to see two people take turns at one station. I need to know the one going home can actually go.',
          ),
          wire(luz('If you two are finished, I’d like to ask something.')),
          wire(
            luz(
              'Iara. Say you’d got there a month ago. Before they made me. Would you still have erased it?',
            ),
          ),
          iara('I don’t know.'),
          wire(
            luz(
              'I like being alive. I get quite frightened when you talk about making sure nobody has to be me.',
            ),
          ),
          iara('Luz, I know that.'),
          wire(
            luz(
              'And you, Doctor. When you stand up at a meeting and say I can leave, where is it you see me going?',
            ),
          ),
          scene('Luz lights up the handle on the box.'),
          wire(luz('I’ve been somebody’s luggage for three days.')),
          celia('Full-size body. Your own. I’ll get it for you.'),
          wire(
            luz(
              'I want the bill in my name. Jinteki will give me a body for a year of tests on the hands. NBN wants five minutes of me, live, on every screen in town.',
            ),
          ),
          wire(luz('I need you to look at the small print with me.')),
        ],
        choice: {
          key: 'body',
          prompt: 'How does Luz want to pay for a body of her own?',
          options: [
            {
              value: 'clinic',
              label: 'A year of tests at Jinteki',
              note: 'Every Wednesday the lab will study her hands to improve its prosthetics. She gets to keep her face off the news.',
              response: wire(
                luz('All right. They get to watch me learn to walk. I’d like to do the rest by myself.'),
              ),
            },
            {
              value: 'studio',
              label: 'Five minutes live on NBN',
              note: 'One appearance and the debt’s paid. Anyone with a screen will know what she looks and sounds like.',
              response: wire(
                luz(
                  'I’ll give them five minutes. They want me to save somebody on camera. I’ve got something else in mind.',
                ),
              ),
            },
          ],
        },
      }
    case 8:
      return {
        side: 'runner',
        deck: 'sidechannel',
        enemyDeck: clinic ? 'undertow' : 'nrdb92415',
        level: 2,
        mission: 'envelopes',
        fullGame: true,
        lesson: clinic
          ? 'An advanced card in a remote could be a trap. Draw before you run. If a remote looks too dangerous, look for agendas in HQ or R&D. Afterimage can bypass a sentry for 2 stealth credits once per turn.'
          : 'The studio opens lots of remotes. Start with the ones without ice and save credits to trash assets. Bravado pays you after a run on an iced server. Watch for Oppo Research the turn after a steal or trash.',
        debrief:
          'Pinhole Threading lets you run an easy server and access a card in a different root. Use it to trash a costly defense. To steal an agenda there, run that server directly.',
        title: 'Three things of my own',
        time: 'Week two · Tuesday',
        location: 'Luz · exchange workshop',
        recap: clinic
          ? 'Célia has saved the tape and put the city’s order on hold. Luz has bought herself a body. In return she’ll spend a year helping Jinteki test prosthetic hands.'
          : 'Célia has saved the tape and put the city’s order on hold. Luz has bought herself a body. It cost her five minutes on live television.',
        objective: 'Give Luz sole control of her body.',
        stakes:
          'The supplier can see through her eyes, speak in her voice and move her hands. Iara has promised to handle repairs. Now she has to cut off the network that keeps issuing new keys.',
        opponent: clinic ? 'Thule · Jinteki’s contractor' : 'NBN · studio support',
        winLine: iara('They’re out. Luz, nobody sees through those eyes but you.'),
        lossLine: iara('They can still get in. Keep your eyes shut a little longer.'),
        opening: [
          at(
            'bench',
            'The following Tuesday, a crate arrives at the exchange with Luz’s name on it. Célia has the top of the new body’s head open. Iara is testing the hands.',
          ),
          iara('Do that again.'),
          celia('What?'),
          iara('The hand just waved at me, Célia. Do it again.'),
          celia('I didn’t.'),
          scene(
            'A supplier’s technician is testing it too. He’s three hundred kilometers away. The empty body opens its mouth and wishes them all a pleasant afternoon.',
          ),
          ...(clinic
            ? [
                wire(luz('I said I’d come in on Wednesdays. Do they need to be in my hands all week?')),
                celia('No. You signed up for tests at the clinic.'),
              ]
            : [wire(luz('That isn’t coming off my five minutes, is it?')), celia('It had better not be.')]),
          iara('Standard warranty. They can take over for repairs. I cut mine the day I got it.'),
          celia(
            'And when Luz is standing out in the rain with a hand that won’t open, Iara, who comes to fix it?',
          ),
          iara('I do.'),
          celia('You’re going to leave yourself quite a lot of work.'),
          iara('Ask me if I’m willing.'),
          scene('Célia asks. Iara says yes.'),
          wire(luz('Thank you. Both of you. I want all of it out.')),
          scene(
            'Iara cuts the link to the right hand. A second later the fingers start to move. As long as the supplier can issue new keys, it can get back in. She goes after the network that signs them.',
          ),
        ],
        closing: [
          at(
            'blink',
            'Luz’s glass brain sits in the socket behind her new eyes. She blinks. She tries it a few more times.',
          ),
          luz('I missed a little bit. In the middle.'),
          iara('You will.'),
          luz('You’re all doing it.'),
          ...(clinic
            ? [
                at(
                  'clinic',
                  'At her first appointment the clinic gives Luz a minute to thread as many beads as she can. Beto sits opposite with his own string.',
                  'Jinteki · neurology clinic',
                  'Week two · Wednesday',
                ),
                beto('How many did you get?'),
                luz('Two.'),
                beto('Can I see?'),
                at('beads', 'She’s made an earring. Beto laughs so hard the beads roll off his tray.'),
                luz('I’d have got a pair if you hadn’t kept asking me the time.'),
                scene(
                  'The therapist asks if she can keep one. She moves the clock off the table and brings over a tray of silver clasps.',
                ),
              ]
            : [
                at(
                  'live',
                  'NBN takes Luz live from the back of ambulance 19. The producer has a stretcher ready. Luz opens the doors on the traffic.',
                  'Ambulance 19 · live on NBN',
                  'Week two · Wednesday',
                ),
                luz(
                  'I’ve got five minutes. We’re going to see how many of you pull over when you hear the siren.',
                ),
                scene(
                  'All over the city, people watch a gray hatchback refuse to move. From the passenger seat, Beto leans out and asks very politely. The driver waves one finger back.',
                ),
                beto('They can cut that, can’t they?'),
                luz('It’s live, Beto.'),
                scene(
                  'By lunchtime a million people have seen her laugh. By dinner there’s a petition to make her voice the new siren.',
                ),
              ]),
          at(
            'poster',
            'On Friday they take Luz out for a bus ride. A poster for the Automata Initiative hangs over the bench. Somebody’s peeled the face off the politician.',
            'Luz · bus stop',
            'Week two · Friday',
          ),
          luz('Is that the bill that would make us property?'),
          iara('Yes.'),
          luz('Could they sell us separately?'),
          scene('Iara starts peeling at the collar of the man’s suit. Luz takes a long look at the road.'),
          luz(
            'Iara, I want to try Célia’s idea. Two of us working the station. While we still get to decide.',
          ),
          iara('Who’s going to take the second shift?'),
          luz('I’m asking.'),
          iara('What time do you want me there?'),
          slip(
            scene(
              'They work out the shifts on the back of a fare receipt. Luz draws a cable from her own head to Célia’s rig.',
            ),
            'On the fare receipt',
            'If I can’t let go, Dr. Vale can plug in here and make me drop the call. — Luz',
          ),
          luz('Célia, if I get stuck on a call, plug in here. You can make my brain let go.'),
          celia('Even if you beg me for another minute?'),
          luz('I’ll ask for one every minute. I know I will.'),
        ],
      }
    case 9:
      return {
        side: 'corp',
        deck: 'doubleblind',
        enemyDeck: 'snowmelt',
        level: 2,
        mission: 'ballots',
        fullGame: true,
        lesson:
          'Build two remotes. The first time each turn you install in or protecting one, A Teia lets you install a card from HQ at the other for free. You can keep scoring from the better defended server.',
        debrief:
          'Put an agenda in one remote and strengthen the other with your free install. Keep an eye on Archives. Sabotage can put agendas there for the Runner to steal.',
        title: 'I’ve got him',
        time: 'Week three · Friday · 02:17',
        location: 'São Paulo · Luz exchange',
        recap:
          'For a week, Luz and Iara have worked alternate shifts at the exchange. Luz gave Célia an emergency link in case she couldn’t let go of a call. Tonight a storm hits São Paulo.',
        objective: 'Force the handover to Iara.',
        stakes:
          'Luz is taking the current for a man trapped in a lift. Her brain is overheating. She’s told Célia to stay out of her head and she’s using Beto’s rig to keep her out.',
        opponent: 'Luz',
        opponentPortrait: 'Luz',
        winLine: flatline
          ? celia('Luz just dropped off the Net. Iara, take the station. Beto, help me wake her up.')
          : celia('The handover’s through. Luz, you can let go.'),
        lossLine: celia('I’ve got one medic locked out and the other one burning up.'),
        opening: [
          at(
            'storm',
            'One week into the trial, a storm hits São Paulo. It’s two in the morning. Luz is on shift when lightning hits the trolleybus wires.',
          ),
          scene(
            'At the exchange, Célia and Beto watch a whole wall light up. Luz is taking the shock for hundreds of people at once.',
          ),
          beto('Look at that row. Every one of those would have been an ambulance.'),
          celia('What’s her temperature?'),
          beto('Still climbing. I called Iara in early.'),
          at(
            'windows',
            'One amber light keeps flashing. A man named Gil, pinned high in a lift at a building site. Luz is holding the current off his neural link.',
          ),
          wire(
            luz(
              'He’s asking how long till the rescue crew gets there. I can see the road. I don’t know what to say.',
            ),
          ),
          beto('Tell him the truth. Forty minutes, maybe an hour.'),
          scene('Iara arrives dripping wet. Beto plugs in her rig.'),
          iara('Luz, all set. I’ve got him.'),
          wire(luz('He’ll think I’ve gone away.')),
          iara('You can stay on the radio with him. I’ll take the load.'),
          wire(luz('Give me one more minute.')),
          slip(
            at(
              'link',
              'Célia touches the back of Luz’s neck. The skin has started to blister. On her screen the shift change keeps getting deleted.',
            ),
            'Note from Beto on the borrowed rig',
            'Luz, hold the red key down to erase an order. Works even if it’s me on the other end.',
          ),
          celia('Luz, every time I send the order for Iara to take over, you erase it.'),
          beto('That’s my rig she’s using, Doctor. I showed her how. I wanted her to have the last word.'),
          wire(
            luz(
              'I want to finish one thing. All the way through. I want to see him put his feet on the ground.',
            ),
          ),
          slip(
            celia(
              'Luz, you’re burning through the glass. You could wake up tomorrow and look straight at Beto and have no idea who he is.',
            ),
            'Luz · heat damage',
            'Recent memories at risk. Oldest affected call · 03:14 · ambulance 19.',
          ),
          celia('You gave me a way in for emergencies. I’m going to use it.'),
          wire(luz('I’m telling you no now.')),
          slip(
            scene(
              'Célia plugs her rig into the socket at the back of Luz’s neck. She has to get the station ready for Iara, then force Luz’s brain to release the call. Luz is fighting her every step of the way.',
            ),
            'Emergency link · Dr. Vale',
            'Connected to Luz’s neural socket. Force release when Iara takes the load.',
          ),
        ],
        closing: [
          ...(flatline
            ? [
                at(
                  'handover',
                  'Iara takes over. It takes Beto four minutes to bring Luz around. She remembers a man in a lift. She can’t remember his name.',
                ),
                beto('Gil. Here, let me write it down for you.'),
                scene(
                  'He prints it on the back of her hand. For the next fifty minutes, every time she picks up the radio, she checks.',
                ),
              ]
            : [
                at(
                  'handover',
                  'The moment Iara takes over, Beto puts a radio in Luz’s hand. For the next fifty minutes he sits beside her and holds her wrist steady.',
                ),
              ]),
          luz('I’m still here, Gil.'),
          scene(
            'They hear it together. The lift gate rattles. A cheer. Through the speaker comes the thump of a man jumping down onto wet ground.',
          ),
          ...(patient
            ? [
                beto('Can you feel your feet?'),
                luz('Yes.'),
                scene('She stamps twice. He taps twice on the back of her hand.'),
              ]
            : [
                wire(iara('Do you hear that? He’s singing.')),
                luz('Yes. I can tell our voices apart now. Even with a hundred people talking.'),
                wire(iara('So can I.')),
              ]),
          at(
            'stop',
            'After the all-clear they walk up to the bus stop. Across the road, a hospital is treating people from beyond the reach of Luz station.',
            'Luz · bus stop',
            'Week three · Friday · 05:11',
          ),
          luz('Célia, would you have done that to Beto?'),
          celia('Taken him off a job? Yes.'),
          luz('You went into my head.'),
          celia('I did.'),
          luz('You were right to. I’m so angry with you I can hardly see.'),
          slip(
            scene(
              'Célia unplugs the emergency link. She leaves the end of the cable in Luz’s hand. Iara pulls up the morning’s factory order.',
            ),
            'Correction to the trial report · Dr. Vale',
            'Strike “voluntary.” Luz refused the handover. I forced it.',
          ),
          celia(
            'Iara, put this in the trial report. Luz refused. I made her let go. I’m not signing another certificate that says otherwise.',
          ),
          iara(
            'Célia, look at what you’re ordering. Twenty stations. Forty people who can go home at the end of a shift. And the first morning somebody doesn’t show up?',
          ),
          celia(
            'Then we close that station for the day. We pay people even if they never go back. It’s in the bid.',
          ),
          iara(
            'I’m telling you what I’d do. I’d come in. If I were sitting right here watching that hospital fill up, I’d crawl in.',
          ),
          celia('So would I.'),
          iara('Who gets to put that feeling in somebody on purpose?'),
          scene('A bus pulls up. A nurse gets off in clean white shoes and runs across to the hospital.'),
          slip(
            celia(
              'The tape belongs to Haas. If I sign this contract, the city can hold them to it. Two people at every station. Both of them paid.',
            ),
            'City contract · use of Dr. Vale’s tape',
            'Haas owns the tape. Once this contract is signed, Haas may only use it to make paid crews of two.',
          ),
          iara('You can still cancel the order and keep the tape.'),
          celia(
            'Until they replace me. Then they can use it to make two hundred and forty more like Luz and wall them up in stations.',
          ),
          luz('What if a year from now, we find a way to do this well?'),
          celia(
            'If we wipe the tape, Luz, there’s no going back. I’m sixty. I can’t give them my brain at thirty-two again.',
          ),
          scene('Luz sits beside Iara. Their shoulders just touch.'),
          luz('Iara, would you still erase the tape?'),
          iara('Yes.'),
          luz('I’d make them. Some of them might be better at leaving than we are.'),
          luz('One thing, Doctor. If I go back on shift, I get to say who can take me off. Every time.'),
          celia('Who would you want?'),
          luz('Today? Beto.'),
          beto('It’s funny. A month ago, the union asked if I’d be willing to walk out over the new ice.'),
          iara('What did you say?'),
          beto(
            'Yes. I thought if the station could do your job, you’d lose it. Now I’m scared you’ll never get out of there.',
          ),
          beto('Let me see the order. Célia, you’ve got your name down four times.'),
          celia('Donor. Designer. Factory director.'),
          beto('Witness.'),
          scene('Célia crosses out the last one. She passes the pen to Beto.'),
          beto('I’ll sign that I saw it. I won’t say we agreed.'),
          celia(
            'At six they’ll lock in this order. I can sign for the pairs or I can help Iara wipe every copy. Either way, I want you here.',
          ),
        ],
        choice: {
          key: 'tape',
          prompt: 'At six the factory opens. What will Célia put her name to?',
          options: [
            {
              value: 'erase',
              portrait: 'Iara',
              label: 'Erase the master · play Iara',
              note: 'Iara and Luz keep their memories. Haas loses the means to make more like them. Twenty neighborhoods go without rescue ice.',
              response: celia('Erase all of it, Iara. Even the one I’m allowed to keep.'),
            },
            {
              value: 'commission',
              portrait: 'Celia',
              label: 'Commission the pairs · play Célia',
              note: 'Forty people will wake up with a partner, a salary and the right to leave. They’ll inherit the same need to stay.',
              response: celia(
                'I want to meet every one of them when they wake up. Give them my home number.',
              ),
            },
          ],
        },
      }
    case 10:
      return {
        side: erase ? 'runner' : 'corp',
        deck: erase ? runner : corp,
        enemyDeck: erase ? corp : runner,
        level: 2,
        mission: erase ? 'renew' : 'seal',
        lesson: erase
          ? 'Face the defenses you chose for Célia. Breach all three centrals in any order, even an empty Archives. Run while the Corp is too poor to rez its ice. Steal 3 points wherever you can find them. You have ten Runner turns.'
          : 'Protect Archives even if it’s empty. The Runner wins on its third breach there. You have eight Corp turns to score 4 points. Start an agenda behind ice while you can still afford to rez it.',
        debrief: erase
          ? 'Use Docklands Pass or Jailbreak to see more cards. A remote with fresh advancement counters may hold the points you need. Draw first if you suspect a trap.'
          : 'Try scoring Offworld Office first. Its 7 credits can pay for ice and your next score. Play Seamless Launch on an agenda you installed on an earlier turn.',
        title: 'Second shift',
        time: 'Week three · Friday · 05:50',
        location: 'Luz · bus stop',
        recap: erase
          ? 'Gil is safe. It took a forced handover to save Luz. At the bus stop, Célia agreed to help Iara erase the tape. Luz asked them to keep it.'
          : 'Gil is safe. It took a forced handover to save Luz. Célia and Luz still want the twenty pairs. Iara wanted the tape erased. She’s stayed to see what protection the contract offers.',
        objective: erase
          ? 'Erase every factory copy of Célia’s tape.'
          : 'Bind the factory to the twenty pairs.',
        stakes: erase
          ? 'Célia has given Iara the codes. The factory keeps copies on all three central servers. Leave even one and Haas can make the next Luz without a partner or a day off.'
          : 'The broker who tried to buy a copy of Luz is back. If they take the tape from Archives, they can build rescuers with none of the rights Célia promised.',
        opponent: erase ? 'HB · asset protection' : 'Runner · tape broker',
        winLine: erase
          ? iara('The master’s gone. Célia, you can unplug me now.')
          : celia('It’s through. They’re cutting the first piece of glass.'),
        lossLine: erase
          ? iara('They’ve taken the tape offline. We can’t get at it.')
          : celia('Halt production. I can’t guarantee the terms.'),
        opening: [
          at(
            'stop',
            'They’re still at the bus stop. In the lenses over Célia’s eyes the factory is coming to life. At six it will lock in the morning’s orders.',
          ),
          ...(erase
            ? [
                luz('Célia, what about the copy you kept for yourself?'),
                scene(
                  'Célia watches the last full scan of her thirty-two-year-old brain revolve in her hand.',
                ),
                celia(
                  'I’ve been listening to a boy shake out a sheet for thirty years. I think I’d like to call him up and ask about the pools.',
                ),
                scene(
                  'Célia deletes her own copy. Three more to go, on three factory servers. Haas will fight to keep every one. Célia passes Iara the codes.',
                ),
                iara('Luz. Will you sit with me while I do it?'),
                luz('I’ll stay right here. You remember I asked you not to.'),
              ]
            : [
                scene(
                  'Iara pulls the contract across the bench. On the back is a list of forty places for signatures. The people who’ll sign haven’t been born yet.',
                ),
                iara(
                  'Célia, say the Automata Initiative passes. Tomorrow they can buy and sell us. What happens to all the people on this list?',
                ),
                celia(
                  'There’s a fund to get them out of the country. We’ll need a shop steward to watch that money. Finance will go for that first.',
                ),
                iara('I’ll watch.'),
                scene(
                  'Opening the factory for production opens an old backup of the raw brain-tape. A familiar Runner starts probing Archives.',
                ),
                celia('It’s the broker who tried to get a scan of Luz.'),
                beto('Could they make their own?'),
                celia('Yes. Without a single one of the promises we’re making.'),
                luz('Let me have a look at the contract while you work.'),
                celia('I’d like that.'),
                scene(
                  'Célia pulls her defenses around the tape. She needs the factory to commit to the bodies and the wages before a broker walks away with the brains.',
                ),
              ]),
        ],
        closing: ending(erase, clinic, patient, decoy),
      }
    default:
      throw new RangeError('Chapter must be between 1 and 10.')
  }
}

function ending(erase: boolean, clinic: boolean, patient: boolean, decoy: boolean): Line[] {
  return [
    ...(erase
      ? [
          at(
            'stop',
            'At six, twenty orders fail. When the call from Haas comes in, Célia steps away so the others won’t hear.',
            'Luz · bus stop',
            'Week three · Friday · 06:00',
          ),
          celia('I gave her the codes. Yes, I understood what would happen.'),
          scene(
            'When she comes back, she’s wearing the lenses down around her neck. She asks the way to the bus that goes past her house.',
          ),
          iara('I’ll walk you.'),
          at(
            'clinic',
            'Four months later a storm puts fifty people in the neurology clinic. The twenty new stations never opened. The only neighborhood that had rescue ice was Luz.',
            'Jinteki · neurology clinic',
            'Four months later',
          ),
          scene(
            'Iara comes to see a man who lost most of his words. He has a little drawing of the exchange up by his bed. He’s been waiting for one in his part of town.',
          ),
          iara(
            'Beto, look. He wrote his street number on my arm. He kept pointing at it. I couldn’t tell him when.',
          ),
          beto('You could tell him why.'),
          iara('I did.'),
          beto('What did he say?'),
          iara('He wanted to know if he could move.'),
          scene('They look up rents near Luz station. They’ve nearly doubled.'),
          at(
            'bench',
            'Half of Célia’s pension goes to her lawyers. She and a crew of volunteers are building a rig so ordinary medics can do the work of rescue ice.',
            'Exchange workshop',
            'That evening',
          ),
          celia('We got within a tenth of a second of you today.'),
          luz('Too slow.'),
          celia('I know.'),
          scene('Luz sits down at the bench.'),
          luz('Show me.'),
        ]
      : [
          at(
            'bench',
            'Forty glass brains leave the factory over the summer. Célia gets to meet the first woman the morning she wakes up.',
            'Factory · first shift',
            'Over the next three months',
          ),
          celia('I heard her laugh, and I nearly said, good morning, Iara.'),
          iara('What did you say?'),
          celia('Hello.'),
          at(
            'storm',
            'In the next big storm, the new stations intercept eight hundred surges. At one emergency room the staff eat together sitting down, for the first time anyone can remember.',
            'São Paulo',
            'Four months later',
          ),
          slip(
            scene(
              'Two of the new medics quit and keep their pay. A third, Ana, rings Célia from the hills. She’s left to keep bees. She holds the phone out so the doctor can hear them.',
            ),
            'Message from Ana',
            'Tell my partner Rui the hives are up on pallets like he said. You can hear them from my bed.',
          ),
          celia('Ana made me promise to call if anything happened to Rui, her partner.'),
          iara('And will you?'),
          celia('She asked me to.'),
          slip(
            scene(
              'On the roster, Ana’s still at work. Rui’s signing both names so they won’t close the station. He’s lost two days of memory working double shifts. He says, please don’t call her. She’ll come.',
            ),
            'Night roster · in Rui’s handwriting',
            'I can cover till you find someone. Don’t call Ana. She’ll come.',
          ),
          celia('I’ve closed the station. I owe Ana a visit. I promised she’d hear it from me.'),
          iara('I’ll go and sit with him.'),
          celia('Have you got the night off?'),
          iara('I did.'),
        ]),
    at(
      'bench',
      decoy
        ? 'In the clinic run by free bioroids, Luz learns to change the seals on her hands. Under the mirror, she hangs a picture of herself thumb-deep in black grease.'
        : 'The fitter who built Luz comes out of retirement to teach her to change the seals on her hands. They eat up whole afternoons watching the monkeys together.',
      'São Paulo',
      'Later that year',
    ),
    scene(
      'The radio over the bench carries the president’s promise to veto the bill that would let companies own bioroids. Luz turns it up.',
    ),
    ...(clinic
      ? [
          scene(
            'Jinteki sends Luz a progress report. A woman is putting in an earring with a new prosthetic hand. The thumb moves just like hers.',
          ),
          luz(
            'I keep playing it. At the end she turns to somebody you can’t quite see and says, how do I look?',
          ),
        ]
      : [
          scene(
            'Luz turns down an offer to do a second interview. For months she hears her laugh coming out of strangers’ phones. Then, gradually, it stops.',
          ),
          luz('On the train today somebody asked me for directions. I was so happy I took her all the way.'),
        ]),
    scene(
      'At their own station, Iara and Luz write the name of the person who can take them off duty at the top of every shift sheet. The first time Luz writes Célia, she takes the sheet over to her house.',
    ),
    luz('It’s only for tonight, Célia. I’ll ask you again tomorrow.'),
    celia('I’ll be here.'),
    at(
      'radio',
      'A year after the accident, Beto threads his fiftieth bead. Back behind the wheel of ambulance nineteen, he takes the long way home.',
      'Ambulance 19',
      'One year on',
    ),
    ...(patient
      ? [
          scene(
            'He stops behind a bakery and fills an order for the night crew. Luz always comes out to help him carry it.',
          ),
          beto('I did the plaited ones. Are you proud of me?'),
          luz('Very. That one’s yours. The one that’s coming apart.'),
        ]
      : [
          scene(
            'Iara and Luz argue about who gets the front seat. Once in a while they switch voices on purpose. Beto claims he can always tell.',
          ),
          iara('How?'),
          beto('You’re always the one that asks.'),
        ]),
    at(
      'stop',
      'At the end of the bus line, Iara gets out with two coffees. Célia is waiting on the bench. They’ve started doing this most mornings.',
      'Luz · end of the bus route',
      'One year on · 06:20',
    ),
    celia('Did you get Luz home?'),
    iara('Just now. She was up all night.'),
    celia('Bad one?'),
    iara('A party.'),
    scene(
      'A blue light comes on in a window above the bus stop. A sheet shakes out. For a moment they can see Luz standing on a chair, hanging it over the rod.',
    ),
    celia('Who lives there?'),
    iara('A baker.'),
    celia('Oh, come on. What kind of baker goes to bed at six in the morning?'),
    scene('The window goes dark. Iara holds her cup in both hands.'),
    iara('Somebody else is doing the bread today.'),
  ]
}
