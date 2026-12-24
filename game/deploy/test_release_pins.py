import unittest

from release_pins import protect, settle


LIVE, ROLLBACK = "pin-live", "pin-rollback"
PENDING, NEXT = "pin-pending", "pin-pending-next"
A, B, C, D, E = ("sha256:" + ch * 64 for ch in "abcde")


class Pins:
    """Fail a write either before the registry accepts it or during readback."""

    def __init__(self, pending=C, next_pending=D):
        self.tags = {LIVE: A, ROLLBACK: B, PENDING: pending, NEXT: next_pending}
        self.writes = []
        self.states = []
        self.interrupt = None

    def read(self, tag):
        if tag not in self.tags:
            raise RuntimeError("Pin unavailable")
        return self.tags[tag]

    def set(self, tag, digest):
        if tag not in self.tags:
            raise AssertionError("Unexpected registry tag")
        self.writes.append((tag, digest))
        if self.interrupt == (tag, "before"):
            raise RuntimeError("Write failed")
        self.tags[tag] = digest
        self.states.append(self.tags.copy())
        if self.interrupt == (tag, "after"):
            raise RuntimeError("Readback failed")


class ReleasePinTests(unittest.TestCase):
    def test_failed_rollout_keeps_its_only_pin_while_a_replacement_is_staged(self):
        for held, spare in ((PENDING, NEXT), (NEXT, PENDING)):
            with self.subTest(held=held):
                pins = Pins()
                required = {A, B, pins.read(held)}
                protect(pins, required, E)
                self.assertEqual(pins.writes, [(spare, E)])
                self.assertEqual(set(pins.tags.values()), required | {E})

    def test_duplicate_pending_reference_can_be_reused_without_losing_the_intent(self):
        pins = Pins(C, C)
        protect(pins, {A, B, C}, E)
        self.assertEqual(len(pins.writes), 1)
        self.assertEqual(set(pins.tags.values()), {A, B, C, E})

    def test_full_protection_allows_retries_but_never_displaces_a_required_digest(self):
        pins = Pins()
        for candidate in (A, B, C, D):
            protect(pins, {A, B, C, D}, candidate)
        with self.assertRaises(ValueError):
            protect(pins, {A, B, C, D}, E)
        # Even if neither stable tag is required, neither is a staging slot.
        with self.assertRaises(ValueError):
            protect(pins, {C, D}, E)
        self.assertEqual(pins.writes, [])

    def test_unpinned_or_conflicting_authority_fails_before_mutation_even_on_a_retry(self):
        pins = Pins()
        for required, candidate in (({A, E}, C), ({A, E}, E), ({A, B.upper()}, C)):
            with self.subTest(required=required, candidate=candidate), self.assertRaises(ValueError):
                protect(pins, required, candidate)
        for live, rollback in ((E, A), (A, E), (C, C), (A.upper(), B)):
            with self.subTest(live=live, rollback=rollback), self.assertRaises(ValueError):
                settle(pins, live, rollback)
        self.assertEqual(pins.writes, [])

    def test_a_failed_inventory_read_prevents_any_writes(self):
        for tag in (LIVE, ROLLBACK, PENDING, NEXT):
            with self.subTest(tag=tag):
                pins = Pins()
                del pins.tags[tag]
                with self.assertRaises(RuntimeError):
                    protect(pins, {A, B}, E)
                with self.assertRaises(RuntimeError):
                    settle(pins, C, A)
                self.assertEqual(pins.writes, [])

    def test_staging_recovers_a_lost_readback_without_performing_a_second_write(self):
        pins = Pins()
        pins.interrupt = NEXT, "after"
        with self.assertRaises(RuntimeError):
            protect(pins, {A, B, C}, E)
        protect(pins, {A, B, C}, E)
        self.assertEqual(pins.writes, [(NEXT, E)])

    def test_settle_keeps_the_proven_prior_ready_image_instead_of_guessing_from_live(self):
        # C reached Ready before its own pin rotation failed. D is now live.
        pins = Pins()
        settle(pins, D, C)
        self.assertEqual(pins.writes[:2], [(ROLLBACK, C), (LIVE, D)])
        self.assertEqual(pins.tags, {LIVE: D, ROLLBACK: C, PENDING: D, NEXT: D})
        for state in pins.states:
            self.assertTrue({C, D} <= set(state.values()))

    def test_retry_after_stable_rotation_releases_both_abandoned_candidates(self):
        pins = Pins()
        settle(pins, A, B)
        self.assertCountEqual(pins.writes, [(PENDING, A), (NEXT, A)])
        self.assertEqual(pins.tags, {LIVE: A, ROLLBACK: B, PENDING: A, NEXT: A})
        settle(pins, A, B)
        self.assertEqual(len(pins.writes), 2)

    def test_each_interrupted_rotation_preserves_both_roots_and_can_resume(self):
        for tag in (ROLLBACK, LIVE, PENDING, NEXT):
            for when in ("before", "after"):
                with self.subTest(tag=tag, when=when):
                    pins = Pins(D, C) if tag == PENDING else Pins()
                    pins.interrupt = tag, when
                    with self.assertRaises(RuntimeError):
                        settle(pins, C, A)
                    self.assertEqual(pins.writes[-1][0], tag)
                    pins.interrupt = None
                    settle(pins, C, A)
                    self.assertEqual(pins.tags, {LIVE: C, ROLLBACK: A, PENDING: C, NEXT: C})
                    for state in pins.states:
                        self.assertTrue({A, C} <= set(state.values()))

    def test_reverting_to_the_sole_rollback_copy_protects_it_before_swapping(self):
        # The last Ready image may itself have only a pending pin.
        for prior in (A, C, D):
            with self.subTest(prior=prior):
                pins = Pins()
                pins.interrupt = ROLLBACK, "after"
                with self.assertRaises(RuntimeError):
                    settle(pins, B, prior)
                pins.interrupt = None
                settle(pins, B, prior)
                self.assertIn(pins.writes[0], ((PENDING, B), (NEXT, B)))
                self.assertEqual(pins.tags, {LIVE: B, ROLLBACK: prior, PENDING: B, NEXT: B})
                for state in pins.states:
                    self.assertTrue({prior, B} <= set(state.values()))
