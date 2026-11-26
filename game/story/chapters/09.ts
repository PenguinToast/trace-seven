import { at, beto, celia, iara, luz, scene, slip, wire, type ChapterWriter } from '../script.ts'

export const iveGotHim: ChapterWriter = ({ betoAnswered, flatline }) => ({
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
})
