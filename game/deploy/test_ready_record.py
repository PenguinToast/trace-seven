import json
import unittest

from ready_record import MAX_WRITES, ReadyWriteUncertain, finish, prepare


FIRST = {"run": 7, "commit": "a" * 40, "digest": "sha256:" + "b" * 64}
SECOND = {"run": 8, "commit": "c" * 40, "digest": "sha256:" + "d" * 64}
THIRD = {"run": 9, "commit": "e" * 40, "digest": "sha256:" + "f" * 64}


class Store:
    def __init__(self):
        self.raw = self.etag = None
        self.reads = self.writes = 0

    def read_ready(self):
        self.reads += 1
        return self.raw, self.etag

    def put_ready(self, raw, etag):
        self.writes += 1
        if etag != self.etag:
            return False
        self.etag = f'"version-{self.writes}"'
        self.raw = raw
        return True

    @property
    def value(self):
        return json.loads(self.raw)


class ReadyRecordTests(unittest.TestCase):
    def test_each_write_is_verified_and_repeated_calls_are_idempotent(self):
        store = Store()
        self.assertTrue(prepare(store, FIRST))
        self.assertEqual(store.value, {"version": 1, "ready": None, "pending": FIRST})
        self.assertEqual((store.reads, store.writes), (2, 1))
        self.assertTrue(prepare(store, FIRST))
        self.assertTrue(finish(store, FIRST))
        self.assertTrue(prepare(store, FIRST))
        self.assertTrue(finish(store, FIRST))
        self.assertEqual(store.writes, 2)
        self.assertEqual(store.value, {"version": 1, "ready": FIRST, "pending": None})

    def test_newer_candidate_preserves_ready_and_older_callbacks_cannot_clear_it(self):
        store = Store()
        prepare(store, FIRST)
        finish(store, FIRST)
        prepare(store, SECOND)
        prepare(store, THIRD)
        self.assertFalse(finish(store, SECOND))
        self.assertFalse(prepare(store, FIRST))
        self.assertFalse(finish(store, FIRST))
        self.assertEqual(store.value, {"version": 1, "ready": FIRST, "pending": THIRD})
        self.assertTrue(finish(store, THIRD))
        self.assertFalse(prepare(store, SECOND))
        self.assertEqual(store.value["ready"], THIRD)

    def test_conflicting_identity_fails_even_if_a_newer_candidate_exists(self):
        store = Store()
        prepare(store, FIRST)
        finish(store, FIRST)
        prepare(store, SECOND)
        for fn in (prepare, finish):
            for altered in (FIRST | {"commit": "0" * 40}, SECOND | {"digest": FIRST["digest"]}):
                with self.subTest(operation=fn.__name__, candidate=altered), self.assertRaises(ValueError):
                    fn(store, altered)
        self.assertEqual(store.writes, 3)

    def test_cannot_mark_ready_without_matching_intent(self):
        store = Store()
        with self.assertRaisesRegex(ValueError, "pending"):
            finish(store, FIRST)
        prepare(store, FIRST)
        with self.assertRaisesRegex(ValueError, "pending"):
            finish(store, SECOND)
        self.assertEqual(store.writes, 1)

    def test_run_numbers_fit_the_production_release_client(self):
        store = Store()
        for run in (0, -1, 10**18, 10**18 + 1, True):
            with self.subTest(run=run), self.assertRaises(ValueError):
                prepare(store, FIRST | {"run": run})
        self.assertEqual(store.reads, 0)
        self.assertTrue(prepare(store, FIRST | {"run": 10**18 - 1}))

    def test_conditional_conflict_rereads_and_yields_to_newer_candidate(self):
        store = Store()
        def race(raw, etag):
            Store.put_ready(store, json.dumps({"version": 1, "ready": None, "pending": SECOND}).encode(), etag)
            return False
        store.put_ready = race
        self.assertFalse(prepare(store, FIRST))
        self.assertEqual(store.reads, 2)
        self.assertEqual(store.value["pending"], SECOND)

    def test_an_intervening_older_release_must_also_be_protected_before_retry(self):
        store = Store()
        observed = []

        def race(raw, etag):
            body = json.dumps({"version": 1, "ready": FIRST, "pending": SECOND}).encode()
            Store.put_ready(store, body, etag)
            return False

        def protect(digests):
            observed.append(digests)
            if SECOND["digest"] in digests:
                raise ValueError("no spare pin")

        store.put_ready = race
        with self.assertRaisesRegex(ValueError, "no spare pin"):
            prepare(store, THIRD, protect=protect)
        self.assertEqual(observed, [[], [FIRST["digest"], SECOND["digest"]]])
        self.assertEqual(store.writes, 1)
        self.assertEqual(store.value["pending"], SECOND)

    def test_ambiguous_response_recovered_with_and_without_a_committed_write(self):
        for committed in (True, False):
            with self.subTest(committed=committed):
                store = Store()
                prepare(store, FIRST)
                def interrupted(raw, etag):
                    store.put_ready = lambda body, version: Store.put_ready(store, body, version)
                    if committed:
                        Store.put_ready(store, raw, etag)
                    raise ReadyWriteUncertain()
                store.put_ready = interrupted
                self.assertTrue(finish(store, FIRST))
                self.assertEqual(store.value["ready"], FIRST)
                self.assertEqual(store.reads, 4 if committed else 5)
                self.assertEqual(store.writes, 2)

    def test_bounded_retry_does_not_treat_http_success_as_proof(self):
        store = Store()
        for claimed_success in (True, False):
            with self.subTest(claimed_success=claimed_success):
                store.reads = 0
                store.put_ready = lambda raw, etag: claimed_success
                with self.assertRaisesRegex(RuntimeError, "Could not verify"):
                    prepare(store, FIRST)
                self.assertEqual(store.reads, MAX_WRITES + 1)

    def test_hard_storage_errors_propagate(self):
        store = Store()
        def forbidden(raw, etag):
            raise PermissionError()
        store.put_ready = forbidden
        with self.assertRaises(PermissionError):
            prepare(store, FIRST)
        self.assertEqual(store.reads, 1)

    def test_ambiguous_or_invalid_stored_data_cannot_be_replaced(self):
        base = {"version": 1, "ready": FIRST, "pending": SECOND}
        for value in ({"unexpected": 1}, base | {"version": True},
                      base | {"pending": SECOND | {"run": True}},
                      base | {"ready": None, "pending": None}, base | {"pending": FIRST},
                      base | {"pending": SECOND | {"run": 10**18}},
                      base | {"pending": FIRST | {"commit": SECOND["commit"]}},
                      base | {"ready": THIRD}, base | {"ready": FIRST | {"digest": "g" * 64}},
                      base | {"pending": SECOND | {"extra": 1}}):
            with self.subTest(value=value):
                store = Store()
                store.raw, store.etag = json.dumps(value).encode(), '"v1"'
                with self.assertRaises(ValueError):
                    prepare(store, THIRD)
                self.assertEqual(store.writes, 0)
        for raw, tag in ((None, '"v1"'), (b'{}', None), (json.dumps(base).encode(), "weak"),
                         (b'{"version":1,"ready":null,"ready":null,"pending":null}', '"v1"')):
            with self.subTest(raw=raw, tag=tag):
                store = Store()
                store.raw, store.etag = raw, tag
                with self.assertRaises(ValueError):
                    prepare(store, THIRD)
                self.assertEqual(store.writes, 0)


if __name__ == "__main__":
    unittest.main()
