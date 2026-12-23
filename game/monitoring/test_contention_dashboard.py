"""Rollout contracts for the two dashboards that share Rust permit metrics."""
import json
import unittest

from publish_dashboards import read_dashboards


def contention(dashboard):
    row, = [p for p in json.loads(dashboard)["panels"] if p["title"].startswith("Database contention")]
    return {p["title"]: [t["expr"] for t in p["targets"]] for p in row["panels"]}


class ContentionDashboardTests(unittest.TestCase):
    def setUp(self):
        dashboards = read_dashboards()
        self.health = contention(dashboards["overview.json"])
        self.commands = contention(dashboards["commands.json"])

    def test_command_comparisons_keep_previous_releases_and_scope_to_selected_build(self):
        for panel, targets in self.commands.items():
            for expr in targets:
                with self.subTest(panel=panel):
                    self.assertIn('service_version=~"${build:regex}"', expr)
                    self.assertNotIn("${operation", expr)
        series, = [q for name, q in self.commands.items() if name.startswith("Where time is spent")]
        for name in ("websocket_queue_wait", "websocket_command_duration", "postgres_commit_duration",
                     "pool_wait", "admission_wait", "database_lock"):
            with self.subTest(stage=name):
                query, = [q for q in series if "trace7_" + name + "_seconds_bucket" in q]
                self.assertIn("trace7_" + name + "_seconds_count", query)
                self.assertIn(">= 20", query)

    def test_pressure_is_per_resource_and_missing_samples_never_mean_healthy(self):
        pressure, = self.health["Waiting requests"]
        self.assertIn("min_over_time(trace7_pool_waiting", pressure)
        self.assertIn("count_over_time(trace7_pool_waiting", pressure)
        self.assertIn(">= bool 6", pressure)
        for name in ("Waiting requests", "Busiest resource"):
            expr, = self.health[name]
            self.assertIn("timestamp(trace7_pool_", expr)
            self.assertIn("< 90", expr)
            self.assertNotIn("vector(0)", expr)
        for dashboard, title in ((self.health, "Busiest resource"),
                                 (self.commands, "Capacity in use by replica")):
            query, = dashboard[title]
            self.assertIn("trace7_pool_capacity", query)
            self.assertIn("trace7_pool_in_use", query)
            self.assertNotIn("sum(", query)
