//! Watch-only multi-chain crypto portfolio engine (Solana, Ethereum/Base/Arbitrum/Polygon/Optimism,
//! Bitcoin). Strictly read-only: only public addresses are ever read, no private keys or seed
//! phrases are ever accepted or stored, and all traffic goes through WinHTTP HTTPS (inheriting
//! any active VPN or Windows System Proxy).
use crate::web;
use serde_json::{json, Value};
use smooth_core::config::{WalletAccount, WalletChain, WalletCurrency};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TokenHolding {
    pub wallet_id: String,
    pub chain: WalletChain,
    pub symbol: String,
    pub name: String,
    pub amount: f64,
    pub price_eur: f64,
    pub price_usd: f64,
    pub change_24h: f64,
}

impl TokenHolding {
    pub fn value(&self, cur: WalletCurrency) -> f64 {
        self.amount
            * match cur {
                WalletCurrency::Eur => self.price_eur,
                WalletCurrency::Usd => self.price_usd,
            }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TxItem {
    pub wallet_id: String,
    pub chain: WalletChain,
    pub hash: String,
    pub summary: String,
    pub delta: String,
    pub incoming: Option<bool>,
    pub timestamp: i64,
    pub confirmed: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WalletBalance {
    pub wallet_id: String,
    pub total_eur: f64,
    pub total_usd: f64,
    pub native_amount: f64,
    pub native_symbol: String,
    pub ok: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Portfolio {
    pub holdings: Vec<TokenHolding>,
    pub activity: Vec<TxItem>,
    pub by_wallet: HashMap<String, WalletBalance>,
    /// 24-point normalized/EUR portfolio history curve for the hero sparkline.
    pub sparkline: Vec<f32>,
    pub total_eur: f64,
    pub total_usd: f64,
    pub change_eur: f64,
    pub change_usd: f64,
    pub change_pct: f64,
    pub updated_at: Option<Instant>,
}

impl Portfolio {
    pub fn total(&self, cur: WalletCurrency, filter_wallet: Option<&str>) -> (f64, f64, f64) {
        if filter_wallet.is_none() {
            let tot = match cur {
                WalletCurrency::Eur => self.total_eur,
                WalletCurrency::Usd => self.total_usd,
            };
            let ch = match cur {
                WalletCurrency::Eur => self.change_eur,
                WalletCurrency::Usd => self.change_usd,
            };
            return (tot, ch, self.change_pct);
        }
        let wid = filter_wallet.unwrap_or("");
        let mut tot = 0.0;
        let mut prev = 0.0;
        for h in self.holdings.iter().filter(|h| h.wallet_id == wid) {
            let v = h.value(cur);
            tot += v;
            let denom = 1.0 + h.change_24h / 100.0;
            prev += if denom > 0.05 { v / denom } else { v };
        }
        let ch = tot - prev;
        let pct = if prev > 0.0001 { (ch / prev) * 100.0 } else { 0.0 };
        (tot, ch, pct)
    }
}

// ---------------------------------------------------------------------------
// Address auto-detection, validation, formatting & explorer URLs
// ---------------------------------------------------------------------------

const BASE58_CHARS: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";

pub fn detect_chain(raw: &str) -> Option<WalletChain> {
    let s = raw.trim();
    if s.len() == 42 && (s.starts_with("0x") || s.starts_with("0X")) && s[2..].bytes().all(|b| b.is_ascii_hexdigit()) {
        return Some(WalletChain::Ethereum);
    }
    let low = s.to_ascii_lowercase();
    if (low.starts_with("bc1") && (42..=62).contains(&s.len()) && low[3..].bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
        || ((s.starts_with('1') || s.starts_with('3')) && (26..=35).contains(&s.len()) && s.bytes().all(|b| BASE58_CHARS.contains(&b)))
    {
        return Some(WalletChain::Bitcoin);
    }
    if (32..=44).contains(&s.len()) && s.bytes().all(|b| BASE58_CHARS.contains(&b)) {
        return Some(WalletChain::Solana);
    }
    None
}

pub fn validate_address(chain: WalletChain, raw: &str) -> bool {
    let s = raw.trim();
    match chain {
        WalletChain::Ethereum | WalletChain::Base | WalletChain::Arbitrum | WalletChain::Polygon | WalletChain::Optimism => {
            s.len() == 42 && (s.starts_with("0x") || s.starts_with("0X")) && s[2..].bytes().all(|b| b.is_ascii_hexdigit())
        }
        WalletChain::Bitcoin => {
            let low = s.to_ascii_lowercase();
            (low.starts_with("bc1") && (42..=62).contains(&s.len()) && low[3..].bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
                || ((s.starts_with('1') || s.starts_with('3')) && (26..=35).contains(&s.len()) && s.bytes().all(|b| BASE58_CHARS.contains(&b)))
        }
        WalletChain::Solana => (32..=44).contains(&s.len()) && s.bytes().all(|b| BASE58_CHARS.contains(&b)),
    }
}

pub fn short_address(addr: &str) -> String {
    let s = addr.trim();
    if s.len() <= 12 {
        return s.to_string();
    }
    format!("{}…{}", &s[..6], &s[s.len() - 4..])
}

pub fn explorer_tx_url(chain: WalletChain, hash: &str) -> String {
    match chain {
        WalletChain::Solana => format!("https://solscan.io/tx/{hash}"),
        WalletChain::Ethereum => format!("https://etherscan.io/tx/{hash}"),
        WalletChain::Base => format!("https://basescan.org/tx/{hash}"),
        WalletChain::Arbitrum => format!("https://arbiscan.io/tx/{hash}"),
        WalletChain::Polygon => format!("https://polygonscan.com/tx/{hash}"),
        WalletChain::Optimism => format!("https://optimistic.etherscan.io/tx/{hash}"),
        WalletChain::Bitcoin => format!("https://mempool.space/tx/{hash}"),
    }
}

pub fn explorer_addr_url(chain: WalletChain, addr: &str) -> String {
    match chain {
        WalletChain::Solana => format!("https://solscan.io/account/{addr}"),
        WalletChain::Ethereum => format!("https://etherscan.io/address/{addr}"),
        WalletChain::Base => format!("https://basescan.org/address/{addr}"),
        WalletChain::Arbitrum => format!("https://arbiscan.io/address/{addr}"),
        WalletChain::Polygon => format!("https://polygonscan.com/address/{addr}"),
        WalletChain::Optimism => format!("https://optimistic.etherscan.io/address/{addr}"),
        WalletChain::Bitcoin => format!("https://mempool.space/address/{addr}"),
    }
}

// ---------------------------------------------------------------------------
// Spot prices + 24h changes + sparkline cache (60s TTL, zero API key required)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
struct PriceInfo {
    eur: f64,
    usd: f64,
    change_24h: f64,
}

#[derive(Clone, Debug)]
struct PriceCache {
    fetched: Instant,
    prices: HashMap<String, PriceInfo>,
    /// 24-point normalized BTC/ETH/SOL sparklines by symbol.
    sparks: HashMap<String, Vec<f32>>,
}

fn price_cache() -> &'static Mutex<Option<PriceCache>> {
    static CACHE: OnceLock<Mutex<Option<PriceCache>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

const COINGECKO_IDS: &[(&str, &str)] = &[
    ("SOL", "solana"),
    ("ETH", "ethereum"),
    ("WETH", "ethereum"),
    ("BTC", "bitcoin"),
    ("WBTC", "wrapped-bitcoin"),
    ("USDC", "usd-coin"),
    ("USDT", "tether"),
    ("POL", "polygon-ecosystem-token"),
    ("ARB", "arbitrum"),
    ("OP", "optimism"),
    ("JUP", "jupiter-exchange-solana"),
    ("BONK", "bonk"),
    ("LINK", "chainlink"),
    ("AAVE", "aave"),
    ("MSOL", "msol"),
    ("JITOSOL", "jito-staked-sol"),
];

fn fetch_sparkline_binance(pair: &str) -> Option<Vec<f32>> {
    let url = format!("https://api.binance.com/api/v3/klines?symbol={pair}&interval=1h&limit=24");
    let raw = web::get_limited(&url, 128 * 1024).ok()?;
    let arr: Vec<Value> = serde_json::from_str(&raw).ok()?;
    let vals: Vec<f32> = arr.iter().filter_map(|row| row.get(4)?.as_str()?.parse::<f32>().ok()).collect();
    (vals.len() >= 4).then_some(vals)
}

fn get_prices(force: bool) -> (HashMap<String, PriceInfo>, HashMap<String, Vec<f32>>) {
    if !force {
        if let Ok(guard) = price_cache().lock() {
            if let Some(ref c) = *guard {
                if c.fetched.elapsed() < Duration::from_secs(60) && !c.prices.is_empty() {
                    return (c.prices.clone(), c.sparks.clone());
                }
            }
        }
    }

    let mut prices = HashMap::new();
    // Stablecoin fallback defaults in case CoinGecko rate-limits momentarily.
    prices.insert("USDC".into(), PriceInfo { eur: 0.92, usd: 1.0, change_24h: 0.0 });
    prices.insert("USDT".into(), PriceInfo { eur: 0.92, usd: 1.0, change_24h: 0.0 });

    let ids = "solana,ethereum,bitcoin,wrapped-bitcoin,usd-coin,tether,polygon-ecosystem-token,arbitrum,optimism,jupiter-exchange-solana,bonk,chainlink,aave,msol,jito-staked-sol";
    let url = format!("https://api.coingecko.com/api/v3/simple/price?ids={ids}&vs_currencies=eur,usd&include_24hr_change=true");
    if let Ok(raw) = web::get_limited(&url, 128 * 1024) {
        if let Ok(v) = serde_json::from_str::<Value>(&raw) {
            for &(sym, cg_id) in COINGECKO_IDS {
                if let Some(obj) = v.get(cg_id) {
                    let eur = obj.get("eur").and_then(Value::as_f64).unwrap_or(0.0);
                    let usd = obj.get("usd").and_then(Value::as_f64).unwrap_or(0.0);
                    let ch = obj.get("eur_24h_change").or_else(|| obj.get("usd_24h_change")).and_then(Value::as_f64).unwrap_or(0.0);
                    if eur > 0.0 || usd > 0.0 {
                        prices.insert(sym.into(), PriceInfo { eur, usd, change_24h: ch });
                    }
                }
            }
        }
    }

    let mut sparks = HashMap::new();
    for (sym, pair) in [("SOL", "SOLUSDT"), ("ETH", "ETHUSDT"), ("BTC", "BTCUSDT")] {
        if let Some(s) = fetch_sparkline_binance(pair) {
            sparks.insert(sym.into(), s);
        }
    }

    if let Ok(mut guard) = price_cache().lock() {
        *guard = Some(PriceCache { fetched: Instant::now(), prices: prices.clone(), sparks: sparks.clone() });
    }
    (prices, sparks)
}

fn price_of(prices: &HashMap<String, PriceInfo>, sym: &str) -> PriceInfo {
    prices.get(&sym.to_ascii_uppercase()).cloned().unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Hex & unit helpers
// ---------------------------------------------------------------------------

pub fn parse_hex_u128(raw: &str) -> u128 {
    let s = raw.trim().strip_prefix("0x").or_else(|| raw.trim().strip_prefix("0X")).unwrap_or(raw.trim());
    let trimmed = s.trim_start_matches('0');
    if trimmed.is_empty() {
        return 0;
    }
    let tail = if trimmed.len() > 32 { &trimmed[trimmed.len() - 32..] } else { trimmed };
    u128::from_str_radix(tail, 16).unwrap_or(0)
}

fn scale_units(raw: u128, decimals: u32) -> f64 {
    (raw as f64) / 10f64.powi(decimals as i32)
}

// ---------------------------------------------------------------------------
// Solana RPC backend
// ---------------------------------------------------------------------------

const DEFAULT_SOL_RPCS: &[&str] = &["https://solana-rpc.publicnode.com", "https://api.mainnet-beta.solana.com"];

fn post_solana(custom_rpc: &str, body: &str) -> Option<String> {
    if custom_rpc.starts_with("https://") {
        if let Ok(r) = web::post_json(custom_rpc, body) {
            return Some(r);
        }
    }
    for &rpc in DEFAULT_SOL_RPCS {
        if let Ok(r) = web::post_json(rpc, body) {
            return Some(r);
        }
    }
    None
}

const SOL_MINTS: &[(&str, &str, &str)] = &[
    ("EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v", "USDC", "USD Coin"),
    ("Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB", "USDT", "Tether USD"),
    ("JUPyiwrYJFskUPiHa7hkeR8VUtAeFoSYbKedZNsDvCN", "JUP", "Jupiter"),
    ("DezXAZ8z7PnrnRJjz3wXBoRgixCa6xjnB7YaB1pPB263", "BONK", "Bonk"),
    ("EKpQGSJtjMFqKZ9KQanSqYXRcF8fBopzLHYxdM65zcjm", "WIF", "dogwifhat"),
    ("HZ1JovNiVvGrGNiiYvEozEVgZ58xaU3RKwX8eACQBCt3", "PYTH", "Pyth Network"),
    ("4k3Dyjzvzp8eMZWUXbBCjEvwSkkk59S5iCNLY3QrkX6R", "RAY", "Raydium"),
    ("mSoLzYCxHdYgdzU16g5QSh3i5K3z3KZK7ytfqcJm7So", "MSOL", "Marinade SOL"),
    ("J1toso1uCk3RLmjorhTtrVwY9HJ7X8V9yYac6Y7kGCPn", "JITOSOL", "Jito Staked SOL"),
];

fn fetch_solana(w: &WalletAccount, prices: &HashMap<String, PriceInfo>) -> (Vec<TokenHolding>, Vec<TxItem>, WalletBalance) {
    let mut holdings = Vec::new();
    let mut activity = Vec::new();
    let mut ok = false;
    let mut native_sol = 0.0;

    // 1. Native SOL balance.
    let req = json!({"jsonrpc":"2.0","id":1,"method":"getBalance","params":[w.address.trim()]}).to_string();
    if let Some(raw) = post_solana(&w.rpc, &req) {
        if let Ok(v) = serde_json::from_str::<Value>(&raw) {
            if let Some(lamports) = v.pointer("/result/value").and_then(Value::as_u64) {
                ok = true;
                native_sol = lamports as f64 / 1e9;
                let p = price_of(prices, "SOL");
                holdings.push(TokenHolding {
                    wallet_id: w.id.clone(),
                    chain: WalletChain::Solana,
                    symbol: "SOL".into(),
                    name: "Solana".into(),
                    amount: native_sol,
                    price_eur: p.eur,
                    price_usd: p.usd,
                    change_24h: p.change_24h,
                });
            }
        }
    }

    // 2. SPL tokens.
    let tok_req = json!({
        "jsonrpc":"2.0","id":2,"method":"getTokenAccountsByOwner",
        "params":[w.address.trim(), {"programId":"TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA"}, {"encoding":"jsonParsed"}]
    })
    .to_string();
    if let Some(raw) = post_solana(&w.rpc, &tok_req) {
        if let Ok(v) = serde_json::from_str::<Value>(&raw) {
            if let Some(arr) = v.pointer("/result/value").and_then(Value::as_array) {
                for acc in arr {
                    let info = acc.pointer("/account/data/parsed/info");
                    let mint = info.and_then(|i| i.get("mint")).and_then(Value::as_str).unwrap_or("");
                    let amount = info.and_then(|i| i.pointer("/tokenAmount/uiAmount")).and_then(Value::as_f64).unwrap_or(0.0);
                    if amount <= 0.000001 {
                        continue;
                    }
                    if let Some(&(_, sym, name)) = SOL_MINTS.iter().find(|&&(m, _, _)| m == mint) {
                        let p = price_of(prices, sym);
                        holdings.push(TokenHolding {
                            wallet_id: w.id.clone(),
                            chain: WalletChain::Solana,
                            symbol: sym.into(),
                            name: name.into(),
                            amount,
                            price_eur: p.eur,
                            price_usd: p.usd,
                            change_24h: p.change_24h,
                        });
                    }
                }
            }
        }
    }

    // 3. Recent signatures.
    let sig_req = json!({"jsonrpc":"2.0","id":3,"method":"getSignaturesForAddress","params":[w.address.trim(), {"limit":6}]}).to_string();
    if let Some(raw) = post_solana(&w.rpc, &sig_req) {
        if let Ok(v) = serde_json::from_str::<Value>(&raw) {
            if let Some(arr) = v.pointer("/result").and_then(Value::as_array) {
                for s in arr {
                    let sig = s.get("signature").and_then(Value::as_str).unwrap_or("");
                    if sig.is_empty() {
                        continue;
                    }
                    let ts = s.get("blockTime").and_then(Value::as_i64).unwrap_or(0);
                    let err = s.get("err").is_some_and(|e| !e.is_null());
                    activity.push(TxItem {
                        wallet_id: w.id.clone(),
                        chain: WalletChain::Solana,
                        hash: sig.to_string(),
                        summary: format!("Solana · {}", short_address(sig)),
                        delta: if err { "Failed".into() } else { "SOL tx".into() },
                        incoming: if err { Some(false) } else { None },
                        timestamp: ts,
                        confirmed: !err,
                    });
                }
            }
        }
    }

    let total_eur: f64 = holdings.iter().map(|h| h.amount * h.price_eur).sum();
    let total_usd: f64 = holdings.iter().map(|h| h.amount * h.price_usd).sum();
    let bal = WalletBalance { wallet_id: w.id.clone(), total_eur, total_usd, native_amount: native_sol, native_symbol: "SOL".into(), ok };
    (holdings, activity, bal)
}

// ---------------------------------------------------------------------------
// EVM RPC backend (Ethereum, Base, Arbitrum, Polygon, Optimism)
// ---------------------------------------------------------------------------

fn default_evm_rpc(chain: WalletChain) -> &'static str {
    match chain {
        WalletChain::Ethereum => "https://ethereum-rpc.publicnode.com",
        WalletChain::Base => "https://base-rpc.publicnode.com",
        WalletChain::Arbitrum => "https://arbitrum-one-rpc.publicnode.com",
        WalletChain::Polygon => "https://polygon-bor-rpc.publicnode.com",
        WalletChain::Optimism => "https://optimism-rpc.publicnode.com",
        _ => "https://ethereum-rpc.publicnode.com",
    }
}

fn evm_native_asset(chain: WalletChain) -> (&'static str, &'static str) {
    match chain {
        WalletChain::Polygon => ("POL", "Polygon"),
        _ => ("ETH", "Ethereum"),
    }
}

fn evm_tokens(chain: WalletChain) -> &'static [(&'static str, &'static str, &'static str, u32)] {
    match chain {
        WalletChain::Ethereum => &[
            ("0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48", "USDC", "USD Coin", 6),
            ("0xdAC17F958D2ee523a2206206994597C13D831ec7", "USDT", "Tether USD", 6),
            ("0x2260FAC5E5542a773Aa44fBCfeDf7C193bc2C599", "WBTC", "Wrapped Bitcoin", 8),
            ("0x514910771AF9Ca656af840dff83E8264EcF986CA", "LINK", "Chainlink", 18),
            ("0x7Fc66500c84A76Ad7e9c93437bFc5Ac33E2DDaE9", "AAVE", "Aave", 18),
        ],
        WalletChain::Base => &[("0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913", "USDC", "USD Coin", 6), ("0x4200000000000000000000000000000000000006", "WETH", "Wrapped Ether", 18)],
        WalletChain::Arbitrum => &[
            ("0xaf88d065e77c8cC2239327C5EDb3A432268e5831", "USDC", "USD Coin", 6),
            ("0xFd086bC7CD5C481DCC9C85ebE478A1C0b69FCbb9", "USDT", "Tether USD", 6),
            ("0x912CE59144191C1204E64559FE8253a0e49E6548", "ARB", "Arbitrum", 18),
        ],
        WalletChain::Polygon => &[("0x3c499c542cEF5E3811e1192ce70d8cC03d5c3359", "USDC", "USD Coin", 6), ("0xc2132D05D31c914a87C6611C10748AEb04B58e8F", "USDT", "Tether USD", 6)],
        WalletChain::Optimism => &[("0x0b2C639c533813f4Aa9D7837CAf62653d097Ff85", "USDC", "USD Coin", 6), ("0x4200000000000000000000000000000000000042", "OP", "Optimism", 18)],
        _ => &[],
    }
}

fn fetch_evm(w: &WalletAccount, prices: &HashMap<String, PriceInfo>) -> (Vec<TokenHolding>, Vec<TxItem>, WalletBalance) {
    let rpc = if w.rpc.starts_with("https://") { w.rpc.as_str() } else { default_evm_rpc(w.chain) };
    let addr = w.address.trim();
    let addr_hex = addr.strip_prefix("0x").or_else(|| addr.strip_prefix("0X")).unwrap_or(addr).to_ascii_lowercase();
    let (nat_sym, nat_name) = evm_native_asset(w.chain);

    // Batch native balance + ERC-20 `balanceOf(address)` into a single JSON-RPC HTTP request!
    let mut batch = vec![json!({"jsonrpc":"2.0","id":1,"method":"eth_getBalance","params":[addr, "latest"]})];
    let tokens = evm_tokens(w.chain);
    let call_data = format!("0x70a08231{:0>64}", addr_hex);
    for (idx, &(contract, _, _, _)) in tokens.iter().enumerate() {
        batch.push(json!({"jsonrpc":"2.0","id": idx + 2,"method":"eth_call","params":[{"to":contract,"data":call_data}, "latest"]}));
    }

    let mut holdings = Vec::new();
    let mut ok = false;
    let mut native_amt = 0.0;

    if let Ok(raw) = web::post_json(rpc, &Value::Array(batch).to_string()) {
        if let Ok(resps) = serde_json::from_str::<Vec<Value>>(&raw) {
            for r in resps {
                let id = r.get("id").and_then(Value::as_u64).unwrap_or(0);
                let Some(hex_val) = r.get("result").and_then(Value::as_str) else { continue };
                if id == 1 {
                    ok = true;
                    native_amt = scale_units(parse_hex_u128(hex_val), 18);
                    let p = price_of(prices, nat_sym);
                    holdings.push(TokenHolding {
                        wallet_id: w.id.clone(),
                        chain: w.chain,
                        symbol: nat_sym.into(),
                        name: nat_name.into(),
                        amount: native_amt,
                        price_eur: p.eur,
                        price_usd: p.usd,
                        change_24h: p.change_24h,
                    });
                } else if id >= 2 {
                    if let Some(&(_, sym, name, dec)) = tokens.get((id - 2) as usize) {
                        let amt = scale_units(parse_hex_u128(hex_val), dec);
                        if amt > 0.0001 {
                            let p = price_of(prices, sym);
                            holdings.push(TokenHolding {
                                wallet_id: w.id.clone(),
                                chain: w.chain,
                                symbol: sym.into(),
                                name: name.into(),
                                amount: amt,
                                price_eur: p.eur,
                                price_usd: p.usd,
                                change_24h: p.change_24h,
                            });
                        }
                    }
                }
            }
        }
    }

    let total_eur: f64 = holdings.iter().map(|h| h.amount * h.price_eur).sum();
    let total_usd: f64 = holdings.iter().map(|h| h.amount * h.price_usd).sum();
    let bal = WalletBalance { wallet_id: w.id.clone(), total_eur, total_usd, native_amount: native_amt, native_symbol: nat_sym.into(), ok };
    (holdings, Vec::new(), bal)
}

// ---------------------------------------------------------------------------
// Bitcoin backend (mempool.space public REST API)
// ---------------------------------------------------------------------------

fn parse_btc_tx_delta(tx: &Value, addr: &str) -> i64 {
    let mut delta = 0i64;
    if let Some(vout) = tx.get("vout").and_then(Value::as_array) {
        for o in vout {
            if o.get("scriptpubkey_address").and_then(Value::as_str).is_some_and(|a| a.eq_ignore_ascii_case(addr)) {
                delta += o.get("value").and_then(Value::as_i64).unwrap_or(0);
            }
        }
    }
    if let Some(vin) = tx.get("vin").and_then(Value::as_array) {
        for i in vin {
            if i.pointer("/prevout/scriptpubkey_address").and_then(Value::as_str).is_some_and(|a| a.eq_ignore_ascii_case(addr)) {
                delta -= i.pointer("/prevout/value").and_then(Value::as_i64).unwrap_or(0);
            }
        }
    }
    delta
}

fn fetch_bitcoin(w: &WalletAccount, prices: &HashMap<String, PriceInfo>) -> (Vec<TokenHolding>, Vec<TxItem>, WalletBalance) {
    let addr = w.address.trim();
    let mut holdings = Vec::new();
    let mut activity = Vec::new();
    let mut ok = false;
    let mut btc = 0.0;

    let info_url = format!("https://mempool.space/api/address/{addr}");
    if let Ok(raw) = web::get_limited(&info_url, 128 * 1024) {
        if let Ok(v) = serde_json::from_str::<Value>(&raw) {
            let funded = v.pointer("/chain_stats/funded_txo_sum").and_then(Value::as_i64).unwrap_or(0) + v.pointer("/mempool_stats/funded_txo_sum").and_then(Value::as_i64).unwrap_or(0);
            let spent = v.pointer("/chain_stats/spent_txo_sum").and_then(Value::as_i64).unwrap_or(0) + v.pointer("/mempool_stats/spent_txo_sum").and_then(Value::as_i64).unwrap_or(0);
            ok = true;
            btc = ((funded - spent).max(0) as f64) / 1e8;
            let p = price_of(prices, "BTC");
            holdings.push(TokenHolding {
                wallet_id: w.id.clone(),
                chain: WalletChain::Bitcoin,
                symbol: "BTC".into(),
                name: "Bitcoin".into(),
                amount: btc,
                price_eur: p.eur,
                price_usd: p.usd,
                change_24h: p.change_24h,
            });
        }
    }

    let txs_url = format!("https://mempool.space/api/address/{addr}/txs");
    if let Ok(raw) = web::get_limited(&txs_url, 256 * 1024) {
        if let Ok(arr) = serde_json::from_str::<Vec<Value>>(&raw) {
            for tx in arr.into_iter().take(6) {
                let hash = tx.get("txid").and_then(Value::as_str).unwrap_or("");
                if hash.is_empty() {
                    continue;
                }
                let sats = parse_btc_tx_delta(&tx, addr);
                let amt = (sats.abs() as f64) / 1e8;
                let incoming = sats >= 0;
                let confirmed = tx.pointer("/status/confirmed").and_then(Value::as_bool).unwrap_or(false);
                let ts = tx.pointer("/status/block_time").and_then(Value::as_i64).unwrap_or(0);
                activity.push(TxItem {
                    wallet_id: w.id.clone(),
                    chain: WalletChain::Bitcoin,
                    hash: hash.to_string(),
                    summary: if incoming { "Bitcoin · Reçu".into() } else { "Bitcoin · Envoyé".into() },
                    delta: format!("{}{amt:.5} BTC", if incoming { "+" } else { "-" }),
                    incoming: Some(incoming),
                    timestamp: ts,
                    confirmed,
                });
            }
        }
    }

    let total_eur: f64 = holdings.iter().map(|h| h.amount * h.price_eur).sum();
    let total_usd: f64 = holdings.iter().map(|h| h.amount * h.price_usd).sum();
    let bal = WalletBalance { wallet_id: w.id.clone(), total_eur, total_usd, native_amount: btc, native_symbol: "BTC".into(), ok };
    (holdings, activity, bal)
}

// ---------------------------------------------------------------------------
// Unified parallel multi-chain portfolio refresh
// ---------------------------------------------------------------------------

pub fn fetch_portfolio(wallets: &[WalletAccount], force_prices: bool) -> Portfolio {
    if wallets.is_empty() {
        let (_, sparks) = get_prices(false);
        let sparkline = sparks.get("BTC").or_else(|| sparks.get("SOL")).cloned().unwrap_or_default();
        return Portfolio { sparkline, updated_at: Some(Instant::now()), ..Default::default() };
    }
    let (prices, sparks) = get_prices(force_prices);

    let handles: Vec<_> = wallets
        .iter()
        .cloned()
        .map(|w| {
            let pr = prices.clone();
            std::thread::spawn(move || match w.chain {
                WalletChain::Solana => fetch_solana(&w, &pr),
                WalletChain::Bitcoin => fetch_bitcoin(&w, &pr),
                _ => fetch_evm(&w, &pr),
            })
        })
        .collect();

    let mut out = Portfolio { updated_at: Some(Instant::now()), ..Default::default() };
    for h in handles {
        if let Ok((toks, txs, bal)) = h.join() {
            out.holdings.extend(toks);
            out.activity.extend(txs);
            out.by_wallet.insert(bal.wallet_id.clone(), bal);
        }
    }

    out.holdings.sort_by(|a, b| b.value(WalletCurrency::Eur).total_cmp(&a.value(WalletCurrency::Eur)));
    out.activity.sort_by_key(|a| std::cmp::Reverse(a.timestamp));

    let mut prev_eur = 0.0;
    let mut prev_usd = 0.0;
    for h in &out.holdings {
        let ve = h.value(WalletCurrency::Eur);
        let vu = h.value(WalletCurrency::Usd);
        out.total_eur += ve;
        out.total_usd += vu;
        let denom = 1.0 + h.change_24h / 100.0;
        prev_eur += if denom > 0.05 { ve / denom } else { ve };
        prev_usd += if denom > 0.05 { vu / denom } else { vu };
    }
    out.change_eur = out.total_eur - prev_eur;
    out.change_usd = out.total_usd - prev_usd;
    out.change_pct = if prev_eur > 0.0001 { (out.change_eur / prev_eur) * 100.0 } else { 0.0 };

    // Choose sparkline matching the largest holding (SOL, ETH, or BTC).
    let lead = out.holdings.first().map(|h| h.symbol.as_str()).unwrap_or("BTC");
    out.sparkline = sparks.get(lead).or_else(|| sparks.get("ETH")).or_else(|| sparks.get("SOL")).or_else(|| sparks.get("BTC")).cloned().unwrap_or_default();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_and_validates_multichain_addresses() {
        let eth = "0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045";
        let sol = "vines1vzrYbzLMRdu58ou5XTby4qAqVRLmqo36NKPTg";
        let btc = "bc1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh";
        assert_eq!(detect_chain(eth), Some(WalletChain::Ethereum));
        assert_eq!(detect_chain(sol), Some(WalletChain::Solana));
        assert_eq!(detect_chain(btc), Some(WalletChain::Bitcoin));
        assert!(validate_address(WalletChain::Base, eth));
        assert!(validate_address(WalletChain::Solana, sol));
        assert!(validate_address(WalletChain::Bitcoin, btc));
        assert!(!validate_address(WalletChain::Ethereum, sol));
        assert!(!validate_address(WalletChain::Bitcoin, "not-a-btc-address"));
    }

    #[test]
    fn parses_hex_balances_and_btc_deltas() {
        assert_eq!(parse_hex_u128("0xde0b6b3a7640000"), 1_000_000_000_000_000_000);
        assert!((scale_units(parse_hex_u128("0xde0b6b3a7640000"), 18) - 1.0).abs() < 1e-9);
        assert_eq!(parse_hex_u128("0x0"), 0);

        let tx = json!({
            "vin": [{"prevout": {"scriptpubkey_address": "bc1qother", "value": 50000}}],
            "vout": [{"scriptpubkey_address": "bc1qmine", "value": 42000}]
        });
        assert_eq!(parse_btc_tx_delta(&tx, "bc1qmine"), 42000);
        assert_eq!(parse_btc_tx_delta(&tx, "bc1qother"), -50000);
    }

    #[test]
    fn formats_short_addresses_and_explorers() {
        assert_eq!(short_address("0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045"), "0xd8dA…6045");
        assert!(explorer_tx_url(WalletChain::Solana, "abc").starts_with("https://solscan.io/tx/"));
        assert!(explorer_addr_url(WalletChain::Bitcoin, "bc1q").starts_with("https://mempool.space/address/"));
    }
}
