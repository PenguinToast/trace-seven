"""Synchronous CPU driver for the native vector protocol. No training runtime needed."""

import argparse
import hmac
import json
import operator
from pathlib import Path
import struct
import subprocess
import time
from typing import NamedTuple


class Deck(NamedTuple):
    identity: int
    cards: tuple[int, ...]  # Sorted one-based print IDs, including duplicate copies.


class Seat(NamedTuple):
    observation: tuple[int, ...]  # Word 0 is the acting side (0 Corp, 1 Runner).
    actions: tuple[tuple[int, ...], ...]
    decks: tuple[Deck, Deck]  # Corp, Runner
    memory: object


def registrations(pairs):
    cards = json.loads((Path(__file__).resolve().parents[2] / "data/cards.json").read_bytes())
    ids = {name: i for i, name in enumerate(sorted(c["id"] for c in cards), 1)}

    def deck(d, side):
        if d["side"] != side:
            raise ValueError("Unexpected registration order")
        copies = (ids[k] for k, count in d["cards"].items() for _ in range(count))
        return Deck(ids[d["identity"]], tuple(sorted(copies)))

    return [(deck(c, "corp"), deck(r, "runner")) for c, r in pairs]


def random_choice(key, step, count):
    # The oracle controller is separate from the player API and game RNG.
    word = hmac.digest(key, f"oracle-choice/{step}".encode(), "sha256")
    return (struct.unpack_from("<I", word)[0] * count) >> 32


HEADER = struct.Struct("<6I")
DONE = struct.Struct("<2I")


def read_exact(pipe, size):
    data = pipe.read(size)
    if len(data) != size:
        raise EOFError("Incomplete native simulator frame")
    return data


def drive(source, sink, spec, decks, policy):
    """Call policy(list[Seat]) once per frame, expecting (choice, next_memory) per row."""
    games = spec["games"]
    width = min(games, spec["parallel"])
    active, memory = {}, {}
    wins = [0, 0]
    steps = decisions = actions = frames = started = 0
    digest = 2166136261
    stride = None
    while True:
        version, size, n, obs_len, menu_len, done = HEADER.unpack(read_exact(source, HEADER.size))
        if version != 1 or not size or stride not in (None, size) or max(n, done) > width:
            raise ValueError("Invalid vector header")
        stride = size
        for deal, winner in DONE.iter_unpack(read_exact(source, done * DONE.size)):
            if deal not in active or winner > 1:
                raise ValueError("Invalid or duplicate completion")
            del active[deal]
            memory.pop((deal, 0), None)
            memory.pop((deal, 1), None)
            wins[winner] += 1
        if n != min(width, games - sum(wins)):
            raise ValueError("Missing active deal")
        if not n:
            if obs_len or menu_len or active or started != games:
                raise ValueError("Invalid final frame")
            break

        frames += 1
        rows = list(HEADER.iter_unpack(read_exact(source, n * HEADER.size)))
        observations = read_exact(source, obs_len * 4)
        menus = read_exact(source, menu_len * 4)
        batch, keys, picks = [], [], []
        last_lane, option = -1, 0
        for i, (lane, deal, pair, obs, offset, count) in enumerate(rows):
            end = rows[i + 1][3] if i + 1 < n else obs_len
            if not (last_lane < lane < width and deal < games and pair == deal % len(decks)):
                raise ValueError("Invalid lane, deal or matchup")
            last_lane = lane
            if deal == started:
                active[deal] = [lane, 0]
                started += 1
            if deal not in active or active[deal][0] != lane:
                raise ValueError("Unexpected lane reuse")
            if not (obs < end <= obs_len and (i or not obs) and offset == option and count):
                raise ValueError("Invalid observation or action offset")
            option += stride * count
            if option > menu_len:
                raise ValueError("Menu overruns frame")
            side = struct.unpack_from("<i", observations, obs * 4)[0]
            if side not in (0, 1):
                raise ValueError("Unknown acting seat")
            keys.append((deal, side))
            if policy is None:
                key = f"{spec['seed']}/{deal}".encode()
                picks.append(random_choice(key, active[deal][1], count))
            else:
                # No views into a shared frame. A retained row cannot expose another seat.
                obs_row = struct.unpack_from(f"<{end - obs}i", observations, obs * 4)
                opts = tuple(struct.iter_unpack(f"<{stride}i", menus[offset * 4:option * 4]))
                batch.append(Seat(obs_row, opts, decks[pair], memory.get((deal, side))))
            active[deal][1] += 1  # Count forced prompts too, across both seats.
        if option != menu_len or len(active) != n:
            raise ValueError("Invalid frame coverage")
        if policy is not None:
            for k, (choice, state) in zip(keys, policy(batch), strict=True):
                picks.append(operator.index(choice))
                memory[k] = state
        for (deal, side), row, choice in zip(keys, rows, picks, strict=True):
            count = row[-1]
            if not 0 <= choice < count:
                raise ValueError("Policy chose an unavailable action")
            for word in (deal, side, count, choice):
                digest = ((digest ^ word) * 16777619) & 0xFFFFFFFF
            steps += 1
            decisions += count > 1
            actions += count
        sink.write(struct.pack(f"<{n}I", *picks))
        sink.flush()
    return dict(games=games, steps=steps, decisions=decisions, actions=actions, frames=frames,
                wins=dict(corp=wins[0], runner=wins[1]), digest=digest)


def run(workload, exe, policy=None):
    spec = json.loads(Path(workload).read_bytes())
    if policy is None and spec["mode"] != "random":
        raise ValueError("Expected bench.ts --mode random")
    decks = registrations(spec["pairs"])
    start = time.perf_counter()
    with subprocess.Popen([exe, "vector", workload], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as child:
        try:
            result = drive(child.stdout, child.stdin, spec, decks, policy)
            child.stdin.close()
            if child.wait(timeout=10):
                raise RuntimeError(f"Simulator exited with status {child.returncode}")
            if child.stdout.read(1):
                raise ValueError("Trailing simulator output")
        except BaseException:
            child.kill()
            raise
    result["seconds"] = time.perf_counter() - start
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("workload", type=Path)
    parser.add_argument("--exe", type=Path, required=True)
    args = parser.parse_args()
    expected = json.loads(args.workload.read_bytes())["result"]
    actual = run(args.workload, args.exe)
    passed = all(actual[k] == expected[k] for k in ("games", "steps", "decisions", "actions", "wins", "digest"))
    rates = {k + "PerSecond": actual[k] / actual["seconds"] for k in ("games", "steps", "decisions")}
    print(json.dumps(dict(passed=passed, mode="random", ts=expected, vector=actual, vectorRates=rates)))
    raise SystemExit(0 if passed else 1)
