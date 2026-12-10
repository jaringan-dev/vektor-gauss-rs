-- Local sandbox only (local/vg load-market): the tables the Market and Stock pages read, with the production columns it needs (no raw JSON, no hashes).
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

-- Stock page, tabs Ownership and Seasonality (KSEI and registry reports).
CREATE TABLE IF NOT EXISTS public.ownership_monthly (
    month_end date NOT NULL, ticker text NOT NULL, local_individual numeric, local_institution numeric, foreign_total numeric, detail jsonb,
    holders_count numeric, PRIMARY KEY (ticker, month_end)
);
CREATE TABLE IF NOT EXISTS public.free_float_monthly (
    ticker text NOT NULL, month_end date NOT NULL, holders_sid integer, PRIMARY KEY (ticker, month_end)
);
CREATE TABLE IF NOT EXISTS public.holders_1pct (
    month_end date NOT NULL, ticker text NOT NULL, row_seq integer NOT NULL, investor text, classification text, controller text,
    origin text, scripless bigint, scrip bigint, total bigint, pct numeric, PRIMARY KEY (ticker, month_end, row_seq)
);
GRANT SELECT ON public.ownership_monthly, public.free_float_monthly, public.holders_1pct TO vg_rec_ro;
