"""npm audit + OSV's RustSec/GHSA data for every locked Rust package (Python 3.11+)."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import tomllib
from urllib.request import Request, urlopen
from urllib.parse import quote


GLIB_PATH = "vendor/glib-0.18.5"
GLIB_TREE = "2f7ef2019fd0cb8cb2b95f3a3a4d08b63c4ea546362eae332643a6a6de0e67bf"
GLIB_FIXED = {"RUSTSEC-2024-0429", "GHSA-wrw7-89jp-8q8g"}
GRAFLY_PREPARE = "scripts/prepare-grafly.ps1"
GRAFLY_RAW = "https://raw.githubusercontent.com/chan12392/grafly/{revision}/{name}"
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"
LOCAL = {"o-cli", "o-core", "o-guard", "project-o", "glib-variant-regression"}
LOCKS = ("Cargo.lock", "tests/glib-variant/Cargo.lock")


class NpmAuditFailure(ValueError):
    """Raised when npm audit succeeds structurally but reports blocking vulnerabilities."""

    def __init__(self, message, *, label, count, blocking):
        super().__init__(message)
        self.label = label
        self.count = count
        self.blocking = blocking


def read_toml(path):
    return tomllib.loads(path.read_text(encoding="utf-8"))


def verify_glib(root):
    """A version-based advisory may be marked backported only after this succeeds."""
    if read_toml(root / "Cargo.toml").get("patch", {}).get("crates-io", {}).get("glib") != {"path": GLIB_PATH}:
        raise ValueError("Cargo.toml must resolve glib to the reviewed local patch")
    fixture = read_toml(root / "tests/glib-variant/Cargo.toml")
    if fixture["dependencies"]["glib"] != {"path": "../../" + GLIB_PATH}:
        raise ValueError("the Linux regression must use the same glib source")
    entries = []
    source = root / GLIB_PATH
    if source.is_symlink() or not source.is_dir():
        raise ValueError("missing or linked glib source")
    for path in sorted(source.rglob("*"), key=lambda p: p.relative_to(source).as_posix()):
        if path.is_symlink():
            raise ValueError(f"linked glib source: {path}")
        if path.is_file():
            digest = hashlib.sha256(path.read_bytes()).hexdigest()
            entries.append(f"{path.relative_to(source).as_posix()}\0{digest}\n")
    if hashlib.sha256("".join(entries).encode()).hexdigest() != GLIB_TREE:
        raise ValueError("glib source differs from the reviewed archive + upstream two-line patch")


def locked_packages_by_lock(root):
    by_lock = {}
    for name in LOCKS:
        lock = read_toml(root / name)
        if lock.get("version") != 4 or not lock.get("package"):
            raise ValueError(f"unsupported or empty lockfile: {name}")
        glib = [p for p in lock["package"] if p["name"] == "glib"]
        if len(glib) != 1 or glib[0]["version"] != "0.18.5" or "source" in glib[0]:
            raise ValueError(f"{name}: glib must be the local 0.18.5 backport")
        packages = set()
        for package in lock["package"]:
            source = package.get("source")
            if source == REGISTRY or (package["name"] == "glib" and source is None):
                packages.add((package["name"], package["version"]))
            elif source is not None or package["name"] not in LOCAL:
                raise ValueError(f"unreviewed dependency source: {package['name']} ({source})")
        by_lock[name] = packages
    return by_lock


def locked_packages(root):
    return sorted(set().union(*locked_packages_by_lock(root).values()))


def base_locked_packages_by_lock(base_root):
    by_lock = {}
    for name in LOCKS:
        path = base_root / name
        if not path.is_file():
            by_lock[name] = set()
            continue
        lock = read_toml(path)
        if lock.get("version") != 4 or not lock.get("package"):
            raise ValueError(f"unsupported or empty base lockfile: {name}")
        packages = set()
        for package in lock["package"]:
            source = package.get("source")
            if source == REGISTRY or (package["name"] == "glib" and source is None):
                packages.add((package["name"], package["version"]))
        by_lock[name] = packages
    return by_lock


def verify_resolution(root, run=subprocess.run):
    result = run(["cargo", "metadata", "--locked", "--format-version", "1"], cwd=root,
                 capture_output=True, text=True, timeout=120,
                 creationflags=subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0)
    if result.returncode != 0:
        raise ValueError("cargo metadata --locked failed: lockfile/manifest resolution must succeed")
    glib = [p for p in json.loads(result.stdout)["packages"] if p["name"] == "glib"]
    if len(glib) != 1 or glib[0]["version"] != "0.18.5" or glib[0]["source"] is not None \
            or Path(glib[0]["manifest_path"]).resolve() != (root / GLIB_PATH / "Cargo.toml").resolve():
        raise ValueError("Cargo resolved glib to a different source/version")


def request_json(url, body=None):
    request = Request(url, data=None if body is None else json.dumps(body).encode(),
                      headers={"Content-Type": "application/json", "User-Agent": "project_O dependency check"})
    with urlopen(request, timeout=60) as response:
        return json.load(response)


def request_text(url):
    request = Request(url, headers={"User-Agent": "project_O dependency check"})
    with urlopen(request, timeout=60) as response:
        return response.read().decode("utf-8")


def grafly_revision(prepare_script):
    match = re.search(r"^\$revision\s*=\s*'([0-9a-f]{40})'\s*$", Path(prepare_script).read_text(encoding="utf-8"), re.MULTILINE)
    if not match:
        raise ValueError("prepare-grafly.ps1 must pin a 40-character Grafly commit SHA")
    return match.group(1)


def query_osv(packages, request=request_json):
    findings = set()
    for start in range(0, len(packages), 500):
        pending = [(p, {}) for p in packages[start:start + 500]]
        seen = set()
        while pending:
            queries = [{"package": {"ecosystem": "crates.io", "name": p[0]}, "version": p[1], **page}
                       for p, page in pending]
            answer = request("https://api.osv.dev/v1/querybatch", {"queries": queries})
            results = answer.get("results")
            if not isinstance(results, list) or len(results) != len(pending):
                raise ValueError("OSV returned an incomplete batch")
            following = []
            for (package, _), result in zip(pending, results):
                if not isinstance(result, dict) or not isinstance(result.get("vulns", []), list):
                    raise ValueError("OSV returned a malformed package result")
                for vuln in result.get("vulns", []):
                    if not isinstance(vuln, dict) or not isinstance(vuln.get("id"), str) or not vuln["id"]:
                        raise ValueError("OSV returned a malformed advisory")
                    findings.add((*package, vuln["id"]))
                token = result.get("next_page_token", "")
                if not isinstance(token, str) or (token and (package, token) in seen):
                    raise ValueError("OSV returned an invalid/repeated page token")
                if token:
                    seen.add((package, token))
                    following.append((package, {"page_token": token}))
            pending = following
    return sorted(findings)


def classify(finding, request=request_json):
    name, version, advisory = finding
    if (name, version) == ("glib", "0.18.5") and advisory in GLIB_FIXED:
        return "BACKPORTED"
    # RustSec distinguishes lack of maintenance from a vulnerability. Unsound advisories fail.
    if advisory.startswith("RUSTSEC-"):
        record = request(f"https://api.osv.dev/v1/vulns/{quote(advisory, safe='')}")
        if record.get("id") != advisory or not isinstance(record.get("affected"), list):
            raise ValueError("OSV returned a malformed advisory record")
        affected = [a for a in record["affected"] if a.get("package", {}).get("name") == name
                    and a["package"].get("ecosystem") == "crates.io"]
        if affected and all(a.get("database_specific", {}).get("informational") == "unmaintained" for a in affected):
            return "UNMAINTAINED"
    return "VULNERABLE"


# A development-only advisory that has no compatible fix is printed and does not fail the check.
# The app's build tooling pulls in picomatch 4.0.7 (GHSA-fc5q-39xc-vjpf, ReDoS through
# single-branch repeated extglobs) through vite, tinyglobby and fdir. Every published picomatch
# release is affected and npm's only suggestion is a semver-major downgrade of vite, so failing
# on it would keep every PR red (ADR-0050, decision 4). Anything reachable from production code,
# or fixable within the declared ranges, still fails.
def dev_only_entry(locked, item):
    """True when npm reports this entry only through packages that are dev-only in the lockfile."""
    nodes = item.get("nodes")
    if not isinstance(nodes, list) or not nodes:
        return False
    return all(isinstance(locked.get(node), dict) and locked[node].get("dev") is True for node in nodes)


def no_compatible_fix(item):
    """True when npm offers no fix, or only a semver-major one (a downgrade of its parents)."""
    fix = item.get("fixAvailable")
    return fix is False or (isinstance(fix, dict) and fix.get("isSemVerMajor") is True)


def npm_finding_units(name, item, locked):
    """One (package, advisory, node, locked version, role) unit per advisory and installed copy.

    The base comparison works on these units rather than on a whole audit entry, so a PR that
    removes one of two advisories (or one of two copies) still matches the base for the rest.
    The role is "dev" for a copy the lockfile marks development-only and "prod" otherwise, so a
    dev-only copy on the base does not cover the same copy turned into a production dependency.
    """
    via_keys = set()
    for via in item.get("via") or []:
        if isinstance(via, dict):
            via_keys.add(str(via.get("url") or via.get("source") or via.get("title") or via.get("name") or ""))
        else:
            via_keys.add(f"via:{via}")
    node_versions = set()
    for node in item.get("nodes") or []:
        entry = locked.get(node) if isinstance(locked, dict) else None
        version = entry.get("version") if isinstance(entry, dict) else None
        role = "dev" if isinstance(entry, dict) and entry.get("dev") is True else "prod"
        node_versions.add((str(node), str(version or ""), role))
    return frozenset((name, via, node, version, role)
                     for via in (via_keys or {""})
                     for node, version, role in (node_versions or {("", "", "prod")}))


def npm_audit(folder, run=subprocess.run, fetch=request_text, lock_only=False, quiet=False, units_out=None):
    folder = Path(folder)
    command = ["cmd.exe", "/d", "/c", "npm.cmd"] if os.name == "nt" else ["npm"]
    bundled = folder.is_file()
    label = "bundled-grafly" if bundled else folder.name
    if bundled:
        revision = grafly_revision(folder)
        locked = {}
        with tempfile.TemporaryDirectory(prefix="project-o-grafly-audit-") as directory:
            stage = Path(directory)
            for name in ("package.json", "package-lock.json"):
                text = fetch(GRAFLY_RAW.format(revision=revision, name=name))
                parsed = json.loads(text)
                if not isinstance(parsed, dict) or (name == "package-lock.json" and not isinstance(parsed.get("packages"), dict)):
                    raise ValueError(f"invalid bundled-grafly {name}")
                if name == "package-lock.json":
                    locked = parsed.get("packages") or {}
                (stage / name).write_text(text, encoding="utf-8")
            result = run(command + ["audit", "--json", "--package-lock-only", "--omit=dev", "--omit=optional",
                                    "--ignore-scripts", "--audit-level=low"], cwd=stage,
                         capture_output=True, text=True, timeout=120,
                         creationflags=subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0)
    else:
        # npm prefers npm-shrinkwrap.json, but the dev/prod roles and the base comparison read
        # package-lock.json, so the two could disagree.
        if (folder / "npm-shrinkwrap.json").exists():
            raise ValueError(f"npm-shrinkwrap.json is not accepted in {label}; use package-lock.json")
        audit_args = ["audit", "--json", "--ignore-scripts", "--audit-level=low",
                      "--include=dev", "--include=optional", "--include=peer"]
        if lock_only:
            audit_args.append("--package-lock-only")
        result = run(command + audit_args, cwd=folder,
                     capture_output=True, text=True, timeout=120,
                     creationflags=subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0)
        lock = folder / "package-lock.json"
        locked = (json.loads(lock.read_text(encoding="utf-8")).get("packages") or {}) if lock.is_file() else {}
    report = json.loads(result.stdout)
    if not isinstance(report, dict) or "error" in report:
        raise ValueError(f"npm audit failed in {label}: exit={result.returncode}, error in report")
    count = (report.get("metadata") or {}).get("vulnerabilities", {}).get("total")
    vulnerabilities = report.get("vulnerabilities") or {}
    if type(count) is not int or not isinstance(vulnerabilities, dict):
        raise ValueError(f"npm audit failed in {label}: exit={result.returncode}, vulnerabilities={count}")
    if count and not vulnerabilities:
        raise ValueError(f"npm audit failed in {label}: {count} vulnerabilities without details")
    warnings, blocking = [], []
    for name, item in sorted(vulnerabilities.items()):
        if not isinstance(item, dict):
            raise ValueError(f"npm audit failed in {label}: malformed entry for {name}")
        advisories = [via["url"] for via in item.get("via") or [] if isinstance(via, dict) and via.get("url")]
        units = npm_finding_units(name, item, locked)
        if units_out is not None:
            units_out.update(units)
        if not bundled and no_compatible_fix(item) and dev_only_entry(locked, item):
            warnings.append(name)
            if not quiet:
                print(f"DEV-ONLY, NO FIX: {name} ({item.get('severity')})" + (f" {' '.join(advisories)}" if advisories else ""))
        else:
            blocking.append({
                "units": units,
                "label": f"{name} ({item.get('severity')})",
                "name": name,
                "severity": item.get("severity"),
                "advisories": advisories,
            })
    if blocking:
        labels = ", ".join(entry["label"] for entry in blocking)
        raise NpmAuditFailure(
            f"npm audit failed in {label}: vulnerabilities={count}: {labels}",
            label=label,
            count=count,
            blocking=blocking,
        )
    if result.returncode != 0 and not warnings:
        raise ValueError(f"npm audit failed in {label}: exit={result.returncode}, vulnerabilities={count}")
    return warnings


def classify_npm_blocking(head_target, base_target, blocking, run=subprocess.run, fetch=request_text):
    head_target = Path(head_target)
    base_target = Path(base_target)
    if not base_target.exists():
        return [], list(blocking)
    if head_target.is_file():
        if not base_target.is_file():
            return [], list(blocking)
        if grafly_revision(head_target) == grafly_revision(base_target):
            return list(blocking), []
    else:
        head_lock = head_target / "package-lock.json"
        base_lock = base_target / "package-lock.json"
        if not base_lock.is_file():
            return [], list(blocking)
        if head_lock.is_file() and head_lock.read_bytes() == base_lock.read_bytes():
            return list(blocking), []
    # Every advisory unit the base has counts, including the dev-only ones it only warned about:
    # a fix becoming available upstream is not something the PR brought in.
    base_units = set()
    try:
        npm_audit(base_target, run=run, fetch=fetch, lock_only=True, quiet=True, units_out=base_units)
    except NpmAuditFailure:
        pass
    # A production copy on the base also covers the same copy becoming dev-only; the reverse
    # (dev on the base, production in the PR) is a new exposure.
    base_units |= {(*unit[:4], "dev") for unit in base_units if unit[4] == "prod"}
    base_items = [entry for entry in blocking if entry["units"] <= base_units]
    new_items = [entry for entry in blocking if not entry["units"] <= base_units]
    return base_items, new_items


def emit_base_warning(message):
    print(f"PRE-EXISTING ON BASE: {message}")
    if os.environ.get("GITHUB_ACTIONS") == "true":
        print(f"::warning::PRE-EXISTING ON BASE: {message}")


def main(root, base=None, allow_base_advisories=False):
    root = Path(root)
    base = Path(base) if base is not None else None
    if allow_base_advisories and base is None:
        print("FAIL: --allow-base-advisories requires --base", file=sys.stderr)
        return 1
    # The first line of every run names the mode, so a CI log shows whether the base comparison
    # actually ran (a checker that ignored its options would not print it).
    if base is None:
        print("MODE: full strict (no base comparison)")
    elif allow_base_advisories:
        print(f"MODE: base comparison, pre-existing advisories warn (base={base})")
    else:
        print(f"MODE: base comparison, strict (base={base})")
    errors = []
    new_advisories = []
    base_advisories = []
    npm_targets = (
        (root, base, False),
        (root / "app", base / "app" if base is not None else None, False),
        (root / GRAFLY_PREPARE, base / GRAFLY_PREPARE if base is not None else None, True),
    )
    for head_target, base_target, bundled in npm_targets:
        try:
            warnings = npm_audit(head_target)
            if bundled:
                print("PASS npm audit: bundled-grafly (runtime lockfile)")
            else:
                note = f"; {len(warnings)} dev-only advisories with no fix, see above" if warnings else ""
                print(f"PASS npm audit: {head_target.name} (production + development{note})")
        except NpmAuditFailure as failure:
            if base is None:
                new_advisories.append(str(failure))
            else:
                try:
                    base_items, new_items = classify_npm_blocking(head_target, base_target, failure.blocking)
                except Exception as error:
                    errors.append(f"{failure.label} base comparison failed: {error}")
                else:
                    for entry in base_items:
                        detail = f"npm ({failure.label}): {entry['label']}" + (f" {' '.join(entry['advisories'])}" if entry["advisories"] else "")
                        emit_base_warning(detail)
                        base_advisories.append(detail)
                    for entry in new_items:
                        detail = f"npm ({failure.label}): {entry['label']}" + (f" {' '.join(entry['advisories'])}" if entry["advisories"] else "")
                        print(f"NEW IN PR: {detail}")
                        new_advisories.append(detail)
        except Exception as error:
            errors.append(str(error))
    try:
        verify_glib(root)
        verify_resolution(root)
        head_by_lock = locked_packages_by_lock(root)
        packages = sorted(set().union(*head_by_lock.values()))
        findings = query_osv(packages)
        base_by_lock = None
        for finding in findings:
            status = classify(finding)
            name, version, advisory = finding
            print(f"{status}: {name}@{version} {advisory}")
            if status == "VULNERABLE":
                detail = f"{name}@{version}: {advisory}"
                if base is None:
                    new_advisories.append(detail)
                else:
                    if base_by_lock is None:
                        base_by_lock = base_locked_packages_by_lock(base)
                    affected_locks = [lock_name for lock_name, lock_pkgs in head_by_lock.items() if (name, version) in lock_pkgs]
                    if affected_locks and all((name, version) in base_by_lock.get(lock_name, set()) for lock_name in affected_locks):
                        emit_base_warning(detail)
                        base_advisories.append(detail)
                    else:
                        print(f"NEW IN PR: {detail}")
                        new_advisories.append(detail)
        print(f"Rust scan: {len(packages)} locked upstream package versions, all target platforms; glib source hash verified")
    except Exception as error:
        errors.append(str(error))
    for error in errors:
        print(f"FAIL: {error}", file=sys.stderr)
    for item in new_advisories:
        print(f"FAIL: {item}", file=sys.stderr)
    if base_advisories:
        if allow_base_advisories:
            print(f"WARN: {len(base_advisories)} pre-existing base advisory(ies) present; not blocking integration check (strict check still fails)")
        else:
            for item in base_advisories:
                print(f"FAIL: PRE-EXISTING ON BASE: {item}", file=sys.stderr)
    failing = bool(errors or new_advisories or (base_advisories and not allow_base_advisories))
    return 1 if failing else 0


def parse_args(argv):
    parser = argparse.ArgumentParser(description="Check npm and locked Rust dependencies for advisories.")
    parser.add_argument("root", nargs="?", default=None, help="Repository root (default: parent of scripts/).")
    parser.add_argument("--base", default=None, help="Directory holding base branch lockfiles for pre-existing vs PR-new comparison.")
    parser.add_argument("--allow-base-advisories", action="store_true",
                        help="Warn instead of failing on advisories already present in --base (never exempts new advisories or integrity errors).")
    return parser.parse_args(argv)


if __name__ == "__main__":
    args = parse_args(sys.argv[1:])
    target_root = Path(args.root).resolve() if args.root else Path(__file__).resolve().parent.parent
    target_base = Path(args.base).resolve() if args.base else None
    sys.exit(main(target_root, base=target_base, allow_base_advisories=args.allow_base_advisories))
