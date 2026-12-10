-- Local sandbox only (local/vg init): daily net flow per broker per ticker, same definition as production minus the two columns the pages never read (fetched_at, raw_sha).
CREATE TABLE public.broker_flows_full (
    session_date date NOT NULL,
    ticker text NOT NULL,
    broker_code text NOT NULL,
    side_flag text,
    buy_val numeric,
    sell_val numeric,
    buy_vol numeric,
    sell_vol numeric,
    PRIMARY KEY (ticker, session_date, broker_code)
);
CREATE INDEX broker_flows_full_broker ON public.broker_flows_full (broker_code, session_date);
CREATE INDEX broker_flows_full_day ON public.broker_flows_full (session_date);
GRANT SELECT ON public.broker_flows_full TO vg_rec_ro;
