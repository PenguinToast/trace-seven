import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { programs } from "./cards.mjs";

const read = name => readFileSync(new URL(name, import.meta.url), "utf8");
const json = name => JSON.parse(read(name));
const seats = ["A", "B"];
const other = seat => seat === "A" ? "B" : "A";
const pair = (state, key) => seats.map(seat => state.players[seat][key]);
const decks = json("decks.json");
const cards = json("cards.json");
const manifest = json("manifest.json");

function opening() {
  const players = Object.fromEntries(seats.map(seat => [seat, {
    deck: decks[seat].slice(2), hand: decks[seat].slice(0, 2), slot: null, discard: [],
    score: 0, reserve: 3, charged: false, screen: false, calibrated: false,
  }]));
  return { beat: 1, branch: 0, turn: "A", lead: "A", players, revealed: false,
    pending: null, result: null, bonuses: [], queue: [], observations: [] };
}

function gain(state, seat, amount, cardGain) {
  const player = state.players[seat];
  const opponent = state.players[other(seat)];
  if (cardGain && player.charged) {
    amount++;
    player.charged = false;
  }
  if (opponent.screen && amount > 0) {
    amount--;
    opponent.screen = false;
  }
  player.score += amount;
}

function finishBeat(state) {
  for (const bonus of state.bonuses.filter(bonus => bonus.due === state.beat)) {
    gain(state, bonus.seat, bonus.amount, false);
  }
  state.bonuses = state.bonuses.filter(bonus => bonus.due > state.beat);
  for (const player of Object.values(state.players)) {
    player.discard.push(player.slot);
    player.slot = null;
    player.screen = false;
    player.charged = false;
    player.calibrated = false;
    if (state.beat < 3) player.hand.push(player.deck.shift());
  }
  state.revealed = false;
  if (state.beat === 3) {
    const [a, b] = pair(state, "score");
    state.result = a === b ? "draw" : a > b ? "A" : "B";
    state.turn = null;
    state.bonuses = [];
  } else {
    state.beat++;
    state.lead = other(state.lead);
    state.turn = state.lead;
  }
}

function resolve(state) {
  while (state.queue.length) {
    const { seat, step } = state.queue.shift();
    const player = state.players[seat];
    switch (step.kind) {
      case "play": {
        const view = Object.freeze({ reserve: player.reserve, ownScore: player.score,
          opposingScore: state.players[other(seat)].score });
        state.queue.unshift(...programs[player.slot](view).map(effect => ({ seat, step: effect })));
        break;
      }
      case "score": gain(state, seat, step.amount, true); break;
      case "reserve": player.reserve += step.amount; break;
      case "schedule": state.bonuses.push({ seat, due: state.beat + step.beats, amount: step.amount }); break;
      case "screen": player.screen = true; break;
      case "peekTop": state.observations.push({ seat, face: player.deck[0] }); break;
      case "offerPayment":
        state.pending = { seat, cost: step.cost, award: step.award };
        return;
      default: throw new Error("Unknown instruction " + step.kind);
    }
  }
  finishBeat(state);
}

function play(trace) {
  let state = opening();
  let reversible = null;
  const frames = [];
  function capture() {
    const audiences = [...seats, "all"];
    const slots = Object.fromEntries(audiences.map(viewer => [viewer,
      seats.map(seat => {
        const card = state.players[seat].slot;
        return !card || state.revealed || viewer === seat || viewer === "all" ? card : "back";
      })]));
    const peekLog = Object.fromEntries(audiences.map(viewer => [viewer, state.observations
      .filter(event => event.seat === viewer || viewer === "all").map(event => event.face)]));
    const hands = Object.fromEntries(audiences.map(viewer => [viewer, seats.map(seat =>
      viewer === "all" || viewer === seat ? [...state.players[seat].hand] : state.players[seat].hand.length)]));
    const deckOrder = Object.fromEntries(audiences.map(viewer => [viewer, seats.map(seat =>
      viewer === "all" ? [...state.players[seat].deck] : state.players[seat].deck.length)]));
    frames.push({ beat: state.beat, score: pair(state, "score"), reserve: pair(state, "reserve"),
      charge: pair(state, "charged"), branch: state.branch, pending: state.pending?.seat ?? null,
      undoSeat: reversible?.seat ?? null, result: state.result, slots, peekLog, hands, deckOrder });
  }
  capture();
  for (const [seat, action, value] of trace.commands) {
    assert.equal(state.result, null, "match already finished");
    const player = state.players[seat];
    if (action === "undo") {
      assert.equal(reversible?.seat, seat, "undo crossed a boundary");
      const branch = state.branch + 1;
      state = reversible.before;
      state.branch = branch;
      reversible = null;
    } else if (action === "pay") {
      assert.equal(state.pending?.seat, seat, "no matching choice");
      assert.equal(typeof value, "boolean");
      if (value) {
        assert.ok(player.reserve >= state.pending.cost);
        player.reserve -= state.pending.cost;
        gain(state, seat, state.pending.award, true);
      }
      state.pending = null;
      reversible = null;
      resolve(state);
    } else {
      assert.equal(state.pending, null);
      assert.equal(state.turn, seat, "wrong seat to act");
      reversible = { seat, before: structuredClone(state) };
      if (action === "calibrate") {
        assert.ok(!player.calibrated && player.reserve >= 1);
        player.reserve--;
        player.charged = true;
        player.calibrated = true;
      } else {
        assert.equal(action, "submit");
        const index = player.hand.indexOf(value);
        assert.ok(index >= 0 && !player.slot, "illegal submission");
        player.slot = player.hand.splice(index, 1)[0];
        if (state.players[other(seat)].slot) {
          state.revealed = true;
          reversible = null;
          state.queue.push(...[state.lead, other(state.lead)].map(actor => ({ seat: actor, step: { kind: "play" } })));
          resolve(state);
        } else {
          state.turn = other(seat);
        }
      }
    }
    capture();
  }
  return frames;
}

for (const field of ["rules", "catalog", "cardPrograms", "decks", "traces", "verifier", "art"]) {
  assert.ok(read(manifest[field]).length > 0);
}
assert.deepEqual(cards.map(card => card.id).sort(), Object.keys(programs).sort());
const emblems = read(manifest.art);
for (const symbol of [...cards.map(card => card.emblem), manifest.backSymbol]) {
  assert.ok(emblems.includes('id="' + symbol + '"'), "missing art symbol " + symbol);
}
for (const list of Object.values(decks)) {
  assert.equal(list.length, 6);
  assert.ok(list.every(id => Object.hasOwn(programs, id)));
}
const traces = json("traces.json");
const exercised = new Set();
for (const trace of traces) {
  const frames = play(trace);
  assert.deepEqual(frames, play(trace), "unstable replay");
  assert.ok(frames.at(-1).result, "incomplete trace");
  for (const { after, ...fields } of trace.samples) {
    for (const [field, expected] of Object.entries(fields)) {
      assert.deepEqual(frames[after][field], expected, trace.name + " / command " + after + " / " + field);
    }
  }
  for (const { after, command, reason } of trace.rejections ?? []) {
    const commands = [...trace.commands.slice(0, after), command];
    assert.throws(() => play({ commands }), error => error.message.includes(reason));
  }
  for (const [, action, value] of trace.commands) if (action === "submit") exercised.add(value);
  console.log("PASS " + trace.name);
}
assert.deepEqual([...exercised].sort(), Object.keys(programs).sort());
console.log(cards.length + " card programs, " + traces.length + " complete matches");
