import importlib.util
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
import json
from pathlib import Path
import shutil
from subprocess import CompletedProcess
import tempfile
import unittest
from unittest.mock import patch


ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location("dependencies", ROOT / "scripts/check-dependencies.py")
CHECK = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECK)


class DependencyCheck(unittest.TestCase):
    def test_checked_in_patch_and_both_locks(self):
        CHECK.verify_glib(ROOT)
        packages = CHECK.locked_packages(ROOT)
        self.assertIn(("glib", "0.18.5"), packages)
        self.assertIn(("gtk", "0.18.2"), packages)
        self.assertEqual(len(packages), len(set(packages)))

    def test_source_tampering_including_extra_files_is_rejected(self):
        with tempfile.TemporaryDirectory(prefix="project-o-dependencies-") as directory:
            root = Path(directory)
            shutil.copytree(ROOT / CHECK.GLIB_PATH, root / CHECK.GLIB_PATH)
            shutil.copy(ROOT / "Cargo.toml", root / "Cargo.toml")
            (root / "tests/glib-variant").mkdir(parents=True)
            shutil.copy(ROOT / "tests/glib-variant/Cargo.toml", root / "tests/glib-variant/Cargo.toml")
            source = root / CHECK.GLIB_PATH / "src/variant_iter.rs"
            original = source.read_bytes()
            source.write_bytes(original.replace(b"&mut p,", b"&p,"))
            with self.assertRaisesRegex(ValueError, "differs"):
                CHECK.verify_glib(root)
            source.write_bytes(original)
            (root / CHECK.GLIB_PATH / "build.rs").write_text("fn main() {}")
            with self.assertRaisesRegex(ValueError, "differs"):
                CHECK.verify_glib(root)

    def test_original_registry_glib_does_not_receive_a_backport_exemption(self):
        original = CHECK.read_toml(ROOT / "Cargo.lock")
        next(p for p in original["package"] if p["name"] == "glib")["source"] = CHECK.REGISTRY
        with patch.object(CHECK, "read_toml", return_value=original):
            with self.assertRaisesRegex(ValueError, "local 0.18.5"):
                CHECK.locked_packages(ROOT)

    def test_cargo_must_resolve_the_reviewed_source_with_a_current_lockfile(self):
        package = {"name": "glib", "version": "0.18.5", "source": None,
                   "manifest_path": str(ROOT / CHECK.GLIB_PATH / "Cargo.toml")}
        def result(code=0, **change):
            return lambda *args, **kwargs: CompletedProcess([], code, json.dumps({"packages": [{**package, **change}]}), "")
        CHECK.verify_resolution(ROOT, result())
        for run in (result(1), result(source=CHECK.REGISTRY), result(manifest_path="another/Cargo.toml")):
            with self.assertRaises(ValueError):
                CHECK.verify_resolution(ROOT, run)

    def test_batch_order_and_pagination_preserve_the_affected_version(self):
        calls = []
        def request(url, body):
            calls.append(body["queries"])
            if len(calls) == 1:
                return {"results": [{"vulns": [{"id": "FIRST"}], "next_page_token": "next"}, {}]}
            self.assertEqual(body["queries"][0]["page_token"], "next")
            self.assertEqual(body["queries"][0]["package"]["name"], "crate-a")
            return {"results": [{"vulns": [{"id": "LAST"}]}]}
        self.assertEqual(CHECK.query_osv([("crate-a", "1.2.3"), ("crate-b", "2.0.0")], request),
                         [("crate-a", "1.2.3", "FIRST"), ("crate-a", "1.2.3", "LAST")])

    def test_empty_malformed_or_repeating_results_never_pass(self):
        for result in ({}, {"results": []}, {"results": [{"vulns": None}]},
                       {"results": [{"vulns": [{"id": None}]}]},
                       {"results": [{"next_page_token": "again"}]}):
            with self.subTest(result=result), self.assertRaises(ValueError):
                CHECK.query_osv([("glib", "0.18.5")], lambda *args: result)

    def test_only_the_exact_reviewed_backport_is_classified_fixed(self):
        self.assertEqual(CHECK.classify(("glib", "0.18.5", "GHSA-wrw7-89jp-8q8g")), "BACKPORTED")
        self.assertEqual(CHECK.classify(("glib", "0.18.4", "GHSA-wrw7-89jp-8q8g")), "VULNERABLE")
        self.assertEqual(CHECK.classify(("glib", "0.18.5", "GHSA-new-advisory")), "VULNERABLE")
        self.assertEqual(CHECK.classify(("another", "0.18.5", "GHSA-wrw7-89jp-8q8g")), "VULNERABLE")

    def test_unmaintained_is_visible_but_unsound_is_a_failure(self):
        def record(kind):
            return {"id": "RUSTSEC-example", "affected": [{"package": {"name": "example", "ecosystem": "crates.io"},
                                                           "database_specific": {"informational": kind}}]}
        finding = ("example", "1.0.0", "RUSTSEC-example")
        self.assertEqual(CHECK.classify(finding, lambda *args: record("unmaintained")), "UNMAINTAINED")
        self.assertEqual(CHECK.classify(finding, lambda *args: record("unsound")), "VULNERABLE")

    def test_npm_error_or_nonzero_exit_never_looks_clean(self):
        clean = {"metadata": {"vulnerabilities": {"total": 0}}}
        CHECK.npm_audit(ROOT, lambda *args, **kwargs: CompletedProcess([], 0, json.dumps(clean), ""))
        for code, report in ((1, clean), (0, {}), (0, {**clean, "error": {"code": "NETWORK"}}),
                             (0, {"metadata": {"vulnerabilities": {"total": 1}}})):
            with self.subTest(code=code, report=report), self.assertRaises(ValueError):
                CHECK.npm_audit(ROOT, lambda *args, **kwargs: CompletedProcess([], code, json.dumps(report), ""))

    def test_npm_shrinkwrap_is_refused_before_audit(self):
        with tempfile.TemporaryDirectory(prefix="project-o-shrinkwrap-") as directory:
            folder = Path(directory)
            (folder / "package-lock.json").write_text('{"packages": {}}', encoding="utf-8")
            (folder / "npm-shrinkwrap.json").write_text('{"packages": {}}', encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "npm-shrinkwrap.json"):
                CHECK.npm_audit(folder, run=lambda *args, **kwargs: self.fail("npm audit must not run"))

    def test_dev_only_advisory_without_a_fix_is_reported_but_does_not_fail(self):
        picomatch = {"name": "picomatch", "severity": "high", "isDirect": False,
                     "via": [{"source": 1, "name": "picomatch",
                              "url": "https://github.com/advisories/GHSA-fc5q-39xc-vjpf"}],
                     "effects": ["vite"], "range": "<=4.0.7", "nodes": ["node_modules/picomatch"],
                     "fixAvailable": False}
        vite = {"name": "vite", "severity": "high", "isDirect": False, "via": ["picomatch"],
                "effects": [], "range": "8.3.5", "nodes": ["node_modules/vite"],
                "fixAvailable": {"name": "vite", "version": "6.2.7", "isSemVerMajor": True}}
        metadata = {"metadata": {"vulnerabilities": {"total": 2, "high": 2}}}
        lock = {"packages": {"node_modules/picomatch": {"version": "4.0.7", "dev": True},
                             "node_modules/vite": {"version": "8.3.5", "dev": True}}}
        with tempfile.TemporaryDirectory(prefix="project-o-dependencies-") as directory:
            folder = Path(directory)
            (folder / "package-lock.json").write_text(json.dumps(lock))

            def audit(payload):
                return lambda *args, **kwargs: CompletedProcess([], 1, json.dumps(payload), "")

            output = StringIO()
            with redirect_stdout(output):
                self.assertEqual(CHECK.npm_audit(folder, audit({"vulnerabilities": {"picomatch": picomatch, "vite": vite}, **metadata})),
                                 ["picomatch", "vite"])
            self.assertIn("DEV-ONLY, NO FIX: picomatch (high) https://github.com/advisories/GHSA-fc5q-39xc-vjpf",
                          output.getvalue())
            # A fix inside the declared ranges, or a package outside the lockfile, still fails.
            for payload in ({"vulnerabilities": {"picomatch": {**picomatch, "fixAvailable": {"name": "picomatch", "version": "4.0.8"}}}, **metadata},
                            {"vulnerabilities": {"picomatch": {**picomatch, "nodes": ["node_modules/vite/node_modules/picomatch"]}}, **metadata}):
                with self.subTest(payload=payload), self.assertRaises(ValueError):
                    CHECK.npm_audit(folder, audit(payload))

    def test_transport_failure_and_new_vulnerability_fail_the_command(self):
        output = StringIO()
        with redirect_stdout(output), redirect_stderr(output), patch.object(CHECK, "npm_audit"), patch.object(CHECK, "verify_resolution"), \
                patch.object(CHECK, "query_osv", side_effect=OSError("offline")):
            self.assertEqual(CHECK.main(ROOT), 1)
        self.assertIn("FAIL: offline", output.getvalue())
        with redirect_stdout(output), redirect_stderr(output), patch.object(CHECK, "npm_audit"), patch.object(CHECK, "verify_resolution"), \
                patch.object(CHECK, "query_osv", return_value=[("glib", "0.18.5", "GHSA-new")]):
            self.assertEqual(CHECK.main(ROOT), 1)
        self.assertIn("FAIL: glib@0.18.5: GHSA-new", output.getvalue())

    def test_bundled_grafly_lockfile_is_audited_without_dev_exemptions(self):
        revision = CHECK.grafly_revision(ROOT / CHECK.GRAFLY_PREPARE)
        self.assertRegex(revision, r"^[0-9a-f]{40}$")
        with tempfile.TemporaryDirectory(prefix="project-o-dependencies-") as directory:
            unpinned = Path(directory) / "prepare-grafly.ps1"
            unpinned.write_text("$revision = 'main'\n", encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "40-character"):
                CHECK.grafly_revision(unpinned)

        files = {
            f"https://raw.githubusercontent.com/chan12392/grafly/{revision}/package.json": json.dumps({"name": "grafly", "version": "0.1.0"}),
            f"https://raw.githubusercontent.com/chan12392/grafly/{revision}/package-lock.json": json.dumps({
                "lockfileVersion": 3,
                "packages": {"": {}, "node_modules/runtime-pkg": {"version": "1.0.0", "dev": True}},
            }),
        }
        calls = []

        def run_clean(cmd, **kwargs):
            calls.append(cmd)
            return CompletedProcess(cmd, 0, json.dumps({"metadata": {"vulnerabilities": {"total": 0}}}), "")

        self.assertEqual(CHECK.npm_audit(ROOT / CHECK.GRAFLY_PREPARE, run_clean, files.__getitem__), [])
        self.assertIn("--package-lock-only", calls[0])
        self.assertIn("--omit=dev", calls[0])
        self.assertIn("--omit=optional", calls[0])

        # Bundled Grafly ships runtime packages to users: even a no-fix entry marked dev in lockfile must fail.
        vuln_report = {
            "vulnerabilities": {"runtime-pkg": {"name": "runtime-pkg", "severity": "moderate", "nodes": ["node_modules/runtime-pkg"], "fixAvailable": False}},
            "metadata": {"vulnerabilities": {"total": 1}},
        }
        with self.assertRaisesRegex(ValueError, "bundled-grafly"):
            CHECK.npm_audit(
                ROOT / CHECK.GRAFLY_PREPARE,
                lambda cmd, **kwargs: CompletedProcess(cmd, 1, json.dumps(vuln_report), ""),
                files.__getitem__,
            )

    def test_base_comparison_distinguishes_preexisting_and_new_rust_advisories(self):
        with tempfile.TemporaryDirectory(prefix="project-o-base-rust-") as directory:
            base = Path(directory)
            (base / "tests/glib-variant").mkdir(parents=True)
            shutil.copy(ROOT / "Cargo.lock", base / "Cargo.lock")
            shutil.copy(ROOT / "tests/glib-variant/Cargo.lock", base / "tests/glib-variant/Cargo.lock")

            head_locks = CHECK.locked_packages_by_lock(ROOT)
            root_only = sorted(head_locks["Cargo.lock"] - head_locks["tests/glib-variant/Cargo.lock"])[0]
            finding_base = (*root_only, "GHSA-test-base")
            finding_new = ("brand-new-crate", "0.1.0", "GHSA-test-new")

            # Strict mode with --base labels pre-existing advisories and still fails.
            out_strict = StringIO()
            with redirect_stdout(out_strict), redirect_stderr(out_strict), \
                    patch.object(CHECK, "npm_audit", return_value=[]), \
                    patch.object(CHECK, "verify_resolution"), \
                    patch.object(CHECK, "query_osv", return_value=[finding_base]):
                self.assertEqual(CHECK.main(ROOT, base=base, allow_base_advisories=False), 1)
            self.assertIn(f"PRE-EXISTING ON BASE: {root_only[0]}@{root_only[1]}: GHSA-test-base", out_strict.getvalue())
            self.assertIn(f"FAIL: PRE-EXISTING ON BASE: {root_only[0]}@{root_only[1]}: GHSA-test-base", out_strict.getvalue())

            # Integration mode (--allow-base-advisories) passes when only base advisories exist.
            out_allow = StringIO()
            with redirect_stdout(out_allow), redirect_stderr(out_allow), \
                    patch.object(CHECK, "npm_audit", return_value=[]), \
                    patch.object(CHECK, "verify_resolution"), \
                    patch.object(CHECK, "query_osv", return_value=[finding_base]):
                self.assertEqual(CHECK.main(ROOT, base=base, allow_base_advisories=True), 0)
            self.assertIn("WARN: 1 pre-existing base advisory(ies) present", out_allow.getvalue())

            # Integration mode still fails when PR introduces a new advisory.
            extended = {k: set(v) for k, v in head_locks.items()}
            extended["Cargo.lock"].add(("brand-new-crate", "0.1.0"))
            out_new = StringIO()
            with redirect_stdout(out_new), redirect_stderr(out_new), \
                    patch.object(CHECK, "npm_audit", return_value=[]), \
                    patch.object(CHECK, "verify_resolution"), \
                    patch.object(CHECK, "locked_packages_by_lock", return_value=extended), \
                    patch.object(CHECK, "query_osv", return_value=[finding_base, finding_new]):
                self.assertEqual(CHECK.main(ROOT, base=base, allow_base_advisories=True), 1)
            self.assertIn("NEW IN PR: brand-new-crate@0.1.0: GHSA-test-new", out_new.getvalue())
            self.assertIn("FAIL: brand-new-crate@0.1.0: GHSA-test-new", out_new.getvalue())

            # Integrity / transport errors are never exempted even with --allow-base-advisories.
            out_err = StringIO()
            with redirect_stdout(out_err), redirect_stderr(out_err), \
                    patch.object(CHECK, "npm_audit", return_value=[]), \
                    patch.object(CHECK, "verify_glib", side_effect=ValueError("glib source differs")):
                self.assertEqual(CHECK.main(ROOT, base=base, allow_base_advisories=True), 1)
            self.assertIn("FAIL: glib source differs", out_err.getvalue())

    def test_base_comparison_treats_a_crate_moved_between_lockfiles_as_new(self):
        # Fixed synthetic locks: the real ones have no fixture-only crate, which once made this
        # assertion skip silently.
        def lock(*packages):
            return "version = 4\n" + "".join(
                f'\n[[package]]\nname = "{name}"\nversion = "{version}"\nsource = "{CHECK.REGISTRY}"\n'
                for name, version in packages)

        shared, moved = ("shared-crate", "1.0.0"), ("fixture-crate", "2.0.0")
        with tempfile.TemporaryDirectory(prefix="project-o-base-moved-") as directory:
            base = Path(directory)
            (base / "tests/glib-variant").mkdir(parents=True)
            (base / "Cargo.lock").write_text(lock(shared), encoding="utf-8")
            (base / "tests/glib-variant/Cargo.lock").write_text(lock(shared, moved), encoding="utf-8")
            head = {"Cargo.lock": {shared, moved}, "tests/glib-variant/Cargo.lock": {shared, moved}}
            self.assertEqual(CHECK.base_locked_packages_by_lock(base),
                             {"Cargo.lock": {shared}, "tests/glib-variant/Cargo.lock": {shared, moved}})

            out = StringIO()
            with redirect_stdout(out), redirect_stderr(out), \
                    patch.object(CHECK, "npm_audit", return_value=[]), \
                    patch.object(CHECK, "verify_glib"), \
                    patch.object(CHECK, "verify_resolution"), \
                    patch.object(CHECK, "locked_packages_by_lock", return_value=head), \
                    patch.object(CHECK, "query_osv", return_value=[(*shared, "GHSA-shared"), (*moved, "GHSA-moved")]):
                self.assertEqual(CHECK.main(ROOT, base=base, allow_base_advisories=True), 1)
            self.assertIn("MODE: base comparison, pre-existing advisories warn", out.getvalue())
            self.assertIn("PRE-EXISTING ON BASE: shared-crate@1.0.0: GHSA-shared", out.getvalue())
            self.assertIn("NEW IN PR: fixture-crate@2.0.0: GHSA-moved", out.getvalue())
            self.assertNotIn("NEW IN PR: shared-crate", out.getvalue())

    def test_npm_base_comparison_works_per_advisory_and_installed_copy(self):
        lock = {"node_modules/x": {"version": "1.0.0"}, "node_modules/y/node_modules/x": {"version": "1.0.0"},
                "node_modules/z": {"version": "3.0.0"}}
        ghsa_a = {"source": 1, "url": "https://github.com/advisories/GHSA-aaaa"}
        ghsa_b = {"source": 2, "url": "https://github.com/advisories/GHSA-bbbb"}
        ghsa_c = {"source": 3, "url": "https://github.com/advisories/GHSA-cccc"}

        dev_lock = {**lock, "node_modules/z": {"version": "3.0.0", "dev": True}}

        def entry(name, via, nodes, locked=dev_lock):
            item = {"name": name, "severity": "high", "via": via, "nodes": nodes, "fixAvailable": True}
            return {"units": CHECK.npm_finding_units(name, item, locked), "label": f"{name} (high)", "name": name,
                    "severity": "high", "advisories": [v["url"] for v in via]}

        base_report = {"metadata": {"vulnerabilities": {"total": 2}}, "vulnerabilities": {
            "x": {"name": "x", "severity": "high", "via": [ghsa_a, ghsa_b], "fixAvailable": True,
                  "nodes": ["node_modules/x", "node_modules/y/node_modules/x"]},
            # A dev-only advisory with no fix: the base only warned about it, and it still counts.
            "z": {"name": "z", "severity": "low", "via": [ghsa_c], "fixAvailable": False, "nodes": ["node_modules/z"]},
        }}
        with tempfile.TemporaryDirectory(prefix="project-o-base-npm-units-") as directory:
            base_dir, head_dir = Path(directory) / "base", Path(directory) / "head"
            base_dir.mkdir()
            head_dir.mkdir()
            (base_dir / "package-lock.json").write_text(json.dumps({"packages": dev_lock}), encoding="utf-8")
            (head_dir / "package-lock.json").write_text(json.dumps({"packages": lock}), encoding="utf-8")
            run = lambda cmd, **kwargs: CompletedProcess(cmd, 1, json.dumps(base_report), "")

            blocking = [
                entry("x", [ghsa_a], ["node_modules/x"]),            # B fixed, one copy gone: still base
                entry("z", [ghsa_c], ["node_modules/z"]),            # base warned only: still base
                entry("x", [ghsa_a, ghsa_c], ["node_modules/x"]),    # a new advisory on x: new
            ]
            base_items, new_items = CHECK.classify_npm_blocking(head_dir, base_dir, blocking, run=run)
            self.assertEqual([i["units"] for i in base_items], [blocking[0]["units"], blocking[1]["units"]])
            self.assertEqual(new_items, [blocking[2]])

            # The base's dev-only z turned into a production dependency is a new exposure, even
            # with the same advisory, copy and version.
            promoted = entry("z", [ghsa_c], ["node_modules/z"], locked=lock)
            base_items, new_items = CHECK.classify_npm_blocking(head_dir, base_dir, [promoted], run=run)
            self.assertEqual(base_items, [])
            self.assertEqual(new_items, [promoted])
            self.assertIn(("z", "https://github.com/advisories/GHSA-cccc", "node_modules/z", "3.0.0", "prod"),
                          promoted["units"])

            # The other way round, a base production copy becoming dev-only, is not new.
            demoted_base = {"packages": {**lock, "node_modules/z": {"version": "3.0.0"}}}
            (base_dir / "package-lock.json").write_text(json.dumps(demoted_base), encoding="utf-8")
            (head_dir / "package-lock.json").write_text(json.dumps({"packages": dev_lock}), encoding="utf-8")
            demoted = entry("z", [ghsa_c], ["node_modules/z"])
            base_items, new_items = CHECK.classify_npm_blocking(head_dir, base_dir, [demoted], run=run)
            self.assertEqual(base_items, [demoted])
            self.assertEqual(new_items, [])
            (base_dir / "package-lock.json").write_text(json.dumps({"packages": dev_lock}), encoding="utf-8")

            # The same advisory on a different locked version is new.
            (head_dir / "package-lock.json").write_text(
                json.dumps({"packages": {**lock, "node_modules/x": {"version": "1.0.1"}}}), encoding="utf-8")
            bumped = {"name": "x", "severity": "high", "via": [ghsa_a], "nodes": ["node_modules/x"], "fixAvailable": True}
            bumped_entry = {"units": CHECK.npm_finding_units("x", bumped, {"node_modules/x": {"version": "1.0.1"}}),
                            "label": "x (high)", "name": "x", "severity": "high", "advisories": []}
            base_items, new_items = CHECK.classify_npm_blocking(head_dir, base_dir, [bumped_entry], run=run)
            self.assertEqual(base_items, [])
            self.assertEqual(new_items, [bumped_entry])

    def test_base_comparison_distinguishes_preexisting_and_new_npm_advisories(self):
        with tempfile.TemporaryDirectory(prefix="project-o-base-npm-") as directory:
            tmp = Path(directory)
            base_dir = tmp / "base"
            head_dir = tmp / "head"
            base_dir.mkdir()
            head_dir.mkdir()

            lock_v1 = json.dumps({"packages": {"node_modules/a": {"version": "1.0.0"}, "node_modules/b": {"version": "1.0.0"}}})
            lock_v2 = json.dumps({"packages": {"node_modules/a": {"version": "1.0.0"}, "node_modules/b": {"version": "2.0.0"}}})
            (base_dir / "package-lock.json").write_text(lock_v1, encoding="utf-8")
            (head_dir / "package-lock.json").write_text(lock_v1, encoding="utf-8")

            vuln_a = {
                "name": "a", "severity": "high",
                "via": [{"source": 1, "url": "https://github.com/advisories/GHSA-aaaa"}],
                "nodes": ["node_modules/a"], "fixAvailable": True,
            }
            vuln_b = {
                "name": "b", "severity": "moderate",
                "via": [{"source": 2, "url": "https://github.com/advisories/GHSA-bbbb"}],
                "nodes": ["node_modules/b"], "fixAvailable": True,
            }
            blocking_a = [{
                "units": CHECK.npm_finding_units("a", vuln_a, json.loads(lock_v1)["packages"]),
                "label": "a (high)", "name": "a", "severity": "high",
                "advisories": ["https://github.com/advisories/GHSA-aaaa"],
            }]

            # Identical lockfile fast-path: no extra npm audit invocation needed.
            base_items, new_items = CHECK.classify_npm_blocking(
                head_dir, base_dir, blocking_a,
                run=lambda *args, **kwargs: self.fail("should not invoke npm audit when lockfiles are identical"),
            )
            self.assertEqual(len(base_items), 1)
            self.assertEqual(new_items, [])

            # Modified lockfile: runs npm audit --package-lock-only on base and splits pre-existing vs new.
            (head_dir / "package-lock.json").write_text(lock_v2, encoding="utf-8")
            blocking_ab = blocking_a + [{
                "units": CHECK.npm_finding_units("b", vuln_b, json.loads(lock_v2)["packages"]),
                "label": "b (moderate)", "name": "b", "severity": "moderate",
                "advisories": ["https://github.com/advisories/GHSA-bbbb"],
            }]
            base_report = {"vulnerabilities": {"a": vuln_a}, "metadata": {"vulnerabilities": {"total": 1}}}
            calls = []

            def run_base(cmd, **kwargs):
                calls.append(cmd)
                return CompletedProcess(cmd, 1, json.dumps(base_report), "")

            base_items, new_items = CHECK.classify_npm_blocking(head_dir, base_dir, blocking_ab, run=run_base)
            self.assertIn("--package-lock-only", calls[0])
            self.assertEqual([i["name"] for i in base_items], ["a"])
            self.assertEqual([i["name"] for i in new_items], ["b"])

    def test_base_comparison_for_bundled_grafly_and_invalid_flag_combination(self):
        with tempfile.TemporaryDirectory(prefix="project-o-base-grafly-") as directory:
            tmp = Path(directory)
            base_script = tmp / "base-prepare.ps1"
            head_script = tmp / "head-prepare.ps1"
            sha1 = "a" * 40
            sha2 = "b" * 40
            base_script.write_text(f"$revision = '{sha1}'\n", encoding="utf-8")
            head_script.write_text(f"$revision = '{sha1}'\n", encoding="utf-8")
            sample = [{"units": frozenset({("pkg", "GHSA-1", "node_modules/pkg", "1.0.0", "prod")}), "label": "pkg (high)", "name": "pkg", "severity": "high", "advisories": []}]

            # Same revision -> pre-existing without refetching.
            base_items, new_items = CHECK.classify_npm_blocking(
                head_script, base_script, sample,
                run=lambda *args, **kwargs: self.fail("should not re-run npm audit for identical grafly revision"),
            )
            self.assertEqual(len(base_items), 1)
            self.assertEqual(new_items, [])

            # Missing base script -> treated as NEW IN PR.
            base_items, new_items = CHECK.classify_npm_blocking(head_script, tmp / "missing.ps1", sample)
            self.assertEqual(base_items, [])
            self.assertEqual(len(new_items), 1)

            # Changed revision where base had no vulnerabilities -> NEW IN PR.
            head_script.write_text(f"$revision = '{sha2}'\n", encoding="utf-8")
            files = {
                f"https://raw.githubusercontent.com/chan12392/grafly/{sha1}/package.json": json.dumps({"name": "grafly"}),
                f"https://raw.githubusercontent.com/chan12392/grafly/{sha1}/package-lock.json": json.dumps({"packages": {}}),
            }
            base_items, new_items = CHECK.classify_npm_blocking(
                head_script, base_script, sample,
                run=lambda cmd, **kwargs: CompletedProcess(cmd, 0, json.dumps({"metadata": {"vulnerabilities": {"total": 0}}}), ""),
                fetch=files.__getitem__,
            )
            self.assertEqual(base_items, [])
            self.assertEqual(len(new_items), 1)

        # --allow-base-advisories without --base is always rejected.
        out = StringIO()
        with redirect_stderr(out):
            self.assertEqual(CHECK.main(ROOT, base=None, allow_base_advisories=True), 1)
        self.assertIn("--allow-base-advisories requires --base", out.getvalue())


if __name__ == "__main__":
    unittest.main()
