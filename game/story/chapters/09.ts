import { at, beto, celia, iara, luz, scene, slip, wire, type ChapterWriter } from '../script.ts'

export const iveGotHim: ChapterWriter = ({ betoAnswered, flatline }) => ({
  side: 'corp',
  deck: 'doubleblind',
  enemyDeck: 'snowmelt',
  level: 2,
  mission: 'ballots',
  fullGame: true,
  strategy:
    'Your first remote install each turn lets A Teia install for free at the other remote. An agenda in one and Urtica Cipher in the other leave Luz guessing. Both can be advanced.',
  debrief:
    'Luz has Beto’s sabotage rig. If you send agendas to Archives, she can steal them all in one run. Protect the discard pile or give up cards from HQ you can spare.',
  title: 'I’ve got him',
  time: 'Week three · Friday · 02:17',
  location: 'Luz station · rooftop relay',
  recap:
    'For a week, Luz and Iara have taken turns at the relay. Luz gave Célia an emergency link in case she couldn’t let go of a call. Tonight a storm hits São Paulo.',
  objective: 'Force the handover to Iara.',
  stakes:
    'Luz is deleting every order that would let Iara take over. Defend the station against Luz herself. Winning as Célia means overriding Luz’s refusal to save her memories.',
  opponent: 'Luz',
  opponentPortrait: 'Luz',
  winLine: flatline
    ? celia('Luz just dropped off the Net. Iara, take the station. Beto, help me wake her up.')
    : celia('The handover’s through. Luz, you can let go.'),
  lossLine: celia('I’ve got one medic locked out and the other one burning up.'),
  opening: [
    at(
      'storm',
      'For a week, Iara and Luz have taken turns at the relay. On the last night of the trial, a storm hits São Paulo. Luz is on duty when lightning strikes the trolleybus wires.',
    ),
    scene(
      'Up on the roof, Célia and Beto watch a whole wall of windows turn red. Luz is taking the shock for hundreds of people at once.',
    ),
    beto('Look at that row. Every one of those would have been an ambulance.'),
    celia('What’s her temperature?'),
    beto('Still climbing. I called Iara in early.'),
    at(
      'windows',
      'Only one red window stays lit. Gil, a crane driver, is trapped in a lift. He can’t reach behind his ear to unplug himself. The next surge will kill him unless somebody takes it for him.',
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
      'Recent memories at risk. Oldest affected call · 21:14 · ambulance 19.',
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
    ...(betoAnswered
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
      'At daybreak the four of them sit at the bus stop opposite the hospital. Ambulances are still pulling in from neighborhoods with no one to take the shock.',
      'Luz station · bus stop',
      'Week three · Friday · 05:11',
    ),
    luz('Célia, would you have done that to Beto?'),
    celia('Taken him off a job? Yes.'),
    luz('You went into my head.'),
    celia('I did.'),
    luz('I asked you to, last week. Tonight I asked you to stop. Can you put both of those things in your report?'),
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
      'My two weeks are up at six. Without a signed contract, the board can use my tape to make two hundred and forty people and seal them into relays.',
    ),
    luz('Suppose the tape is gone and Haas wants to make more people. Could they use my brain instead?'),
    iara('They’d have to ask you, Luz. As long as we’re free, you get to say no.'),
    luz('What if a year from now, we find a way to do this well?'),
    celia(
      'If we wipe the tape, Luz, there’s no going back. I’m sixty. I can’t give them my brain at thirty-two again.',
    ),
    scene('Luz sits beside Iara. Their shoulders just touch.'),
    luz('Iara, would you still erase the tape?'),
    iara('I’d erase it. I still hear that man on the kitchen floor. I won’t give that to forty more people.'),
    luz('I’d make them, Iara. Look at me. I’m furious. I’m going to get on a bus and go home and be furious in my own kitchen. I want them to have that too.'),
    luz('One thing, Doctor. Before every shift, I get to choose who can unplug me. You put that in writing too.'),
    celia('Who would you want?'),
    luz('Beto. Next time I want Beto.'),
    beto('I’ll do it, Luz. And if you have to be angry with me, I’ll still come round with your coffee.'),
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
    prompt: 'Célia has until six to decide what happens to her brain-tape.',
    options: [
      {
        value: 'erase',
        portrait: 'Iara',
        label: 'Help Iara erase the tape · Runner',
        note: 'Iara and Luz keep their memories. Haas can’t make more rescuers from Célia’s tape. Twenty neighborhoods go without protection.',
        response: celia('Erase all of it, Iara. Even the one I’m allowed to keep.'),
      },
      {
        value: 'commission',
        portrait: 'Celia',
        label: 'Order twenty pairs as Célia · Corp',
        note: 'Forty people will wake up with a partner, a salary and the right to leave. They’ll inherit the same need to stay.',
        response: celia(
          'I want to meet every one of them when they wake up. Give them my home number.',
        ),
      },
    ],
  },
})
