-- Local sandbox only (local/vg load-market): the tables the Market page reads, with the production columns it needs (no raw JSON, no hashes).
-- Filled from the v1 export (docs/spec/V1-DATA.md). `sync` does not refresh them: export again and run load-market. Never applied to the VPS.
CREATE TABLE IF NOT EXISTS public.tickers (
    ticker text PRIMARY KEY, name text, sector text, sub_sector text, listing_board text, first_seen date, last_seen date
);
CREATE TABLE IF NOT EXISTS public.price_adj (
    session_date date NOT NULL, ticker text NOT NULL, split_factor numeric, total_factor numeric, PRIMARY KEY (ticker, session_date)
);
CREATE TABLE IF NOT EXISTS public.corp_actions (
    ticker text NOT NULL, ex_date date NOT NULL, type text NOT NULL, exercise_ratio text, proceed_ratio text, source text
);
CREATE TABLE IF NOT EXISTS public.corp_events (
    no_pengumuman text, ticker text, announced_date date, event_type text, title text
);
CREATE TABLE IF NOT EXISTS public.disclosure_filings (
    no_pengumuman text, ticker text, filed_at timestamptz, filed_date date, title text, party text
);
CREATE INDEX IF NOT EXISTS disclosure_filings_ticker_date ON public.disclosure_filings (ticker, filed_date);
CREATE TABLE IF NOT EXISTS public.trading_halts (
    ticker text, filed_at timestamptz, filed_date date, title text, is_halt boolean
);
CREATE TABLE IF NOT EXISTS public.hsc_events (
    ticker text, action text, event_at timestamp, description text
);
GRANT SELECT ON public.tickers, public.price_adj, public.corp_actions, public.corp_events, public.disclosure_filings,
    public.trading_halts, public.hsc_events, public.index_bars TO vg_rec_ro;
