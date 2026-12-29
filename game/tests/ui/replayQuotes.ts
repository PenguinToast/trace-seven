// Expected moves from the synthetic encounters in
// rust/server/src/native/matches/playback/detail/tests/table_breaks.rs.
// The older client fixtures use different copy handles. Only the selected
// rows, printings and charges are common to both recordings.
export const breakQuotes = {
  marjanah: { ice: 'palisade', subroutines: [0], credits: 2, cardPayment: null },
  revolver: { ice: 'karuna', subroutines: [0, 1], credits: 2, cardPayment: null, breakCounter: { type: 'power', count: 2 } },
  matryoshka: { ice: 'whitespace', subroutines: [0, 1], credits: 2, cardPayment: { kind: 'flipHostedCopy' } },
  hantu: { ice: 'karuna', subroutines: [1], credits: 1, cardPayment: null, counterBoost: { type: 'virus', count: 1 } },
  lobisomem: { ice: 'pharos', subroutines: [1, 2], credits: 2, cardPayment: null, breakCounter: { type: 'power', count: 1 } },
  boomerang: { ice: 'pharos', subroutines: [1, 2], credits: 0, cardPayment: { kind: 'trashSelf' } },
}
