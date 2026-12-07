import { at, beto, celia, iara, luz, scene, slip, wire, type ChapterWriter } from '../script.ts'

export const threeThingsOfMyOwn: ChapterWriter = ({ clinicTests }) => ({
  side: 'runner',
  deck: 'sidechannel',
  enemyDeck: clinicTests ? 'undertow' : 'nrdb92415',
  level: 2,
  mission: 'envelopes',
  fullGame: true,
  strategy: clinicTests
    ? 'Thule’s remotes can hide traps. Try HQ or R&D. Once a turn, Mercury can see an extra card if you get in without breaking a subroutine. Afterimage can bypass a sentry without breaking it.'
    : 'The studio’s remotes can be costly to clear. Look for an opening at HQ or R&D. Mercury gives you an extra access once a turn if you breach either without breaking a subroutine.',
  debrief: clinicTests
    ? 'Plan for the steal itself. Thule deals 1 core damage for each agenda you steal unless you spend a click and 2 credits.'
    : 'Trashing a cheap asset can cost more than it looks. After you steal or trash a Corp card, the studio can tag you with Oppo Research on its next turn.',
  title: 'Three things of my own',
  time: 'Week two · Tuesday',
  location: 'Luz station · workshop',
  recap: clinicTests
    ? 'Célia has saved the tape and put the city’s order on hold. Luz has bought herself a body. In return she’ll spend a year helping Jinteki test prosthetic hands.'
    : 'Célia has saved the tape and put the city’s order on hold. NBN has agreed to pay for Luz’s body. In return she owes them five minutes on live television.',
  objective: 'Give Luz sole control of her body.',
  stakes:
    'The supplier can operate the body from a distance. Win control of its network as Iara to lock it out before Luz moves in.',
  opponent: clinicTests ? 'Thule · Jinteki’s contractor' : 'NBN · studio support',
  winLine: iara('They’re out. Luz, nobody sees through those eyes but you.'),
  lossLine: iara('They can still get in. Keep your eyes shut a little longer.'),
  opening: [
    at(
      'bench',
      'Tuesday morning at Luz station. The new body lies on the workbench. From her little box beside it, Luz watches Célia open the top of the head. Iara is testing the hands.',
    ),
    iara('Do that again.'),
    celia('What?'),
    iara('The hand just waved at me, Célia. Do it again.'),
    celia('I didn’t.'),
    scene(
      'A supplier’s technician is testing it too. He’s three hundred kilometers away. The empty body opens its mouth and wishes them all a pleasant afternoon.',
    ),
    ...(clinicTests
      ? [
          wire(luz('I said I’d come in on Wednesdays. Do they need to be in my hands all week?')),
          celia('No. You signed up for tests at the clinic.'),
        ]
      : [wire(luz('That isn’t coming off my five minutes, is it?')), celia('It had better not be.')]),
    iara('Standard warranty. They can take over for repairs. I cut mine the day I got it.'),
    celia(
      'And when Luz is standing out in the rain with a hand that won’t open, Iara, who comes to fix it?',
    ),
    { ...iara('I do.'), meaning: 'I come to fix it.' },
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
    ...(clinicTests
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
      'Luz station · bus stop',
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
        'At the bus stop, Luz and Iara write out a week of shifts. Each will plug into the relay when it’s her turn. Luz draws one more cable on the page and hands it to Célia.',
      ),
      'On the fare receipt',
      'If I can’t let go, Dr. Vale can plug in here and make me drop the call. — Luz',
    ),
    luz('Célia, the switch keeps new calls out. Once I answer one, I might not be able to let go. If Iara’s there to take over, plug in here and make me.'),
    celia('Even if you beg me for another minute?'),
    luz('I’ll ask for one every minute. I know I will.'),
  ],
})
