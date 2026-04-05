use candid::{CandidType, Deserialize, Principal};
use std::cell::RefCell;
use std::collections::HashMap;

use crate::types::*;

#[derive(CandidType, Deserialize, Default)]
pub struct State {
    pub next_bounty_id: BountyId,
    pub bounties: HashMap<BountyId, Bounty>,
    // principal → category → reputation
    pub reputation: HashMap<Principal, HashMap<String, ReputationRecord>>,
    // principal → profile settings (nickname, avatar, visibility)
    pub profiles: HashMap<Principal, UserProfile>,
    // category → registered evaluator principals
    pub evaluator_pool: HashMap<String, Vec<Principal>>,
    // suggestions from users
    pub suggestions: Vec<Suggestion>,
    pub next_suggestion_id: u64,
    // bounty cover images (stored separately to keep list_bounties lightweight)
    pub bounty_images: HashMap<BountyId, Vec<u8>>,
    // Rate limiting: principal → list of recent action timestamps (nanoseconds)
    #[serde(default)]
    pub rate_limits: HashMap<Principal, Vec<u64>>,
    // Notifications: principal → list of notifications (newest first)
    #[serde(default)]
    pub notifications: HashMap<Principal, Vec<Notification>>,
    #[serde(default)]
    pub next_notification_id: u64,
    // Bounty comments: bounty_id → list of comments
    #[serde(default)]
    pub bounty_comments: HashMap<BountyId, Vec<crate::types::BountyComment>>,
    #[serde(default)]
    pub next_comment_id: u64,
    // Referral system: who referred whom
    #[serde(default)]
    pub referrals: HashMap<Principal, crate::types::ReferralInfo>,  // referral → info
    #[serde(default)]
    pub referral_earnings: HashMap<Principal, HashMap<String, u64>>, // referrer → token → earned
    // Promo codes: custom code → owner principal (bidirectional)
    #[serde(default)]
    pub promo_codes: HashMap<String, Principal>,      // "VLADIMIR" → principal
    #[serde(default)]
    pub principal_to_promo: HashMap<Principal, String>, // principal → "VLADIMIR"
    // Platform fees collected: token_symbol → total accumulated
    #[serde(default)]
    pub platform_fees: HashMap<String, u64>,
    // Time offset in nanoseconds for dev time warp (test mode only)
    #[serde(default)]
    pub time_offset_ns: u64,
    // When true, all ICP transfers are no-ops (for local testing)
    pub test_mode: bool,
    // Dev faucet: (principal, token) → balance override for test mode
    #[serde(default)]
    pub dev_balances: HashMap<(Principal, String), u64>,
}

pub fn is_test_mode() -> bool {
    with_state(|s| s.test_mode)
}

/// Returns current time with dev time_offset applied (for time warp in test mode).
/// NOTE: Do NOT call from inside with_state/with_state_mut — use now_with_state instead.
pub fn now() -> u64 {
    let offset = with_state(|s| s.time_offset_ns);
    ic_cdk::api::time().saturating_add(offset)
}

/// Same as now() but takes a pre-read offset to avoid RefCell double-borrow.
pub fn now_from_offset(offset: u64) -> u64 {
    ic_cdk::api::time().saturating_add(offset)
}

thread_local! {
    pub static STATE: RefCell<State> = RefCell::new(State::default());
}

pub fn with_state<R>(f: impl FnOnce(&State) -> R) -> R {
    STATE.with(|s| f(&s.borrow()))
}

pub fn with_state_mut<R>(f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|s| f(&mut s.borrow_mut()))
}

// ── Rate limiting ──

const RATE_WINDOW_NS: u64 = 60 * 1_000_000_000; // 1 minute
const RATE_MAX_ACTIONS: usize = 10;              // max 10 write actions per minute

/// Check and record an action for rate limiting.
/// Traps if the principal exceeded the limit.
pub fn rate_limit_check(state: &mut State, principal: &Principal) {
    if state.test_mode { return; } // Skip rate limiting in test mode
    let now = now_from_offset(state.time_offset_ns);
    let cutoff = now.saturating_sub(RATE_WINDOW_NS);

    let timestamps = state.rate_limits.entry(*principal).or_default();
    // Prune old entries
    timestamps.retain(|&t| t > cutoff);

    if timestamps.len() >= RATE_MAX_ACTIONS {
        ic_cdk::trap("Rate limit exceeded: too many actions. Please wait a minute.");
    }
    timestamps.push(now);
}

pub fn get_reputation(state: &State, principal: &Principal, category: &str) -> f64 {
    state
        .reputation
        .get(principal)
        .and_then(|cats| cats.get(category))
        .map(|r| {
            let now = now_from_offset(state.time_offset_ns);
            let mut m = r.multiplier;
            // Apply lazy inactivity decay
            let elapsed = now.saturating_sub(r.last_active);
            let periods = elapsed / INACTIVITY_PERIOD_NS;
            for _ in 0..periods {
                m *= INACTIVITY_DECAY;
            }
            m.clamp(REPUTATION_MIN, REPUTATION_MAX)
        })
        .unwrap_or(0.0) // no record = not in pool
}

pub fn ensure_reputation(state: &mut State, principal: &Principal, category: &str) {
    let t = now_from_offset(state.time_offset_ns);
    state
        .reputation
        .entry(*principal)
        .or_default()
        .entry(category.to_string())
        .or_insert(ReputationRecord {
            multiplier: INITIAL_REPUTATION,
            last_active: t,
            current_streak: 0,
        });
}
