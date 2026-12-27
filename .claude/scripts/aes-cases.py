"""Merge independent findings with QA/OCR/verifier records without losing provenance.

aes-cases.py [--item <ID>] --cycle design.json review.json challenge.json [more.json...]
With --item, how many cases each pass proposed is kept for the item's metrics (2.26.0): what the passes are
worth is how many tests exist because of them (QA tags those @adversarial).
"""
import json
import re
import subprocess
import sys
from pathlib import Path


def merge(records):
    out = {}
    for source, cases in records:
        if not isinstance(cases, list):
            raise ValueError("expected a list")
        for case in cases:
            fields = ("criterion", "invariant", "scenario", "oracle", "replay")
            if not isinstance(case, dict) or set(case) != set(fields) or any(
                not isinstance(case.get(k), str) or not case[k].strip() for k in fields
            ):
                raise ValueError("incomplete test evidence")
            key = (case["criterion"].strip(), case["invariant"].strip(), case["scenario"].strip())
            entry = out.setdefault(key, dict(zip(fields, key), evidence=[]))
            proof = dict(source=source, oracle=case["oracle"], replay=case["replay"])
            if proof not in entry["evidence"]:
                entry["evidence"].append(proof)
            entry["disputed"] = len({p["oracle"] for p in entry["evidence"]}) > 1
    return list(out.values())


if __name__ == "__main__":
    paths, item = sys.argv[1:], ""
    if paths[:1] == ["--item"]:
        item, paths = paths[1] if len(paths) > 1 else "", paths[2:]
        if not re.fullmatch(r"[A-Z]+-[0-9]+", item):
            sys.exit("--item <ID>")
    if paths[:1] == ["--cycle"]:
        paths = paths[1:]
        if len(paths) < 3 or len({Path(f).resolve() for f in paths[:3]}) != 3:
            sys.exit("BLOCKED: three distinct pass reports required")
    if not paths:
        sys.exit("expected QA, adversarial or review JSON files")
    records = [(Path(f).name, json.loads(Path(f).read_text())) for f in paths]
    results = merge(records)
    if item:
        common = subprocess.run(["git", "rev-parse", "--path-format=absolute", "--git-common-dir"],
                                capture_output=True, text=True, check=True).stdout.strip()
        folder = Path(common).parent / ".aes" / "items" / item
        folder.mkdir(parents=True, exist_ok=True)
        (folder / "cases.json").write_text(json.dumps(
            dict(passes=[len(cases) for _, cases in records[:3]], cases=len(results))) + "\n")
    print(json.dumps(results, indent=2))
    if any(case["disputed"] for case in results):
        sys.exit("BLOCKED: conflicting expectations")
