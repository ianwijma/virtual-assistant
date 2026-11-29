#!/usr/bin/env python3
"""Review rounds: the findings list, and round-against-round comparison.

Plain Python 3 with numpy and Pillow; no Blender.

Findings list: figures/out/rounds/findings.json, a JSON list of objects:

    id            "R1-04": the round it was found in, then a running number
    round         the round that found it (int)
    figure        bee | axolotl | butterfly | all
    aspect        what it is about, e.g. "face", "silhouette", "rig", "export"
    severity      blocker | major | minor | polish
    kind          look (judged by eye) | technique (measured, or a file fault)
    title         one line
    evidence      what was seen or measured, and where
    fix           what to change
    status        open | fixed | verified | wontfix | reopened
    status_round  the round in which the status last changed
    note          why the status changed (what was done, or why not)
    check         optional: the id of a check in checks.json that settles it
    sheets        optional: sheet file names (e.g. "front.png") that show it

Commands:

    compare.py findings add FILE [--round N]      add findings from a JSON file
                                                  (a list or one object); ids are
                                                  given where missing
    compare.py findings set ID --status S --note "..." [--round N]
    compare.py findings list [--figure F] [--severity S] [--status S|all] [--round N]
                                                  a markdown table; default status
                                                  is open and reopened
    compare.py <id|all> --round N --out figures/out
        compares figures/out/<id>/rounds/round-N with round-(N-1) and writes
        round-N/compare/: <sheet>.png (before, after, difference), checks-diff.md,
        inventory-diff.md and verify.md (findings still to verify, with the
        linked check's before and after and the side-by-side sheets).
        It never changes a finding's status.
"""

import argparse
import json
import os
import sys

FIGURES = ("bee", "axolotl", "butterfly")
SEVERITIES = ("blocker", "major", "minor", "polish")
STATUSES = ("open", "fixed", "verified", "wontfix", "reopened")
DONE = ("verified", "wontfix")


# --------------------------------------------------------------------------
# Small helpers


def load_json(path, default=None):
    """Read a JSON file; None-safe. Returns (data, problem or None)."""
    if not os.path.isfile(path):
        return default, f"missing: {path}"
    try:
        with open(path) as f:
            return json.load(f), None
    except (OSError, ValueError) as e:
        return default, f"unreadable: {path} ({e})"


def save_json(path, data):
    os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
    with open(path, "w") as f:
        json.dump(data, f, indent=2)
        f.write("\n")


def cell(v):
    """A value for a markdown table cell."""
    s = "" if v is None else str(v)
    return s.replace("|", "\\|").replace("\n", " ")


def table(headers, rows):
    out = ["| " + " | ".join(headers) + " |", "|" + "---|" * len(headers)]
    out += ["| " + " | ".join(cell(c) for c in r) + " |" for r in rows]
    return "\n".join(out)


# --------------------------------------------------------------------------
# Findings


def findings_path(out):
    return os.path.join(out, "rounds", "findings.json")


def load_findings(out):
    data, problem = load_json(findings_path(out), [])
    if problem and "unreadable" in problem:
        sys.exit(problem)
    return data if isinstance(data, list) else []


def next_id(findings, rnd):
    top = 0
    prefix = f"R{rnd}-"
    for f in findings:
        i = str(f.get("id", ""))
        if i.startswith(prefix) and i[len(prefix):].isdigit():
            top = max(top, int(i[len(prefix):]))
    return f"{prefix}{top + 1:02d}"


def cmd_findings(a):
    findings = load_findings(a.out)
    if a.action == "add":
        new, problem = load_json(a.file)
        if problem:
            sys.exit(problem)
        new = new if isinstance(new, list) else [new]
        added = []
        for f in new:
            rnd = f.get("round", a.round)
            if rnd is None:
                sys.exit("a finding has no round: put it in the file or pass --round")
            f = dict(f, round=rnd)
            f.setdefault("id", next_id(findings, rnd))
            if any(x.get("id") == f["id"] for x in findings):
                sys.exit(f"{f['id']} exists already")
            for key, default in (("figure", "all"), ("aspect", ""), ("severity", "minor"), ("kind", "look"),
                                 ("title", ""), ("evidence", ""), ("fix", ""), ("status", "open"),
                                 ("status_round", rnd), ("note", "")):
                f.setdefault(key, default)
            if f["severity"] not in SEVERITIES or f["status"] not in STATUSES:
                sys.exit(f"{f['id']}: severity must be one of {SEVERITIES}, status one of {STATUSES}")
            findings.append(f)
            added.append(f["id"])
        save_json(findings_path(a.out), findings)
        print("added", ", ".join(added))
    elif a.action == "set":
        f = next((x for x in findings if x.get("id") == a.id), None)
        if not f:
            sys.exit(f"no finding {a.id}")
        f["status"] = a.status
        f["note"] = a.note
        if a.round is not None:
            f["status_round"] = a.round
        save_json(findings_path(a.out), findings)
        print(f"{a.id}: {a.status}")
    else:
        want = a.status.split(",") if a.status != "all" else None
        rows = []
        for f in findings:
            if want and f.get("status") not in want:
                continue
            if a.figure and f.get("figure") not in (a.figure, "all"):
                continue
            if a.severity and f.get("severity") != a.severity:
                continue
            if a.round is not None and f.get("round") != a.round:
                continue
            rows.append(f)
        rows.sort(key=lambda f: (SEVERITIES.index(f["severity"]) if f.get("severity") in SEVERITIES else 9, str(f.get("id"))))
        if not rows:
            print("No findings match.")
            return
        print(table(["id", "figure", "severity", "kind", "aspect", "title", "check", "status"],
                    [[f.get("id"), f.get("figure"), f.get("severity"), f.get("kind"), f.get("aspect"),
                      f.get("title"), f.get("check", ""), f.get("status")] for f in rows]))


# --------------------------------------------------------------------------
# Sheets: before | after | difference


def font(size):
    from PIL import ImageFont
    for name in ("DejaVuSans.ttf", "LiberationSans-Regular.ttf"):
        try:
            return ImageFont.truetype(name, size)
        except OSError:
            pass
    try:
        return ImageFont.load_default(size=size)
    except TypeError:
        return ImageFont.load_default()


def flat(im):
    """An image as RGB, transparency over white."""
    from PIL import Image
    im = im.convert("RGBA")
    bg = Image.new("RGBA", im.size, (255, 255, 255, 255))
    return Image.alpha_composite(bg, im).convert("RGB")


def side_by_side(before_path, after_path, out_path, label):
    import numpy as np
    from PIL import Image, ImageDraw
    b, a = flat(Image.open(before_path)), flat(Image.open(after_path))
    note = ""
    if b.size != a.size:
        note = f" (before resized from {b.size[0]}x{b.size[1]})"
        b = b.resize(a.size)
    arr_b, arr_a = np.asarray(b).astype(int), np.asarray(a).astype(int)
    d = np.abs(arr_b - arr_a).max(axis=2)
    changed = d > 12
    pct = 100.0 * changed.mean()
    # difference panel: the new sheet washed out, changed pixels in red
    wash = (arr_a * 0.35 + 255 * 0.65).astype(np.uint8)
    wash[changed] = (np.array([230, 30, 30]) * (0.5 + 0.5 * np.clip(d[changed] / 128, 0, 1)[:, None])).astype(np.uint8)
    diff = Image.fromarray(wash)
    w, h = a.size
    bar, pad = 34, 8
    sheet = Image.new("RGB", (3 * w + 4 * pad, h + bar + 2 * pad), (40, 40, 44))
    dr = ImageDraw.Draw(sheet)
    f = font(20)
    for i, (im, text) in enumerate(((b, "before"), (a, "after"), (diff, f"difference {pct:.1f}%"))):
        x = pad + i * (w + pad)
        dr.text((x, pad), f"{label} {text}", fill=(235, 235, 235), font=f)
        sheet.paste(im, (x, bar + pad))
    os.makedirs(os.path.dirname(out_path), exist_ok=True)
    sheet.save(out_path)
    return pct, note


def compare_sheets(before_dir, after_dir, out_dir, lines):
    """Side-by-sides for sheets present in both rounds. Returns {sheet name: (path, pct)}."""
    made = {}
    bs, as_ = os.path.join(before_dir, "sheets"), os.path.join(after_dir, "sheets")
    if not os.path.isdir(bs) or not os.path.isdir(as_):
        lines.append(f"sheets: no sheets folder in {'the previous round' if not os.path.isdir(bs) else 'this round'}")
        return made
    nb = {f for f in os.listdir(bs) if f.lower().endswith(".png")}
    na = {f for f in os.listdir(as_) if f.lower().endswith(".png")}
    for name in sorted(nb & na):
        out = os.path.join(out_dir, name)
        try:
            pct, note = side_by_side(os.path.join(bs, name), os.path.join(as_, name), out, os.path.splitext(name)[0])
        except Exception as e:  # a bad PNG must not stop the rest
            lines.append(f"sheets: {name} could not be compared ({e})")
            continue
        made[name] = (out, pct)
        lines.append(f"sheets: {name}: {pct:.1f}% of pixels changed{note}")
    for name in sorted(na - nb):
        lines.append(f"sheets: {name} is new in this round")
    for name in sorted(nb - na):
        lines.append(f"sheets: {name} is gone in this round")
    if not (nb & na):
        lines.append("sheets: no sheet with the same name in both rounds")
    return made


# --------------------------------------------------------------------------
# Checks


def checks_by_id(data):
    out = {}
    items = data.get("checks", []) if isinstance(data, dict) else data
    for c in items if isinstance(items, list) else []:
        if isinstance(c, dict) and "id" in c:
            out[c["id"]] = c
    return out


def short(v):
    s = json.dumps(v) if isinstance(v, (dict, list)) else str(v)
    return s if len(s) < 60 else s[:57] + "..."


def checks_diff(before, after, notes):
    """Markdown of every check, regressions first. Also returns the two id maps."""
    rank = {"pass": 0, "skipped": 1, "fail": 2}
    rows = []
    for cid in sorted(set(before) | set(after)):
        b, a = before.get(cid), after.get(cid)
        sb = b.get("status") if b else "-"
        sa = a.get("status") if a else "-"
        if b and a:
            if rank.get(sa, 1) > rank.get(sb, 1):
                kind, order = "regression", 0
            elif rank.get(sa, 1) < rank.get(sb, 1):
                kind, order = "fixed", 2
            else:
                kind, order = ("unchanged", 3) if b.get("value") == a.get("value") else ("value changed", 1)
        else:
            kind, order = ("new", 1) if a else ("removed", 1)
        thr = (a or b or {}).get("threshold", "")
        rows.append((order, cid, [cid, short(b.get("value")) if b else "-", short(a.get("value")) if a else "-",
                                  short(thr), f"{sb} -> {sa}" if sb != sa else sa, kind]))
    rows.sort(key=lambda r: (r[0], r[1]))
    md = ["# Checks, before and after", ""] + [f"- {n}" for n in notes] + [""] if notes else ["# Checks, before and after", ""]
    if rows:
        md.append(table(["check", "before", "after", "threshold", "status", "change"], [r[2] for r in rows]))
    else:
        md.append("No checks in either round.")
    return "\n".join(md) + "\n"


# --------------------------------------------------------------------------
# Inventory


def as_map(v):
    """A section of inventory.json as {name: detail}, whatever shape it has."""
    if isinstance(v, dict):
        return v
    if isinstance(v, list):
        out = {}
        for i, x in enumerate(v):
            if isinstance(x, dict):
                key = x.get("name") or x.get("id") or x.get("bone") or f"#{i}"
                out[str(key)] = x
            else:
                out[str(x)] = True
        return out
    return {"": v}


def numbers(d, prefix=""):
    """Flat {path: number} of the numeric leaves of nested dicts (not lists)."""
    out = {}
    for k, v in (d.items() if isinstance(d, dict) else []):
        p = f"{prefix}{k}"
        if isinstance(v, bool):
            continue
        if isinstance(v, (int, float)):
            out[p] = v
        elif isinstance(v, dict):
            out.update(numbers(v, p + "."))
    return out


def inventory_diff(before, after, notes):
    md = ["# Inventory, before and after", ""] + [f"- {n}" for n in notes] + ([""] if notes else [])
    nb, na = numbers(before), numbers(after)
    rows = [[k, nb.get(k, "-"), na.get(k, "-"), (na[k] - nb[k]) if k in nb and k in na else ""]
            for k in sorted(set(nb) | set(na)) if nb.get(k) != na.get(k)]
    md.append("## Counts that changed")
    md.append("")
    md.append(table(["count", "before", "after", "change"], rows) if rows else "None.")
    for key in sorted(set(before) | set(after)):
        vb, va = before.get(key), after.get(key)
        if not isinstance(vb if vb is not None else va, (list, dict)):
            continue
        mb, ma = as_map(vb) if vb is not None else {}, as_map(va) if va is not None else {}
        if key in ("counts",) and all(isinstance(x, (int, float)) for x in list(mb.values()) + list(ma.values())):
            continue
        added, removed = sorted(set(ma) - set(mb)), sorted(set(mb) - set(ma))
        changed = sorted(k for k in set(ma) & set(mb) if ma[k] != mb[k])
        md += ["", f"## {key}", "", f"{len(mb)} before, {len(ma)} after."]
        if not (added or removed or changed):
            md.append("No change.")
        if added:
            md.append(f"- added: {', '.join(added)}")
        if removed:
            md.append(f"- removed: {', '.join(removed)}")
        for k in changed:
            md.append(f"- changed `{k}`: {short(mb[k])} -> {short(ma[k])}")
    return "\n".join(md) + "\n"


# --------------------------------------------------------------------------
# Verify list


def verify_md(fig, rnd, findings, cb, ca, sheets, have_before):
    md = [f"# To verify: {fig}, round {rnd}", ""]
    todo = [f for f in findings if f.get("figure") in (fig, "all") and f.get("status") not in DONE]
    if not have_before:
        md += ["There is no previous round, so no before values.", ""]
    if not todo:
        md.append("No findings are waiting to be verified.")
    for f in sorted(todo, key=lambda f: str(f.get("id"))):
        md += [f"## {f.get('id')}: {f.get('title', '')}", "",
               f"- severity {f.get('severity')}, {f.get('kind')}, aspect {f.get('aspect', '')}, "
               f"status **{f.get('status')}** (round {f.get('status_round', '?')})",
               f"- evidence: {f.get('evidence', '')}", f"- fix asked: {f.get('fix', '')}"]
        if f.get("note"):
            md.append(f"- note: {f['note']}")
        cid = f.get("check")
        if cid:
            b, a = cb.get(cid), ca.get(cid)
            fmt = lambda c: f"{short(c.get('value'))} ({c.get('status')}), threshold {short(c.get('threshold'))}" if c else "not present"
            md.append(f"- check `{cid}`: before {fmt(b)}; after {fmt(a)}")
            if a and a.get("status") == "pass":
                md.append("- the check now passes (status not changed here: a reviewer settles it)")
            elif a and a.get("status") == "fail":
                md.append("- the check still fails")
        for s in f.get("sheets", []) or []:
            made = sheets.get(s)
            md.append(f"- sheet {s}: " + (f"`compare/{s}` ({made[1]:.1f}% of pixels changed)" if made
                                         else "no side-by-side (not in both rounds)"))
        md.append("")
    return "\n".join(md) + "\n"


# --------------------------------------------------------------------------
# One figure


def rounds_of(figdir):
    base = os.path.join(figdir, "rounds")
    found = []
    if os.path.isdir(base):
        for d in os.listdir(base):
            if d.startswith("round-") and d[6:].isdigit():
                found.append(int(d[6:]))
    return sorted(found)


def compare_figure(fig, out, rnd, findings):
    figdir = os.path.join(out, fig)
    base = os.path.join(figdir, "rounds")
    if rnd is None:
        have = rounds_of(figdir)
        if not have:
            print(f"{fig}: no rounds in {base}")
            return
        rnd = have[-1]
    after_dir = os.path.join(base, f"round-{rnd}")
    before_dir = os.path.join(base, f"round-{rnd - 1}")
    if not os.path.isdir(after_dir):
        print(f"{fig}: round {rnd} not found ({after_dir})")
        return
    have_before = os.path.isdir(before_dir)
    cdir = os.path.join(after_dir, "compare")
    os.makedirs(cdir, exist_ok=True)
    notes = [] if have_before else [f"There is no round {rnd - 1} for {fig}: nothing to compare against."]
    lines = list(notes)

    sheets = compare_sheets(before_dir, after_dir, cdir, lines) if have_before else {}

    data = {}
    for name in ("checks", "inventory"):
        for tag, d in (("before", before_dir), ("after", after_dir)):
            data[name, tag], problem = load_json(os.path.join(d, f"{name}.json"), None)
            if problem and not (tag == "before" and not have_before):
                lines.append(f"{name} {tag}: {problem}")
                notes.append(f"{name} {tag}: {problem}")
    cb, ca = checks_by_id(data["checks", "before"] or []), checks_by_id(data["checks", "after"] or [])
    with open(os.path.join(cdir, "checks-diff.md"), "w") as f:
        f.write(checks_diff(cb, ca, notes))
    ib, ia = data["inventory", "before"], data["inventory", "after"]
    inv_notes = [n for n in notes if n.startswith("inventory") or "nothing to compare" in n]
    with open(os.path.join(cdir, "inventory-diff.md"), "w") as f:
        f.write(inventory_diff(ib if isinstance(ib, dict) else {}, ia if isinstance(ia, dict) else {}, inv_notes))
    with open(os.path.join(cdir, "verify.md"), "w") as f:
        f.write(verify_md(fig, rnd, findings, cb, ca, sheets, have_before))

    regress = sum(1 for c in ca if c in cb and cb[c].get("status") != "fail" and ca[c].get("status") == "fail")
    todo = sum(1 for x in findings if x.get("figure") in (fig, "all") and x.get("status") not in DONE)
    print(f"== {fig}: round {rnd} against {rnd - 1 if have_before else 'nothing'} -> {cdir}")
    for line in lines:
        print("  " + line)
    print(f"  {len(sheets)} sheets compared, {regress} check regressions, {todo} findings to verify")


def main():
    argv = sys.argv[1:]
    if argv and argv[0] == "findings":
        ap = argparse.ArgumentParser(prog="compare.py findings")
        ap.add_argument("action", choices=["add", "set", "list"])
        ap.add_argument("target", nargs="?", help="the JSON file (add) or the finding id (set)")
        ap.add_argument("--out", default="figures/out")
        ap.add_argument("--round", type=int)
        ap.add_argument("--status")
        ap.add_argument("--note", default="")
        ap.add_argument("--figure")
        ap.add_argument("--severity", choices=SEVERITIES)
        a = ap.parse_args(argv[1:])
        if a.action == "add":
            if not a.target:
                ap.error("add needs a JSON file")
            a.file = a.target
        elif a.action == "set":
            if not a.target or not a.status:
                ap.error("set needs an id and --status")
            if a.status not in STATUSES:
                ap.error(f"status must be one of {STATUSES}")
            a.id = a.target
        else:
            a.status = a.status or "open,reopened"
        cmd_findings(a)
        return
    ap = argparse.ArgumentParser(prog="compare.py", description="Compare review round N with round N-1.")
    ap.add_argument("figure", help="bee, axolotl, butterfly or all")
    ap.add_argument("--round", type=int, help="default: the latest round of each figure")
    ap.add_argument("--out", default="figures/out")
    a = ap.parse_args(argv)
    if a.figure == "all":
        figs = [d for d in sorted(os.listdir(a.out)) if rounds_of(os.path.join(a.out, d))] if os.path.isdir(a.out) else []
        if not figs:
            sys.exit(f"no figure with rounds in {a.out}")
    else:
        figs = [a.figure]
    findings = load_findings(a.out)
    for fig in figs:
        compare_figure(fig, a.out, a.round, findings)


if __name__ == "__main__":
    main()
