"""Optional prospective bandwidth accounting for supervised dual experiments.

The original rolling ledger always contains actual reserved bytes. Under a
fresh dual contract quote charge each *new* eligible reservation at $0.005/GB
in both directions. Never reprice legacy reservations, failed uploads or a
different lease. Keep the original $2 file budget and $0.50 overhead reserve.
"""
import json
import threading
import time

import cloud_traffic as traffic
import cloud_vast as vast


TTL = 60 * 10**9
GROSS_LIMIT = 103_000_000_000
BASE = 100_000_000_000


def _eligible(pair):
    return len(pair) == 2 and all(type(rate) in (int, float) and 0 <= rate <= .005 for rate in pair)


class QuotedBudget(traffic.TransferBudget):
    """Keep raw bookings. Only exact, previously quoted rows get the lower rate."""

    def __init__(self, receipt, api, lease, guard):
        if (lease.get('gpus') != 2 or lease.get('market') != 'on-demand'
                or type(lease.get('id')) is not int or type(lease.get('machine')) is not int
                or not receipt.with_suffix('.traffic.json').is_file()
                or receipt.is_symlink() or json.loads(receipt.read_bytes()) != lease):
            raise RuntimeError('Expected an existing supervised dual ledger')
        super().__init__(receipt)
        self._api, self._lease, self._guard = api, lease, guard
        self._quotes = self.path.with_suffix('.quotes.json')
        self._lock = threading.Lock()
        self._last = None

    def _quote(self):
        # No network calls while holding the cross-process traffic lock.
        self._guard()
        now = time.time_ns()
        if self._last is not None and 0 <= now-self._last[0] < TTL:
            return
        row = vast.owned(self._api, self._lease)
        if (not row or row.get('actual_status') != 'running'
                or row.get('machine_id') != self._lease['machine']):
            raise RuntimeError('Expected the same active contract')
        vast._check_terms(row, self._lease)
        self._guard()
        self._last = [now, row.get('inet_up_cost'), row.get('inet_down_cost')]

    def reserve(self, size):
        with self._lock:
            self._quote()
            return super().reserve(size)

    def _book(self, active, now, size, total):
        if (self.max_bytes != BASE or total > GROSS_LIMIT or self._quotes.is_symlink()
                or not 0 <= now-self._last[0] < TTL or not _eligible(self._last[1:])):
            # Missing, expensive or stale quote can never increase byte limits.
            return super()._book(active, now, size, total)
        held = {t: n for t, n in active}
        if len(held) != len(active) or now in held:
            raise RuntimeError('Ambiguous transfer timestamp')
        data = dict(lease=self._lease['id'], machine=self._lease['machine'], rows=[])
        if self._quotes.exists():
            doc = json.loads(self._quotes.read_bytes())
            if (not isinstance(doc, dict) or not isinstance(doc.get('rows'), list)
                    or dict(doc, rows=[]) != data):
                raise RuntimeError('Wrong bandwidth journal')
            seen = set()
            for row in doc['rows']:
                stamp, n, quoted, up, down = row
                if (type(stamp) is not int or type(n) is not int or type(quoted) is not int
                        or not 0 < quoted <= stamp <= now or stamp-quoted >= TTL
                        or n <= 0 or stamp in seen or not _eligible([up, down])):
                    raise RuntimeError('Invalid bandwidth quote')
                seen.add(stamp)
                if stamp > now-traffic.DAY_NS:
                    if held.get(stamp) != n:
                        raise RuntimeError('Quote has no corresponding reservation')
                    data['rows'].append(row)
        priced = sum(r[1] for r in data['rows'])
        # First charge the proposed batch at the full $0.02/GB. Only earlier
        # matched bookings have a four-to-one rate in this admission check.
        if 4*total - 3*priced > 4*BASE:
            raise RuntimeError('Rolling 24-hour SSH transfer budget exhausted')
        if size:
            self._save([*active, [now, size]])
            data['rows'].append([now, size, *self._last])
            # A crash between writes leaves an ordinary full-price reservation.
            traffic.save_ledger(self._quotes, data)
