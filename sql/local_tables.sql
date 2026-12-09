-- Local sandbox only (local/vg init): the five production tables vg-record and vg-web read, with the same definitions as production
-- (taken from `pg_dump -s` of a database that has the production schema), plus one local helper table for broker names.
-- Never applied to the VPS.
CREATE TABLE public.broker_levels (
    session_date date NOT NULL,
    ticker text NOT NULL,
    side character(1) NOT NULL,
    rank smallint NOT NULL,
    broker_code text NOT NULL,
    broker_name text,
    val numeric,
    vol numeric,
    freq numeric,
    avg_price numeric,
    source text NOT NULL,
    source_tier smallint NOT NULL,
    raw_sha text,
    parser_version text,
    fetched_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT broker_levels_side_check CHECK ((side = ANY (ARRAY['B'::bpchar, 'S'::bpchar])))
);
CREATE TABLE public.index_bars (
    session_date date NOT NULL,
    index_code text NOT NULL,
    prev numeric,
    high numeric,
    low numeric,
    close numeric,
    change numeric,
    num_stock numeric,
    volume numeric,
    value numeric,
    frequency numeric,
    market_capital numeric,
    source text NOT NULL,
    source_tier smallint NOT NULL,
    fetched_at timestamp with time zone DEFAULT now() NOT NULL
);
CREATE TABLE public.price_bars (
    session_date date NOT NULL,
    ticker text NOT NULL,
    prev numeric,
    open numeric,
    first_trade numeric,
    high numeric,
    low numeric,
    close numeric,
    change numeric,
    volume numeric,
    value numeric,
    frequency numeric,
    foreign_buy_vol numeric,
    foreign_sell_vol numeric,
    nonreg_volume numeric,
    nonreg_value numeric,
    nonreg_frequency numeric,
    listed_shares numeric,
    tradable_shares numeric,
    weight_for_index numeric,
    index_individual numeric,
    bid numeric,
    bid_volume numeric,
    offer numeric,
    offer_volume numeric,
    remarks text,
    delisting_date date,
    source text NOT NULL,
    source_tier smallint NOT NULL,
    fetched_at timestamp with time zone DEFAULT now() NOT NULL,
    quality_note text
);
CREATE TABLE public.signal_components (
    session_date date NOT NULL,
    ticker text NOT NULL,
    close numeric,
    atr14 numeric,
    price_chg_5d numeric,
    nff_d0 numeric,
    nff_w1 numeric,
    nff_w2 numeric,
    nff_w3 numeric,
    nff_w4 numeric,
    foreign_consistency_10d smallint,
    vol_surge numeric,
    rs_ihsg_5d numeric,
    rs_ihsg_10d numeric,
    rs_ihsg_20d numeric,
    nonreg_ratio numeric,
    ksei_foreign_trend_3m text,
    ksei_retail_trend_3m text,
    ksei_foreign_d3m numeric,
    ksei_inst_d3m numeric,
    ksei_indiv_d3m numeric,
    quadrant text,
    data_flags text[] DEFAULT '{}'::text[] NOT NULL,
    computed_at timestamp with time zone DEFAULT now() NOT NULL,
    avg_ticket numeric,
    avg_ticket_z numeric,
    bid_offer_imb numeric,
    float_ratio numeric,
    foreign_float_5d numeric,
    disclosure_5d smallint,
    disclosure_20d smallint,
    bkr_foreign_net_d0 numeric,
    bkr_foreign_net_5d numeric,
    bkr_cr3 numeric,
    bkr_foreign_inst_net numeric,
    bkr_dom_retail_net numeric,
    bkr_cr1 numeric,
    bkr_top_buyer text,
    bkr_foreign_net_lo numeric,
    bkr_foreign_net_hi numeric,
    bpi3 numeric,
    bpi5 numeric,
    bpi_overlap3 smallint,
    aggr_haka_share numeric,
    aggr_ratio numeric,
    aggr_coverage numeric,
    retail_net_lo numeric,
    retail_net_hi numeric,
    finst_net_lo numeric,
    finst_net_hi numeric,
    retail_div_state text
);
CREATE TABLE public.trading_calendar (
    session_date date NOT NULL,
    confirmed_by text NOT NULL,
    confirmed_at timestamp with time zone DEFAULT now() NOT NULL
);
ALTER TABLE ONLY public.broker_levels
    ADD CONSTRAINT broker_levels_pkey PRIMARY KEY (session_date, ticker, side, rank);
ALTER TABLE ONLY public.index_bars
    ADD CONSTRAINT index_bars_pkey PRIMARY KEY (session_date, index_code);
ALTER TABLE ONLY public.price_bars
    ADD CONSTRAINT price_bars_pkey PRIMARY KEY (session_date, ticker);
ALTER TABLE ONLY public.signal_components
    ADD CONSTRAINT signal_components_pkey PRIMARY KEY (session_date, ticker);
ALTER TABLE ONLY public.trading_calendar
    ADD CONSTRAINT trading_calendar_pkey PRIMARY KEY (session_date);
CREATE INDEX idx_broker_levels_ticker ON public.broker_levels USING btree (ticker, session_date);
CREATE INDEX idx_index_bars_code_date ON public.index_bars USING btree (index_code, session_date DESC);
CREATE INDEX idx_price_bars_ticker_date ON public.price_bars USING btree (ticker, session_date DESC);
CREATE TABLE public.local_broker_names (broker_code text PRIMARY KEY, broker_name text);
