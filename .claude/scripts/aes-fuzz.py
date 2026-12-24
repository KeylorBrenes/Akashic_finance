"""Bounded local libFuzzer campaigns for reviewed pure targets on Linux."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time

BUDGET = {"task": 15, "closure": 60, "scheduled": 600}


def capacity(load, cpus, available):
    return load < max(1, cpus * .85) and available >= 1536 * 1024


def ready():
    mem = Path("/proc/meminfo").read_text()
    available = int(re.search(r"MemAvailable:\s+(\d+)", mem)[1])
    return capacity(os.getloadavg()[0], len(os.sched_getaffinity(0)), available)


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("phase", choices=BUDGET)
    parser.add_argument("binary", type=Path)
    parser.add_argument("seeds", type=Path)
    parser.add_argument("--seed", type=int, default=17)
    args = parser.parse_args()
    if sys.platform != "linux" or not shutil.which("systemd-run") or not os.getenv("XDG_RUNTIME_DIR"):
        sys.exit("BLOCKED: Linux user systemd resource controls required")
    import fcntl
    binary = args.binary.resolve(strict=True)
    seeds = args.seeds.resolve(strict=True)
    root = Path(git("rev-parse", "--show-toplevel"))
    if not binary.is_relative_to(root) or not seeds.is_relative_to(root):
        sys.exit("BLOCKED: target and seeds must belong to this checkout")
    if not os.access(binary, os.X_OK) or not binary.is_file() or not 0 < args.seed < 2**32:
        sys.exit("BLOCKED: invalid target or seed")
    inputs = list(seeds.iterdir())
    if not inputs or any(p.is_symlink() or not p.is_file() or not 0 < p.stat().st_size <= 4096 for p in inputs):
        sys.exit("BLOCKED: supply nonempty synthetic seed files up to 4096 bytes")
    start = time.monotonic()
    lock = Path(os.environ["XDG_RUNTIME_DIR"]) / "aes-fuzz.lock"
    with lock.open("a") as slot:
        # Queue on the kernel lock instead of racing once per second.
        def expired(*_):
            raise TimeoutError

        previous = signal.signal(signal.SIGALRM, expired)
        signal.alarm(180)
        try:
            fcntl.flock(slot, fcntl.LOCK_EX)
            while not ready():
                time.sleep(1)
        except TimeoutError:
            print("DEFERRED: resource pressure or busy slot", file=sys.stderr)
            return 75
        finally:
            signal.alarm(0)
            signal.signal(signal.SIGALRM, previous)
        common = Path(git("rev-parse", "--path-format=absolute", "--git-common-dir"))
        target = str(binary.relative_to(root))
        cache = common / "aes-fuzz" / hashlib.sha256(target.encode()).hexdigest()[:24]
        cache.mkdir(parents=True, exist_ok=True)
        work = Path(tempfile.mkdtemp(prefix="run-", dir=cache))
        corpus = work / "corpus"
        shared = cache / "shared"
        shared.mkdir(exist_ok=True)
        shutil.copytree(shared, corpus)
        count = len(list(corpus.iterdir()))
        budget = BUDGET[args.phase]
        seed_hashes = sorted(hashlib.sha256(f.read_bytes()).hexdigest() for f in inputs)
        report = dict(seeds_sha256=seed_hashes, target=target, phase=args.phase, seed=args.seed, head=git("rev-parse", "HEAD"),
                      binary_sha256=hashlib.sha256(binary.read_bytes()).hexdigest(),
                      reused=count, directory=str(work), wait=round(time.monotonic()-start, 2))
        cmd = ["systemd-run", "--user", "--quiet", "--pipe", "--wait", "--collect",
               "--working-directory="+str(work), "-p", "CPUQuota=80%", "-p", "MemoryMax=1G",
               "-p", "TasksMax=32", "-p", "PrivateNetwork=yes", "-p", "ProtectSystem=strict",
               "-p", "ReadWritePaths="+str(work), "-p", "LimitCORE=0",
               "-p", f"RuntimeMaxSec={budget+10}s", "-p", "Nice=10", str(binary),
               f"-seed={args.seed}", f"-max_total_time={budget}", "-timeout=3",
               "-rss_limit_mb=768", "-max_len=4096", "-print_final_stats=1",
               "-artifact_prefix="+str(work)+"/", str(corpus), str(seeds)]
        log = work / "run.log"
        with log.open("wb") as out:
            result = subprocess.run(cmd, stdout=out, stderr=subprocess.STDOUT)
        text = log.read_text(errors="replace")
        runs = re.search(r"stat::number_of_executed_units:\s+(\d+)", text)
        coverage = re.search(r"DONE\s+cov: (\d+)", text)
        report.update(runs=int(runs[1]) if runs else 0, coverage=int(coverage[1]) if coverage else 0,
                      exit=result.returncode, elapsed=round(time.monotonic()-start-report["wait"], 2))
        unchanged = (hashlib.sha256(binary.read_bytes()).hexdigest() == report["binary_sha256"]
                     and sorted(hashlib.sha256(f.read_bytes()).hexdigest() for f in seeds.iterdir()) == seed_hashes)
        ok = unchanged and result.returncode == 0 and report["coverage"] and report["runs"] > count + len(inputs)
        report["status"] = "PASS" if ok else "REVIEW" if list(work.glob("crash-*")) else "BLOCKED"
        if ok:
            # Keep a bounded rolling corpus. Permanent regressions live in seeds.
            old = sorted(shared.iterdir(), key=lambda path: path.stat().st_mtime_ns, reverse=True)
            for f in sorted(corpus.iterdir()):
                if f.is_symlink() or not f.is_file() or not re.fullmatch("[a-f0-9]{40}", f.name):
                    continue
                if not (shared / f.name).exists() and f.stat().st_size <= 4096:
                    if count >= 2048:
                        if not old:
                            break
                        old.pop().unlink()
                        count -= 1
                    os.replace(f, shared / f.name)
                    count += 1
        report["cached"] = count
        (work / "report.json").write_text(json.dumps(report, indent=2))
        print(json.dumps(report), flush=True)
        return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
