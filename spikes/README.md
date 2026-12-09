# spikes

Closed experiments (own Cargo workspaces, not part of the main workspace). `target/` here is large and safe to delete (`cargo clean`).

| Folder | Result |
|---|---|
| `idx` | IDX site from Rust: blocked by Cloudflare (403). The data feed stays in Python. |
| `pdf` | disclosure PDFs with `pdf-extract`: matched Python on 2 samples. `compare.py` compares with `pdfplumber`. |
