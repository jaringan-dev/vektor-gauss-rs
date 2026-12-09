"""Run both parsers on the given PDFs and list every differing field.
    PYTHONPATH=<vektor-gauss-idx>/src python3 compare.py file.pdf ...      (needs pdfplumber; build first with cargo build)
"""
import json, subprocess, sys
from dataclasses import asdict
from pathlib import Path
from vg.sources.disclosure_pdf import parse_disclosure_pdf

paths = sys.argv[1:]
rust = json.loads(subprocess.check_output([str(Path(__file__).parent / "target/debug/spike-pdf"), *paths]))
total = diffs = 0
for path, r in zip(paths, rust):
    p = asdict(parse_disclosure_pdf(Path(path).read_bytes()))
    pairs = [("header", p["header"], r["header"])]
    if len(p["transactions"]) != len(r["transactions"]):
        diffs += 1
        print(f"{Path(path).name}: rows python={len(p['transactions'])} rust={len(r['transactions'])}")
    pairs += [(f"row{i}", a, b) for i, (a, b) in enumerate(zip(p["transactions"], r["transactions"]))]
    for where, a, b in pairs:
        for key, value in a.items():
            value = value.isoformat() if hasattr(value, "isoformat") else value
            total += 1
            if value != b.get(key):
                diffs += 1
                print(f"{Path(path).name} {where}.{key}: python={value!r} rust={b.get(key)!r}")
    print(f"{Path(path).name}: rows={len(p['transactions'])}")
print(f"fields={total} differences={diffs}")
