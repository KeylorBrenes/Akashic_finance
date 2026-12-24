"""Compute the minimum test policy from approved scope and actual changes."""
import argparse
import json
import re
import subprocess

RULES = {
    "money": r"balance|saldo|monet|transfer|currency|amount|importe|redonde|rounding|decimal|dinero",
    "state": r"concurr|retry|reintent|idempoten|async|await|transaction|transacci|atomic|race|carrera|estado|state|migration|persist",
    "boundary": r"parse|serializ|serialis|serde|decode|decodific|importer|importador|csv|codec|\blector\b|\bjson\b|format reader",
    "validation": r"valid|normaliz|serializ|compare|comparar|formulario|422",
}


def classify(scope, files, changes, initial=()):
    text = (scope + " " + " ".join(files) + " " + changes).lower()
    flags = set(initial)
    flags.update(k for k, v in RULES.items() if re.search(v, text))
    if any(not f.lower().endswith((".md", ".rst", ".css", ".scss")) for f in files):
        flags.add("code")
    high = bool(flags & {"money", "state", "boundary"})
    return dict(signals=sorted(flags), risk="high" if high else "medium" if flags else "low",
                properties=bool(flags), adversarial=bool(flags),
                fuzz_candidate="boundary" in flags, stateful="state" in flags)


def git(*args):
    return subprocess.check_output(["git", *args]).decode(errors="replace")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("base")
    parser.add_argument("scope", help="approved behavior, not the entire story history")
    parser.add_argument("--raise-risk", action="append", choices=list(RULES), default=[])
    args = parser.parse_args()
    base = git("merge-base", args.base, "HEAD").strip()
    files = git("diff", "--name-only", "-z", base).split("\0")[:-1]
    files += git("ls-files", "--others", "--exclude-standard", "-z").split("\0")[:-1]
    lines = git("diff", "--no-ext-diff", "--no-textconv", "-U0", base).splitlines()
    changes = " ".join(s[1:] for s in lines if s.startswith(("+", "-")) and not s.startswith(("+++", "---")))
    # Untracked contents are deliberately not opened. Require staging before final classification.
    print(json.dumps(classify(args.scope, files, changes, args.raise_risk), sort_keys=True))
