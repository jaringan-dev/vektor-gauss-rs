-- Read-only export for parity/tags_real.py: everything compute_day reads for the 20 newest sessions that have signal_components
-- (window: 45 trading days). Run with: psql -X -q -At -v ON_ERROR_STOP=1. Text (TSV) with \N for NULL. Keep it out of the repository.
BEGIN TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY;
SET LOCAL ROLE vg_ro;
SET LOCAL statement_timeout = '120s';
SELECT (array_agg(DISTINCT session_date ORDER BY session_date DESC))[20] AS s_lo, max(session_date) AS smax FROM signal_components \gset
SELECT session_date AS d_lo FROM (SELECT session_date FROM trading_calendar WHERE session_date <= :'smax' ORDER BY 1 DESC LIMIT 45) x ORDER BY 1 LIMIT 1 \gset
\echo #window
\echo :s_lo :smax :d_lo
\echo #cal
COPY (SELECT session_date FROM trading_calendar WHERE session_date BETWEEN :'d_lo' AND :'smax' ORDER BY 1) TO STDOUT;
\echo #price
COPY (SELECT session_date, ticker, close, prev, high, low, volume, value, foreign_buy_vol, foreign_sell_vol, nonreg_value, frequency, bid_volume, offer_volume, tradable_shares, listed_shares, source_tier FROM price_bars WHERE session_date BETWEEN :'d_lo' AND :'smax') TO STDOUT;
\echo #ihsg
COPY (SELECT session_date, close FROM index_bars WHERE index_code = 'COMPOSITE' AND session_date BETWEEN :'d_lo' AND :'smax') TO STDOUT;
\echo #corp
COPY (SELECT ticker, ex_date, ratio, notes FROM corp_actions WHERE type = 'share_count_change' AND ex_date > :'d_lo' AND ex_date <= :'smax') TO STDOUT;
\echo #flows
COPY (SELECT session_date, ticker, broker_code, side_flag, net_val, buy_val, buy_freq, sell_val FROM broker_flows WHERE session_date BETWEEN :'s_lo' AND :'smax') TO STDOUT;
\echo #fsum
COPY (SELECT ticker, session_date, COALESCE(SUM(net_val) FILTER (WHERE side_flag = 'F'), 0) FROM broker_flows WHERE session_date BETWEEN :'d_lo' AND :'smax' GROUP BY 1, 2) TO STDOUT;
\echo #levels
COPY (SELECT session_date, ticker, side, broker_code, val FROM broker_levels WHERE session_date BETWEEN :'s_lo' AND :'smax') TO STDOUT;
\echo #inv
COPY (SELECT session_date, ticker, broker_code, cum_net_val FROM broker_inventory WHERE session_date BETWEEN :'d_lo' AND :'smax') TO STDOUT;
\echo #ownership
COPY (SELECT ticker, month_end, detail, local_individual, local_institution, foreign_total, (detail->>'scripless_pct')::float8, fetched_at FROM ownership_monthly WHERE month_end >= :'d_lo'::date - 200) TO STDOUT;
\echo #freefloat
COPY (SELECT ticker, month_end, free_float_shares, consistent, first_announced_at FROM free_float_monthly WHERE month_end >= :'d_lo'::date - 200) TO STDOUT;
\echo #dfil
COPY (SELECT ticker, filed_date FROM disclosure_filings WHERE filed_date BETWEEN :'d_lo' AND :'smax') TO STDOUT;
\echo #dhold
COPY (SELECT filed_date, ticker, is_insider, direction, shares_before, shares_after, purpose, transaction_type FROM disclosure_holdings WHERE filed_date BETWEEN :'s_lo' AND :'smax') TO STDOUT;
\echo #stored
COPY (SELECT session_date, ticker, close, atr14, price_chg_5d, nff_d0, nff_w1, nff_w2, nff_w3, nff_w4, foreign_consistency_10d, vol_surge, rs_ihsg_5d, rs_ihsg_10d, rs_ihsg_20d, nonreg_ratio, ksei_foreign_trend_3m, ksei_retail_trend_3m, quadrant, data_flags, ksei_foreign_d3m, ksei_inst_d3m, ksei_indiv_d3m, avg_ticket, avg_ticket_z, bid_offer_imb, float_ratio, foreign_float_5d, disclosure_5d, disclosure_20d, bkr_foreign_net_d0, bkr_foreign_net_5d, bkr_cr3, bkr_foreign_inst_net, bkr_dom_retail_net, bkr_cr1, bkr_top_buyer, bkr_foreign_net_lo, bkr_foreign_net_hi, bpi3, bpi5, bpi_overlap3, aggr_haka_share, aggr_ratio, aggr_coverage, retail_net_lo, retail_net_hi, finst_net_lo, finst_net_hi, retail_div_state FROM signal_components WHERE session_date BETWEEN :'s_lo' AND :'smax') TO STDOUT;
\echo #tags
COPY (SELECT session_date, ticker, tag FROM signal_log WHERE session_date BETWEEN :'s_lo' AND :'smax') TO STDOUT;
\echo #end
ROLLBACK;
