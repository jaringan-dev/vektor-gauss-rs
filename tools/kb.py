#!/usr/bin/env python3
"""Local knowledge base over docs/*.md: lexical search (SQLite FTS5), lint, and a golden-question eval. Standard library only, no network.

    python3 tools/kb.py search "biaya transaksi" [-n 5] [--type spec] [--status current] [--full]
    python3 tools/kb.py get docs/DECISIONS.md#d-015-...      # one chunk
    python3 tools/kb.py status                               # prints docs/STATUS.md
    python3 tools/kb.py lint                                 # front matter, links, anchors, sizes
    python3 tools/kb.py eval                                 # tools/kb_golden.tsv, hit@3
    python3 tools/kb.py build                                # force a rebuild (search rebuilds by itself when docs changed)

A chunk is an H2/H3 section. The index (docs/.kb/index.sqlite) is derived and ignored by git. Search is keyword based, not semantic:
tools/kb_synonyms.tsv adds Indonesian/English equivalents, and a light stemmer lets "pembekuan" meet "dibeku"."""
import argparse, os, re, sqlite3, subprocess, sys, time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DOCS = ROOT / "docs"
DB = DOCS / ".kb" / "index.sqlite"
SYN = ROOT / "tools" / "kb_synonyms.tsv"
GOLDEN = ROOT / "tools" / "kb_golden.tsv"
REQUIRED = ["id", "title", "type", "status", "updated", "stage", "tags", "aliases", "supersedes"]
TYPES = {"spec", "study", "registry", "decision", "status", "roadmap", "log", "glossary"}
STATUSES = {"current", "frozen", "historical"}
STOP = set("yang dan di ke dari untuk dengan adalah apa itu ini berapa kapan mengapa kenapa bagaimana saya kita atau pada akan ada tidak sudah belum the of is a an to in for how what why when which do does are be on at by it".split())


# ---------- parsing ----------
def parse_front(text):
    m = re.match(r"---\n(.*?)\n---\n", text, re.S)
    if not m:
        return None, text
    fm = {}
    for line in m.group(1).split("\n"):
        k, _, v = line.partition(":")
        v = v.strip()
        if v.startswith("[") and v.endswith("]"):
            fm[k.strip()] = [x.strip() for x in v[1:-1].split(",") if x.strip()]
        else:
            fm[k.strip()] = v.strip('"')
    return fm, text[m.end():]


def slug(h):
    h = re.sub(r"[`*_]", lambda m: "_" if m.group(0) == "_" else "", h.lower())
    h = re.sub(r"[^\w\s-]", "", h)
    return re.sub(r"\s", "-", h.strip())


def chunks_of(body, title):
    """Yield (heading_path, anchor, text) per H2/H3 section; the text before the first H2 is the intro chunk."""
    out, cur, path, anchor, seen, fence = [], [], [title], "", {}, False

    def flush():
        txt = "\n".join(cur).strip()
        if txt:
            out.append((" > ".join(path), anchor, txt))

    for line in body.split("\n"):
        if line.startswith("```"):
            fence = not fence
        m = None if fence else re.match(r"(#{1,3}) (.*)", line)
        if m and len(m.group(1)) >= 2:
            flush(); cur = []
            lvl, h = len(m.group(1)), m.group(2).strip()
            path = path[:1] + ([] if lvl == 2 else path[1:2]) + [h]
            a = slug(h); n = seen.get(a, 0); seen[a] = n + 1
            anchor = a if n == 0 else f"{a}-{n}"
        elif m and len(m.group(1)) == 1:
            title = m.group(2).strip(); path = [title]
        else:
            cur.append(line)
    flush()
    return out


def stem(w):
    """Very light Indonesian stemmer, applied identically at index and query time (collisions are harmless)."""
    if len(w) <= 4 or not w.isalpha():
        return w
    for suf in ("lah", "kah", "pun", "nya", "kan", "an", "i"):
        if w.endswith(suf) and len(w) - len(suf) >= 4:
            w = w[: -len(suf)]; break
    for pre in ("meng", "meny", "mem", "men", "me", "peng", "peny", "pem", "pen", "pe", "ter", "ber", "per", "di", "ke", "se"):
        if w.startswith(pre) and len(w) - len(pre) >= 4:
            w = w[len(pre):]; break
    return w


def toks(s):
    return re.findall(r"\w+", s.lower())


def synonyms():
    groups = []
    if SYN.exists():
        for ln in SYN.read_text().splitlines():
            if ln.strip() and not ln.startswith("#"):
                groups.append({t.strip().lower() for t in re.split(r"[,\t]", ln) if t.strip()})
    return groups


# ---------- index ----------
def docs_files():
    return sorted(p for p in DOCS.rglob("*.md") if ".kb" not in p.parts)


def build():
    DB.parent.mkdir(parents=True, exist_ok=True)
    if DB.exists():
        DB.unlink()
    con = sqlite3.connect(DB)
    try:
        con.execute("CREATE VIRTUAL TABLE t USING fts5(x)")
        con.execute("DROP TABLE t")
    except sqlite3.OperationalError:
        sys.exit("this Python's SQLite has no FTS5; install a Python build with FTS5 (sqlite >= 3.9)")
    con.execute("CREATE TABLE chunks(id INTEGER PRIMARY KEY, path TEXT, anchor TEXT, heading TEXT, doc_id TEXT, type TEXT, status TEXT, stage TEXT, updated TEXT, body TEXT)")
    con.execute("CREATE VIRTUAL TABLE fts USING fts5(heading, tags, body, tokenize='unicode61 remove_diacritics 2')")
    n = 0
    for p in docs_files():
        fm, body = parse_front(p.read_text())
        if not fm:
            continue
        rel = str(p.relative_to(ROOT))
        extra = " ".join([fm.get("id", "")] + fm.get("tags", []) + fm.get("aliases", []))
        for heading, anchor, text in chunks_of(body, fm.get("title", rel)):
            con.execute("INSERT INTO chunks VALUES(NULL,?,?,?,?,?,?,?,?,?)", (rel, anchor, heading, fm.get("id"), fm.get("type"), fm.get("status"), fm.get("stage"), fm.get("updated"), text))
            rid = con.execute("SELECT last_insert_rowid()").fetchone()[0]
            words = toks(heading + " " + text)
            con.execute("INSERT INTO fts(rowid,heading,tags,body) VALUES(?,?,?,?)",
                        (rid, heading + " " + " ".join(stem(w) for w in toks(heading)), extra + " " + " ".join(stem(w) for w in toks(extra)), text + " " + " ".join(stem(w) for w in words)))
            n += 1
    con.commit(); con.close()
    return n


def ensure():
    newest = max([p.stat().st_mtime for p in docs_files()] + [SYN.stat().st_mtime if SYN.exists() else 0])
    if not DB.exists() or DB.stat().st_mtime < newest:
        build()
    return sqlite3.connect(DB)


def query_terms(q):
    base = [w for w in toks(q) if w not in STOP and len(w) > 1]
    groups = synonyms()
    terms = []
    for w in base:
        terms.append(w); terms.append(stem(w))
        for g in groups:
            if w in g or stem(w) in {stem(x) for x in g}:
                for x in g:
                    terms.append(x); terms.append(stem(x))
    seen, out = set(), []
    for t in terms:
        if t not in seen and t not in STOP:
            seen.add(t); out.append(t)
    return base, out


def search(q, n=5, typ=None, status=None, per_doc=2):
    """BM25 over heading/tags/body, then: a bonus for covering more of the question's words, historical documents ranked lower,
    and at most `per_doc` chunks per document so one long document cannot fill the whole result."""
    base, terms = query_terms(q)
    if not terms:
        return []
    con = ensure()
    match = " OR ".join(f'"{t}"' for t in terms)
    rows = con.execute(
        "SELECT c.path, c.anchor, c.heading, c.type, c.status, c.updated, c.body, c.doc_id, bm25(fts, 6.0, 4.0, 1.0) AS s "
        "FROM fts JOIN chunks c ON c.id = fts.rowid WHERE fts MATCH ? ORDER BY s LIMIT 80", (match,)).fetchall()
    groups = synonyms()

    def variants(w):
        v = {w, stem(w)}
        for g in groups:
            if w in g or stem(w) in {stem(x) for x in g}:
                v |= g | {stem(x) for x in g}
        return v

    wants = [variants(w) for w in base]
    res = []
    for path, anchor, heading, t, st, upd, body, did, sc in rows:
        if (typ and t != typ) or (status and st != status):
            continue
        have = set(toks(heading + " " + body)); have |= {stem(w) for w in have}
        cover = sum(1 for v in wants if v & have) / max(len(wants), 1)
        res.append((sc * (0.5 + cover) * (0.6 if st == "historical" else 1.0), path, anchor, heading, t, st, upd, body, did))
    res.sort(key=lambda r: r[0])
    out, count = [], {}
    for r in res:
        if count.get(r[1], 0) < per_doc:
            out.append(r); count[r[1]] = count.get(r[1], 0) + 1
    return out[:n]


def snippet(body, base):
    flat = re.sub(r"\s+", " ", body)
    low = flat.lower()
    pos = min([low.find(w) for w in base if low.find(w) >= 0] or [0])
    a = max(0, pos - 80)
    return ("..." if a else "") + flat[a:a + 240] + ("..." if a + 240 < len(flat) else "")


# ---------- commands ----------
def cmd_search(a):
    res = search(" ".join(a.query), a.n, a.type, a.status)
    base, _ = query_terms(" ".join(a.query))
    if not res:
        print("no result; try another keyword or its Indonesian/English equivalent"); return 1
    for i, (s, path, anchor, heading, t, st, upd, body, did) in enumerate(res, 1):
        print(f"{i}. {path}#{anchor}  [{t}, {st}, {upd}]\n   {heading}")
        print("   " + (body if a.full else snippet(body, base)).replace("\n", "\n   ") + "\n")
    return 0


def cmd_get(a):
    ref = a.ref.replace("docs/", "", 1) if a.ref.startswith("docs/") else a.ref
    path, _, anchor = ref.partition("#")
    con = ensure()
    r = con.execute("SELECT heading, body, status, updated FROM chunks WHERE path=? AND anchor=?", (f"docs/{path}", anchor)).fetchone()
    if not r:
        print("no such chunk: " + a.ref); return 1
    print(f"{r[0]}  [{r[2]}, {r[3]}]\n\n{r[1]}")
    return 0


def cmd_status(a):
    print((DOCS / "STATUS.md").read_text()); return 0


def cmd_lint(a):
    errors, warns, ids, anchors = [], [], {}, {}
    files = docs_files()
    parsed = {}
    for p in files:
        fm, body = parse_front(p.read_text())
        rel = str(p.relative_to(ROOT))
        if not fm:
            errors.append(f"{rel}: no front matter"); continue
        for k in REQUIRED:
            if k not in fm:
                errors.append(f"{rel}: front matter lacks '{k}'")
        if fm.get("type") not in TYPES: errors.append(f"{rel}: bad type {fm.get('type')!r}")
        if fm.get("status") not in STATUSES: errors.append(f"{rel}: bad status {fm.get('status')!r}")
        if not re.fullmatch(r"\d{4}-\d\d-\d\d", str(fm.get("updated", ""))): errors.append(f"{rel}: updated must be YYYY-MM-DD")
        if fm.get("id") in ids: errors.append(f"{rel}: duplicate id {fm['id']} (also {ids[fm['id']]})")
        ids[fm.get("id")] = rel
        cs = chunks_of(body, fm.get("title", rel))
        anchors[p] = {a for _, a, _ in cs} | {slug(m) for m in re.findall(r"^#{1,3} (.*)$", body, re.M)}
        for heading, anchor, text in cs:
            w = len(text.split())
            if w > 600: warns.append(f"{rel}#{anchor}: chunk of {w} words (over 600): split it")
        parsed[p] = (fm, body)
        if p.name == "STATUS.md" and len(p.read_text().split("\n")) > 80:
            errors.append(f"{rel}: STATUS.md has more than 80 lines")
        try:
            d = subprocess.run(["git", "log", "-1", "--format=%cs", "--", rel], cwd=ROOT, capture_output=True, text=True).stdout.strip()
            if d and d > str(fm.get("updated", "")) and fm.get("status") != "frozen":
                warns.append(f"{rel}: updated {fm.get('updated')} is older than its last commit {d}")
        except OSError:
            pass
    for p, (fm, body) in parsed.items():
        rel = str(p.relative_to(ROOT))
        plain = re.sub(r"```.*?```", "", body, flags=re.S)
        plain = re.sub(r"`[^`\n]*`", "", plain)
        plain = "\n".join(l for l in plain.split("\n") if not l.startswith(">"))
        for text, target in re.findall(r"\[([^\]]*)\]\(([^)\s]+)\)", plain):
            if re.match(r"(https?:|mailto:)", target):
                continue
            f, _, anc = target.partition("#")
            dest = (p.parent / f).resolve() if f else p
            if f and not dest.exists():
                errors.append(f"{rel}: broken link {target}"); continue
            if anc and dest.suffix == ".md" and dest in anchors and anc not in anchors[dest]:
                errors.append(f"{rel}: anchor not found {target}")
        if p.name not in ("INDEX.md", "LOG.md"):
            for old in set(re.findall(r"V2-[A-Z0-9-]+\.md", "\n".join(l for l in body.split("\n") if not l.startswith(">")))):
                warns.append(f"{rel}: old document name {old}; use the new path (see docs/INDEX.md)")
    for w in warns: print("warning:", w)
    for e in errors: print("ERROR:", e)
    print(f"{len(files)} documents, {len(errors)} errors, {len(warns)} warnings")
    return 1 if errors else 0


def cmd_eval(a):
    if not GOLDEN.exists():
        print("no tools/kb_golden.tsv"); return 1
    ok = tot = 0
    for ln in GOLDEN.read_text().splitlines():
        if not ln.strip() or ln.startswith("#"):
            continue
        q, _, exp = ln.partition("\t")
        want = {x.strip() for x in exp.split(",")}
        got = [r[8] for r in search(q, 3)]
        hit = bool(want & set(got)); tot += 1; ok += hit
        print(("PASS " if hit else "FAIL ") + f"{q!r} -> want {sorted(want)}, got {got}")
    print(f"hit@3: {ok}/{tot} = {100 * ok / max(tot, 1):.0f}%")
    return 0 if tot and ok / tot >= 0.9 else 1


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    s = sub.add_parser("search"); s.add_argument("query", nargs="+"); s.add_argument("-n", type=int, default=5)
    s.add_argument("--type"); s.add_argument("--status"); s.add_argument("--full", action="store_true"); s.set_defaults(f=cmd_search)
    g = sub.add_parser("get"); g.add_argument("ref"); g.set_defaults(f=cmd_get)
    for name, fn in [("status", cmd_status), ("lint", cmd_lint), ("eval", cmd_eval), ("build", lambda a: (print(build(), "chunks"), 0)[1])]:
        sub.add_parser(name).set_defaults(f=fn)
    a = ap.parse_args()
    sys.exit(a.f(a))


if __name__ == "__main__":
    main()
