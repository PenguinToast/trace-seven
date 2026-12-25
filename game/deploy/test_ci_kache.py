import os
import subprocess
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

import ci_kache as cache


class CompilerCacheTests(unittest.TestCase):
    def test_rust_and_wrapper_must_match_the_selected_linux_release(self):
        requested = {"rust": "1.2.3", cache.KACHE: "4.5.6"}
        url = "https://github.com/kunobi-ninja/kache/releases/download/v4.5.6/kache-{}-unknown-linux-musl.tar.gz"
        release = {"version": "4.5.6",
                   "platforms.linux-x64": {"url": url.format("x86_64"), "checksum": "sha256:" + "a" * 64},
                   "platforms.linux-arm64": {"url": url.format("aarch64"), "checksum": "sha256:" + "b" * 64}}
        lock = {"rust": [{"version": "1.2.3"}], cache.KACHE: [release]}
        self.assertEqual(cache.asset("amd64", "1.2.3", requested, lock), (url.format("x86_64"), "a" * 64))
        self.assertEqual(cache.asset("arm64", "1.2.3", requested, lock), (url.format("aarch64"), "b" * 64))
        with self.assertRaises(ValueError):
            cache.asset("amd64", "1.2.4", requested, lock)
        with self.assertRaises(ValueError):
            cache.asset("amd64", "1.2.3", {**requested, cache.KACHE: "4.5.7"}, lock)
        release["platforms.linux-arm64"] = release["platforms.linux-x64"]
        with self.assertRaises(ValueError):
            cache.asset("arm64", "1.2.3", requested, lock)

    def test_bad_download_fails_before_extraction(self):
        with tempfile.TemporaryDirectory() as tmp, patch("subprocess.run") as extract:
            archive = Path(tmp) / "kache.tar.gz"
            archive.write_bytes(b"wrong release")
            with self.assertRaisesRegex(ValueError, "differs from mise.lock"):
                cache.unpack(archive, "a" * 64, Path(tmp))
            extract.assert_not_called()

    def test_disk_pressure_bypasses_cache_without_skipping_the_build(self):
        disk = SimpleNamespace(free=cache.RESERVE + cache.BUDGET - 1)
        command = ["cargo", "test", "--locked", "--no-run"]
        with patch("shutil.disk_usage", return_value=disk), patch("subprocess.run") as run, patch("builtins.print"):
            cache.compile_with_cache(command, Path("/build"))
        run.assert_called_once()
        self.assertEqual(run.call_args.args[0], command)
        self.assertEqual(run.call_args.kwargs["env"]["RUSTC_WRAPPER"], "")
        self.assertTrue(run.call_args.kwargs["check"])

    @unittest.skipUnless(os.name == "posix", "Linux build wrapper")
    def test_incremental_compiles_use_cargos_original_directory_and_arguments(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            wrapper = cache.compiler_wrapper(root)
            rustc, kache = root / "my rustc", root / "kache"
            for tool in (rustc, kache):
                tool.write_text('#!/bin/sh\nprintf "%s\\n" "$0" "$@"\n')
                tool.chmod(0o700)

            def invoked(args):
                return subprocess.check_output([wrapper, *args], env={"PATH": tmp}, text=True).splitlines()

            args = [str(rustc), "--crate-name", "example", "with spaces/lib.rs"]
            self.assertEqual(invoked(args), [str(kache), *args])
            for flags in (["-C", "incremental=target dir"], ["-Cincremental=target dir"],
                          ["--codegen", "incremental=target dir"], ["--codegen=incremental=target dir"]):
                self.assertEqual(invoked(args + flags), args + flags)
            self.assertEqual((root / "incremental-count").stat().st_size, 4)

    def test_cargo_failure_stops_the_daemon_and_still_fails_the_build(self):
        command = ["cargo", "build", "--release"]
        disk = SimpleNamespace(free=cache.RESERVE + cache.BUDGET)
        failure = subprocess.CalledProcessError(101, command)
        with patch("shutil.disk_usage", return_value=disk), patch("subprocess.run") as run, patch("builtins.print"):
            run.side_effect = [None, failure, None]
            with self.assertRaises(subprocess.CalledProcessError) as caught:
                cache.compile_with_cache(command, Path("/build"))
        self.assertIs(caught.exception, failure)
        self.assertEqual([call.args[0] for call in run.call_args_list],
                         [["kache", "daemon", "start"], command, ["kache", "daemon", "stop"]])
        for call in run.call_args_list:
            self.assertEqual(call.kwargs["env"]["KACHE_CLEAN_INCREMENTAL"], "0")
        self.assertFalse(Path(run.call_args.kwargs["env"]["KACHE_RUNTIME_DIR"]).exists())
