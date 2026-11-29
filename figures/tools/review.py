"""One review round for one or every figure: build, check, inventory and
render the review sheets, then write a summary.

    python3 figures/tools/review.py <bee|axolotl|butterfly|all> --round N
        [--steps build,validate,export,external,pack,inventory,checks,compare]
        [--out figures/out] [--jobs 3] [--only SHEETS] [--scale S]

Figures run in parallel, one Blender process each at a time, at most --jobs
at once. Each figure's results go to <out>/<id>/rounds/round-N/ and the
summary of all of them to <out>/rounds/round-N/summary.md. A step that
fails for one figure does not stop the others; the exit code is non-zero
if any step errored (a failing check is not an error).
"""

import argparse
import concurrent.futures as cf
import datetime
import glob
import json
import os
import shutil
import subprocess
import sys
import threading
import time

TOOLS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(TOOLS, "..", ".."))
STEPS = ["build", "validate", "export", "external", "pack", "inventory", "checks", "compare"]
BLENDER = os.environ.get("BLENDER", "blender")
PRINT = threading.Lock()


def say(msg):
    with PRINT:
        print(msg, flush=True)


def figures():
    return sorted(os.path.basename(os.path.dirname(p)) for p in glob.glob(os.path.join(REPO, "figures", "*", "build.py")))


def run(cmd, log, cwd=REPO):
    """Run a command, output to log. Returns the exit code (127 if it cannot start)."""
    os.makedirs(os.path.dirname(log), exist_ok=True)
    with open(log, "w") as fh:
        fh.write("$ " + " ".join(cmd) + "\n\n")
        fh.flush()
        try:
            env = dict(os.environ, PYTHONDONTWRITEBYTECODE="1")
            return subprocess.run(cmd, cwd=cwd, stdout=fh, stderr=subprocess.STDOUT, env=env).returncode
        except FileNotFoundError as e:
            fh.write(str(e))
            return 127


class FigureRun:
    def __init__(self, fig, a):
        self.fig, self.a = fig, a
        self.fout = os.path.abspath(os.path.join(a.out, fig))
        self.rdir = os.path.join(self.fout, "rounds", f"round-{a.round}")
        self.log = os.path.join(self.rdir, "log")
        self.results = []  # {step, status, seconds, log, note}
        os.makedirs(self.log, exist_ok=True)

    def record(self, step, status, t0, log=None, note=""):
        r = dict(step=step, status=status, seconds=round(time.time() - t0, 1), log=log, note=note)
        self.results.append(r)
        say(f"[{self.fig}] {step}: {status}{' - ' + note if note else ''} ({r['seconds']:.0f} s)")

    def blend(self):
        return os.path.join(self.fout, self.fig + ".blend")

    def steps(self, wanted):
        build = [s for s in ("build", "validate", "export") if s in wanted]
        if build:
            self.build(build)
        for s in ("external", "inventory", "checks", "pack", "compare"):
            if s in wanted:
                try:
                    getattr(self, s)()
                except Exception as e:  # a bug here must not stop the other figures
                    self.record(s, "error", time.time(), note=f"{type(e).__name__}: {e}")
        return self.results

    def build(self, which):
        t0 = time.time()
        name = ",".join(which)
        script = os.path.join(REPO, "figures", self.fig, "build.py")
        log = os.path.join(self.log, "build.log")
        code = run([BLENDER, "--background", "--factory-startup", "--python", script, "--", "--steps", name, "--out", self.fout], log)
        self.record(name, "ok" if code == 0 else "error", t0, log, "" if code == 0 else f"exit {code}")

    def external(self):
        t0 = time.time()
        tool = os.path.join(TOOLS, "external", "check.mjs")
        if not os.path.exists(tool):
            return self.record("external", "skipped: tool missing", t0, note="figures/tools/external/check.mjs")
        if not shutil.which("node"):
            return self.record("external", "skipped: tool missing", t0, note="node is not on the path")
        log = os.path.join(self.log, "external.log")
        code = run(["node", tool, self.fout, "--json", os.path.join(self.rdir, "external.json")], log)
        self.record("external", {0: "pass", 1: "fail"}.get(code, "error"), t0, log, "" if code in (0, 1) else f"exit {code}")

    def inventory(self):
        t0 = time.time()
        log = os.path.join(self.log, "inventory.log")
        code = run([sys.executable, os.path.join(TOOLS, "inventory.py"), self.fout, "--out", self.rdir], log)
        self.record("inventory", "ok" if code == 0 else "error", t0, log, "" if code == 0 else f"exit {code}")

    def checks(self):
        t0 = time.time()
        log = os.path.join(self.log, "checks-measure.log")
        measure = os.path.join(self.rdir, "measure.json")
        if os.path.exists(measure):
            os.remove(measure)
        code = 127
        if os.path.exists(self.blend()):
            code = run([BLENDER, "--background", "--factory-startup", self.blend(), "--python", os.path.join(TOOLS, "checks.py"),
                        "--", "--measure", measure], log)
        code2 = run([sys.executable, os.path.join(TOOLS, "checks.py"), self.fout, "--out", self.rdir], os.path.join(self.log, "checks.log"))
        note = ""
        try:
            c = json.load(open(os.path.join(self.rdir, "checks.json")))["counts"]
            note = f"{c['pass']} pass, {c['fail']} fail, {c['skipped']} skipped"
        except (OSError, KeyError, ValueError):
            pass
        if code != 0:
            note = (note + "; " if note else "") + ("geometry not measured: " + ("no .blend" if code == 127 else f"Blender exit {code}"))
        self.record("checks", "ok" if code == 0 and code2 == 0 else "error", t0, log, note)

    def pack(self):
        t0 = time.time()
        if not os.path.exists(self.blend()):
            return self.record("pack", "error", t0, note="no .blend")
        log = os.path.join(self.log, "pack.log")
        cmd = [BLENDER, "--background", "--factory-startup", self.blend(), "--python", os.path.join(TOOLS, "review_pack.py"), "--",
               "--out", os.path.join(self.rdir, "sheets"), "--tiles", os.path.join(self.rdir, "tiles")]
        if self.a.only:
            cmd += ["--only", self.a.only]
        if self.a.scale:
            cmd += ["--scale", str(self.a.scale)]
        # Blender's software Vulkan (lavapipe) can crash after a few hundred renders; the
        # tiles are cached, so a second start resumes where the first stopped.
        tries = 0
        for tries in range(1, 4):
            code = run(cmd, log if tries == 1 else log.replace(".log", f"-retry{tries - 1}.log"))
            if code >= 0:
                break
            say(f"[{self.fig}] pack: Blender crashed (signal {-code}), resuming from the tile cache")
        note = "" if tries == 1 else f"{tries} starts"
        try:
            p = json.load(open(os.path.join(self.rdir, "sheets", "pack.json")))
            note = f"{len(p['sheets'])} sheets" + (f", {len(p['errors'])} sheet errors" if p["errors"] else "") + (f", {note}" if note else "")
        except (OSError, KeyError, ValueError):
            pass
        self.record("pack", "ok" if code == 0 else "error", t0, log, note or ("" if code == 0 else f"exit {code}"))

    def compare(self):
        t0 = time.time()
        tool = os.path.join(TOOLS, "compare.py")
        prev = os.path.join(self.fout, "rounds", f"round-{self.a.round - 1}")
        if not os.path.exists(tool):
            return self.record("compare", "skipped: tool missing", t0, note="figures/tools/compare.py")
        if self.a.round <= 1 or not os.path.isdir(prev):
            return self.record("compare", "skipped: no previous round", t0)
        log = os.path.join(self.log, "compare.log")
        code = run([sys.executable, tool, self.fig, "--round", str(self.a.round), "--out", self.a.out], log)
        self.record("compare", "ok" if code == 0 else "error", t0, log, "" if code == 0 else f"exit {code}")


# ---------------------------------------------------------------------- summary


def load(path):
    try:
        with open(path) as fh:
            return json.load(fh)
    except (OSError, ValueError):
        return None


def summary(a, runs, wall):
    out_dir = os.path.abspath(os.path.join(a.out, "rounds", f"round-{a.round}"))
    os.makedirs(out_dir, exist_ok=True)
    figs = [r.fig for r in runs]
    L = [f"# Review round {a.round}\n",
         f"{datetime.datetime.now():%Y-%m-%d %H:%M}, figures {', '.join(figs)}, steps {a.steps}, "
         f"scale {a.scale or 1}{', only ' + a.only if a.only else ''}; wall time {wall / 60:.1f} min.\n"]
    # steps
    L.append("## Steps\n")
    steps = list(dict.fromkeys(s["step"] for r in runs for s in r.results))
    L.append("| Step | " + " | ".join(figs) + " |")
    L.append("|---|" + "---|" * len(figs))
    for st in steps:
        cells = []
        for r in runs:
            s = next((x for x in r.results if x["step"] == st), None)
            cells.append(f"{s['status']} ({s['seconds']:.0f} s)" if s else "-")
        L.append(f"| {st} | " + " | ".join(cells) + " |")
    # checks
    checks = {r.fig: load(os.path.join(r.rdir, "checks.json")) for r in runs}
    have = [f for f in figs if checks.get(f)]
    if have:
        L.append("\n## Checks\n\nValue and status per figure. P: provisional threshold. Details in each figure's `checks.md`.\n")
        L.append("| Check | Threshold | P | " + " | ".join(have) + " |")
        L.append("|---|---|---|" + "---|" * len(have))
        ids = list(dict.fromkeys(c["id"] for f in have for c in checks[f]["checks"]))
        for cid in ids:
            row, thr, prov = [], "-", ""
            for f in have:
                c = next((x for x in checks[f]["checks"] if x["id"] == cid), None)
                if not c:
                    row.append("-")
                    continue
                thr, prov = c["threshold"] or "-", "P" if c["provisional"] else ""
                val = "" if c["value"] is None else f"{c['value']} "
                mark = {"pass": "pass", "fail": "**FAIL**", "skipped": "skipped", "info": "info"}[c["status"]]
                row.append(f"{val}{mark}")
            L.append(f"| `{cid}` | {thr} | {prov} | " + " | ".join(row) + " |")
        L.append("\n| | " + " | ".join(have) + " |\n|---|" + "---|" * len(have))
        for s in ("pass", "fail", "skipped", "info"):
            L.append(f"| {s} | " + " | ".join(str(checks[f]["counts"][s]) for f in have) + " |")
    # sheets
    L.append("\n## Sheets\n")
    for r in runs:
        p = load(os.path.join(r.rdir, "sheets", "pack.json"))
        if not p:
            L.append(f"- **{r.fig}**: no sheets this round\n")
            continue
        L.append(f"**{r.fig}** ({p['seconds'] / 60:.1f} min, scale {p['scale']}):\n")
        for s in p["sheets"]:
            L.append(f"- `{s['path']}`" + (f" ({s['note']})" if s.get("note") else ""))
        L.append("")
    # files
    L.append("## Files\n")
    for r in runs:
        files = [os.path.join(r.rdir, n) for n in ("checks.md", "inventory.md", "external.json") if os.path.exists(os.path.join(r.rdir, n))]
        L.append(f"- **{r.fig}**: " + ", ".join(f"`{x}`" for x in files) + f"; logs `{r.log}`")
    # problems
    L.append("\n## Failed or skipped\n")
    probs = []
    for r in runs:
        for s in r.results:
            if s["status"] not in ("ok", "pass"):
                probs.append(f"- {r.fig} step `{s['step']}`: {s['status']}" + (f" ({s['note']})" if s["note"] else "") + (f", log `{s['log']}`" if s["log"] else ""))
        c = checks.get(r.fig)
        if c:
            for x in c["checks"]:
                if x["status"] == "fail":
                    probs.append(f"- {r.fig} check `{x['id']}` failed: {x['value']} {x['unit']} against {x['threshold']}{' (provisional)' if x['provisional'] else ''}")
                elif x["status"] == "skipped":
                    probs.append(f"- {r.fig} check `{x['id']}` skipped: {x['reason']}")
        p = load(os.path.join(r.rdir, "sheets", "pack.json"))
        if p:
            for s in p["skipped"]:
                probs.append(f"- {r.fig} sheet `{s['sheet']}` skipped: {s['reason']}")
            for e in p["errors"]:
                probs.append(f"- {r.fig} sheet `{e['sheet']}` error: {e['error']}")
            for m in p.get("missing_images", []):
                probs.append(f"- {r.fig} image missing in the .blend: `{m}`")
    L += probs or ["Nothing."]
    path = os.path.join(out_dir, "summary.md")
    with open(path, "w") as fh:
        fh.write("\n".join(L) + "\n")
    with open(os.path.join(out_dir, "summary.json"), "w") as fh:
        json.dump(dict(round=a.round, wall_seconds=round(wall, 1), figures={r.fig: r.results for r in runs}), fh, indent=1)
    return path


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("figure", help="a figure id or 'all'")
    ap.add_argument("--round", type=int, required=True)
    ap.add_argument("--steps", default=",".join(STEPS))
    ap.add_argument("--out", default=os.path.join(REPO, "figures", "out"))
    ap.add_argument("--jobs", type=int, default=3)
    ap.add_argument("--only", help="sheets for the pack step, e.g. turnaround,face")
    ap.add_argument("--scale", type=float, help="tile scale for the pack step, e.g. 0.5")
    a = ap.parse_args()
    known = figures()
    figs = known if a.figure == "all" else [a.figure]
    for f in figs:
        if f not in known:
            ap.error(f"unknown figure {f}; known: {', '.join(known)}")
    wanted = [s.strip() for s in a.steps.split(",") if s.strip()]
    bad = [s for s in wanted if s not in STEPS]
    if bad:
        ap.error(f"unknown steps {', '.join(bad)}; known: {', '.join(STEPS)}")
    a.steps = ",".join(wanted)
    t0 = time.time()
    runs = [FigureRun(f, a) for f in figs]
    with cf.ThreadPoolExecutor(max_workers=max(1, a.jobs)) as ex:  # one Blender per figure at a time
        futs = {ex.submit(r.steps, wanted): r for r in runs}
        for fu in cf.as_completed(futs):
            try:
                fu.result()
            except Exception as e:
                r = futs[fu]
                r.results.append(dict(step="(runner)", status="error", seconds=0, log=None, note=f"{type(e).__name__}: {e}"))
    path = summary(a, runs, time.time() - t0)
    print(path)
    errors = [s for r in runs for s in r.results if s["status"] == "error"]
    sys.exit(1 if errors else 0)


if __name__ == "__main__":
    main()
