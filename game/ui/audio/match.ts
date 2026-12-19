export type MatchSound = {
  style: 'handshake' | 'crosscut'
  beat: 'opening' | 'win' | 'loss'
  durationMs: number
}

type Strike = (at: number, hz: number, peak: number, length: number, to?: number, attack?: number, pan?: number) => void
type Instruments = {
  touch: (hit: 'card', t: number, peak: number, speed: number, pan: number) => void
  tone: Strike
  noise: Strike
  glass: (at: number, hz: number, peak: number, length: number, pan?: number) => void
}

// Anchors follow the visual timeline, while strikes retain their natural
// pitch and attack. The opening follows the score. Both results land on A.
export function matchSound({ style, beat, durationMs }: MatchSound, { tone, noise, glass, touch }: Instruments, root: number) {
  const length = durationMs / 1000
  const cut = style === 'crosscut'
  const win = beat === 'win'

  // Reduced motion lands directly on the next choice. It still needs a
  // distinct sound, with no delayed sweep or slow fade over the new screen.
  if (length <= 0) {
    if (beat === 'opening') {
      noise(0, 1400, .17, .11, 3200)
      tone(.025, root * 1.5, .105, .15)
    } else {
      glass(0, 330, .1, .16)
      tone(.066, win ? 494 : 262, .104, .16)
      glass(.137, win ? 880 : 220, .128, .32)
    }
    return
  }

  if (beat === 'opening') {
    if (cut) {
      // The two sides meet at the seam. A soft opening fifth hangs under
      // the portraits, then two opposing washes part with the panels.
      tone(0, root * .5, .164, length * .62, root * .5, .056)
      tone(.045, root * .75, .089, length * .58, root * .75, .08, -.19)
      glass(.105 * length, root * 2, .105, .47, .22)
      const split = length * .42
      noise(split, 580, .2, .35, 2450, .088, -.58)
      noise(split + .035, 940, .18, .32, 3150, .085, .58)
      tone(split, 165, .137, .31, 92, .04)
    } else {
      // Two short pings leave the identity rails, then lock together on
      // the first target. Keep the repeating raid intro small and dry.
      glass(.034 * length, root * 2, .104, .21, -.42)
      glass(.143 * length, root * 3, .109, .22, .42)
      tone(.4 * length, 247, .125, .17, 165, .004)
      noise(.4 * length, 2180, .115, .075, 720)
    }

    // Three light paper strokes cover the five cards fanning into place.
    // They run on the same mixer channel as the intro so skip cancels all.
    const start = cut ? .595 : .32
    for (let i = 0; i < 3; i++) {
      const at = length * (start + .083 * i)
      noise(at, 1060 + i * 140, .11, .119, 3250, .028, (i - 1) * .35)
      touch('card', at + .018, .205, .97 + i * .04, (i - 1) * .29)
    }
    return
  }

  // Leave space for the decisive action, even at Quick. The opening
  // theme's E–B–A rises an octave for victory or falls E–C–A for defeat.
  // Land the last note during the reveal and let the chord ring out.
  const reveal = Math.max(Math.min(.66, .54 * length), .37 * length)
  const span = Math.min(.66, (length - reveal) * .76)
  const land = reveal + span
  if (cut) noise(Math.max(0, reveal - .073), 750, .128, .27, win ? 2250 : 340, .072)
  tone(reveal, 110, .14, span + 1.4, 110, .064)
  glass(reveal, 330, .133, .98, -.29)
  if (win) {
    glass(reveal + .38 * span, 494, .134, .72, .26)
    tone(land, 110, .14, 1.75, 110, .038)
    tone(land, 440, .111, 1.72, 440, .067, -.24)
    noise(land, 3800, .045, .85, 610, .028)
    glass(land, 880, .083, 1.58, .27)
    tone(land, 661, .068, 2.27, 661, .216, .11)
    tone(land, 278, .076, 2.11, 277, .294, -.31)
    glass(land + .21, 1318, .046, 1.24, .36)
  } else {
    glass(reveal + .47 * span, 262, .13, .86, .26)
    tone(land, 55, .16, 1.58, 55, .017)
    tone(land, 220, .15, 1.98, 220, .089)
    tone(land, 263, .058, 2.16, 261, .285, .29)
    tone(land, 329, .087, 1.16, 329, .14, -.22)
  }
}
