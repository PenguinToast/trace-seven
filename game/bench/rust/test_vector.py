"""Small in-memory protocol tests. No subprocess or native build required."""

from io import BytesIO
import struct
import unittest

from vector import Deck, Seat, drive


SPEC = dict(games=3, parallel=2, seed="test/é")
DECKS = [(Deck(1, (2, 2)), Deck(3, (4,))), (Deck(5, (6,)), Deck(7, (8, 9)))]


def frame(rows=(), done=()):
    meta, obs, actions = [], [], []
    for lane, deal, side, count in rows:
        meta.extend((lane, deal, deal % 2, len(obs), len(actions), count))
        obs.extend([side, -1, 8][:2 + side])
        for i in range(count):
            actions.extend((i, -2))
    words = [1, 2, len(rows), len(obs), len(actions), len(done)]
    for deal, winner in done:
        words.extend((deal, winner))
    words.extend(meta + obs + actions)
    return struct.pack(f"<{len(words)}i", *words)


def stream():
    return BytesIO(
        frame([(0, 0, 0, 3), (1, 1, 0, 2)])
        + frame([(0, 0, 1, 1), (1, 1, 0, 4)])
        + frame([(0, 0, 0, 6), (1, 2, 0, 2)], [(1, 1)])
        + frame([(0, 0, 1, 5)], [(2, 0)])
        + frame(done=[(0, 1)])
    )


class VectorTest(unittest.TestCase):
    def test_oracle_hash_counts_forced_and_cross_seat_prompts(self):
        sink = BytesIO()
        result = drive(stream(), sink, SPEC, DECKS, None)
        self.assertEqual(result["wins"], {"corp": 1, "runner": 2})
        self.assertEqual(result["digest"], 1069480048)
        self.assertEqual(sink.getvalue(), struct.pack("<7I", 1, 1, 0, 2, 4, 0, 0))

    def test_private_history_follows_deal_and_seat_across_lane_reuse(self):
        seen = []

        def policy(batch):
            for row in batch:
                seen.append(row)
                yield len(row.actions) - 1, len(seen)

        sink = BytesIO()
        drive(stream(), sink, SPEC, DECKS, policy)
        self.assertEqual([r.memory for r in seen], [None, None, None, 2, 1, None, 3])
        self.assertEqual(seen[2], Seat((1, -1, 8), ((0, -2),), DECKS[0], None))
        self.assertEqual(seen[3].decks, DECKS[1])
        self.assertEqual(seen[5].decks, DECKS[0])
        self.assertEqual(sink.getvalue(), struct.pack("<7I", 2, 1, 0, 3, 5, 1, 4))

    def test_no_partial_reply_for_illegal_or_incomplete_policy_batch(self):
        for answers in [[(0, None), (2, None)], [(0, None)]]:
            sink = BytesIO()
            with self.assertRaises(ValueError):
                drive(stream(), sink, SPEC, DECKS, lambda batch: answers)
            self.assertEqual(sink.getvalue(), b"")

    def test_incomplete_and_duplicate_completions_fail(self):
        with self.assertRaises(EOFError):
            drive(BytesIO(stream().getvalue()[:-1]), BytesIO(), SPEC, DECKS, None)
        bad = frame([(0, 0, 0, 1), (1, 1, 1, 1)]) + frame(done=[(0, 0), (0, 1)])
        with self.assertRaises(ValueError):
            drive(BytesIO(bad), BytesIO(), SPEC, DECKS, None)


if __name__ == "__main__":
    unittest.main()
