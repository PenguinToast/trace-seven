// Each registered function sees an immutable rules view and returns engine instructions.
const score = amount => ({ kind: "score", amount });

export const programs = Object.freeze({
  grain: () => [score(2)],
  hem: ({ reserve }) => [
    score(1),
    ...(reserve >= 1 ? [{ kind: "offerPayment", cost: 1, award: 2 }] : []),
  ],
  fold: () => [score(1), { kind: "schedule", beats: 1, amount: 2 }],
  gauge: () => [{ kind: "peekTop" }, score(2)],
  screen: () => [score(1), { kind: "screen" }],
  border: ({ reserve }) => [score(reserve >= 2 ? 3 : 1)],
  tin: () => [{ kind: "reserve", amount: 2 }, score(1)],
  stripe: ({ ownScore, opposingScore }) => [score(ownScore < opposingScore ? 3 : 1)],
});
