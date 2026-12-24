"""Guard the cross-service labels used for storage during a split rollout."""
import json
import re
import unittest

from publish_dashboards import read_dashboards


def targets(dashboard):
    for panel in json.loads(dashboard)["panels"]:
        for target in panel.get("targets", []):
            yield panel["title"], target.get("legendFormat", ""), target.get("expr", "")


class StorageDashboardTests(unittest.TestCase):
    def setUp(self):
        files = read_dashboards()
        self.postgres = list(targets(files["postgres.json"]))
        self.overview = list(targets(files["overview.json"]))

    def test_replay_rows_preserve_historical_samples_and_exclude_whole_archives(self):
        query, = [q for _, legend, q in self.postgres if legend == "Of which replay steps"]
        selector = re.search(r'table=~"([^"]+)"', query).group(1)
        for tables, size in [
            ({"steps": 12, "matches": 4}, 12),
            ({"native_steps": 9, "native_matches": 2, "native_archives": 8}, 9),
            ({"steps": 12, "native_steps": 9, "native_rooms": 7, "native_bootstrap": 1, "native_archives": 8}, 21),
        ]:
            self.assertEqual(sum(n for name, n in tables.items() if re.fullmatch(selector, name)), size)

    def test_fresh_samples_require_row_estimates_for_each_reported_native_table(self):
        checks = [q for title, legend, q in self.postgres + self.overview
                  if title == "Storage sample" or legend == "Storage sample"]
        self.assertEqual(len(checks), 3)
        self.assertEqual(len(set(checks)), 1)
        check = checks[0]
        self.assertIn("unless on(cluster,table) trace7_postgres_pgstattuple_approx_live_tuple_bytes", check)
        self.assertIn('label_replace(trace7_postgres_bytes', check)
        self.assertIn('timestamp(trace7_postgres_bytes', check)
        self.assertIn('and on(job,instance,cluster) (up{', check)
        native = re.search(r'component=~"([^"]+)"', check).group(1)
        for table in ["native_steps", "native_matches", "native_rooms", "native_bootstrap", "native_archives"]:
            self.assertIsNotNone(re.fullmatch(native, table))
        for table in ["steps", "database", "native_secret"]:
            self.assertIsNone(re.fullmatch(native, table))
        for title, legend, query in self.postgres + self.overview:
            if "unless on(cluster,table)" in query:
                with self.subTest(panel=title, series=legend):
                    self.assertEqual(set(re.findall(r'component=~"([^"]+)"', query)), {native})

    def test_missing_coverage_hides_aggregate_totals_at_both_endpoints(self):
        for title, legend, query in self.postgres:
            if "sum(trace7_postgres_pgstattuple_" not in query or "Table storage" in title:
                continue
            with self.subTest(panel=title, series=legend):
                self.assertIn("unless on(cluster,table)", query)
                if "offset 1d" in query:
                    self.assertIn("time() - 86400 - timestamp(trace7_postgres_bytes", query)
                    self.assertEqual(query.count("unless on(cluster,table)"), 2)
