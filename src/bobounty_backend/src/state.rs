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
    // When true, all ICP transfers are no-ops (for local testing)
    pub test_mode: bool,
    // Dev faucet: (principal, token) → balance override for test mode
    #[serde(default)]
    pub dev_balances: HashMap<(Principal, String), u64>,
}

pub fn is_test_mode() -> bool {
    with_state(|s| s.test_mode)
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
    let now = ic_cdk::api::time();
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
            let now = ic_cdk::api::time();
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
    state
        .reputation
        .entry(*principal)
        .or_default()
        .entry(category.to_string())
        .or_insert(ReputationRecord {
            multiplier: INITIAL_REPUTATION,
            last_active: ic_cdk::api::time(),
        });
}

pub fn update_reputation(state: &mut State, principal: &Principal, category: &str, new_m: f64) {
    let record = state
        .reputation
        .entry(*principal)
        .or_default()
        .entry(category.to_string())
        .or_insert(ReputationRecord {
            multiplier: INITIAL_REPUTATION,
            last_active: ic_cdk::api::time(),
        });
    record.multiplier = new_m.clamp(REPUTATION_MIN, REPUTATION_MAX);
    record.last_active = ic_cdk::api::time();
}
