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
    no_pengumuman text, ticker text, filed_at timestamptz, filed_date date, title text, party text, pdf_url text
);
ALTER TABLE public.disclosure_filings ADD COLUMN IF NOT EXISTS pdf_url text;
CREATE TABLE IF NOT EXISTS public.disclosure_holdings (
    no_pengumuman text, row_seq smallint, ticker text, filed_date date, reporter_name text, is_insider boolean, position text,
    is_controller boolean, shares_before numeric, shares_after numeric, voting_rights_before numeric, voting_rights_after numeric,
    transaction_type text, direction text, shares_qty numeric, price numeric, transaction_date date, purpose text
);
CREATE INDEX IF NOT EXISTS disclosure_holdings_filed ON public.disclosure_holdings (filed_date);
CREATE INDEX IF NOT EXISTS disclosure_filings_ticker_date ON public.disclosure_filings (ticker, filed_date);
CREATE TABLE IF NOT EXISTS public.trading_halts (
    ticker text, filed_at timestamptz, filed_date date, title text, is_halt boolean
);
CREATE TABLE IF NOT EXISTS public.hsc_events (
    ticker text, action text, event_at timestamp, description text
);
GRANT SELECT ON public.tickers, public.price_adj, public.corp_actions, public.corp_events, public.disclosure_filings,
    public.disclosure_holdings, public.trading_halts, public.hsc_events, public.index_bars TO vg_rec_ro;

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

-- System page, tab Pipeline: the last 30 days of the nightly stage log (no error text) and the feed call log. `local/vg load-pipeline` fills them
-- from the VPS, read only. Never applied to the VPS (it has the real tables).
CREATE TABLE IF NOT EXISTS public.run_log (
    run_id bigint PRIMARY KEY, phase text NOT NULL, batch_date date, status text NOT NULL, rows_affected integer,
    started_at timestamptz, finished_at timestamptz
);
CREATE TABLE IF NOT EXISTS public.feed_call_log (
    day date NOT NULL, command text NOT NULL, endpoint text NOT NULL, calls integer NOT NULL, failed integer NOT NULL, updated_at timestamptz
);
GRANT SELECT ON public.run_log, public.feed_call_log TO vg_rec_ro;

-- Stock page, tab Tape: the large trades and the minute flow of a few liquid stocks. `local/vg load-tape` fills them from the VPS, read only.
-- Never applied to the VPS (it has the real tables).
CREATE TABLE IF NOT EXISTS public.trade_tape (
    id bigint PRIMARY KEY, session_date date, tn text, ticker text, side character(1), at time, price numeric, lots numeric, value numeric,
    big boolean, recv_at timestamptz
);
CREATE INDEX IF NOT EXISTS trade_tape_big ON public.trade_tape (ticker, session_date) WHERE big;
CREATE TABLE IF NOT EXISTS public.trade_flow_1m (
    session_date date NOT NULL, ticker text NOT NULL, minute smallint NOT NULL, n_buy integer, n_sell integer, buy_lot numeric, sell_lot numeric,
    buy_val numeric, sell_val numeric, max_val numeric, px_high numeric, px_low numeric, updated_at timestamptz, px_open numeric, open_tn text,
    px_close numeric, close_tn text, PRIMARY KEY (ticker, session_date, minute)
);
GRANT SELECT ON public.trade_tape, public.trade_flow_1m TO vg_rec_ro;

-- Stock page, tab Financials: the quarterly statements of a few liquid stocks. `local/vg load-financials` fills them from the VPS, read only.
-- Never applied to the VPS (it has the real table).
CREATE TABLE IF NOT EXISTS public.financial_statements (
    ticker text NOT NULL, report_type text NOT NULL, period text NOT NULL, year smallint, quarter smallint, label text, data jsonb
);
CREATE INDEX IF NOT EXISTS financial_statements_ticker ON public.financial_statements (ticker, period, year, quarter);
GRANT SELECT ON public.financial_statements TO vg_rec_ro;
