use candid::{CandidType, Deserialize, Principal};
use std::collections::HashMap;

pub type BountyId = u64;
pub type Tokens = u64; // smallest unit of each token

// ── Supported tokens ──

#[derive(CandidType, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
pub enum TokenId {
    ICP,
    #[serde(alias = "ckBTC")]
    CkBTC,
    #[serde(alias = "ckETH")]
    CkETH,
    #[serde(alias = "ckUSDT")]
    CkUSDT,
}

impl Default for TokenId {
    fn default() -> Self {
        TokenId::ICP
    }
}

impl TokenId {
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "ICP" => Some(TokenId::ICP),
            "ckBTC" | "CkBTC" => Some(TokenId::CkBTC),
            "ckETH" | "CkETH" => Some(TokenId::CkETH),
            "ckUSDT" | "CkUSDT" => Some(TokenId::CkUSDT),
            _ => None,
        }
    }

    pub fn symbol(&self) -> &'static str {
        match self {
            TokenId::ICP => "ICP",
            TokenId::CkBTC => "ckBTC",
            TokenId::CkETH => "ckETH",
            TokenId::CkUSDT => "ckUSDT",
        }
    }
}

#[allow(dead_code)]
pub struct TokenConfig {
    pub ledger_canister_id: Principal,
    pub symbol: &'static str,
    pub decimals: u8,
    pub transfer_fee: u64,
}

pub fn token_config(token: &TokenId) -> TokenConfig {
    match token {
        TokenId::ICP => TokenConfig {
            ledger_canister_id: Principal::from_text("ryjl3-tyaaa-aaaaa-aaaba-cai").unwrap(),
            symbol: "ICP",
            decimals: 8,
            transfer_fee: 10_000,
        },
        TokenId::CkBTC => TokenConfig {
            ledger_canister_id: Principal::from_text("mxzaz-hqaaa-aaaar-qaada-cai").unwrap(),
            symbol: "ckBTC",
            decimals: 8,
            transfer_fee: 10,
        },
        TokenId::CkETH => TokenConfig {
            ledger_canister_id: Principal::from_text("ss2fx-dyaaa-aaaar-qacoq-cai").unwrap(),
            symbol: "ckETH",
            decimals: 18,
            transfer_fee: 2_000_000_000_000,
        },
        TokenId::CkUSDT => TokenConfig {
            ledger_canister_id: Principal::from_text("cngnf-vqaaa-aaaar-qag4q-cai").unwrap(),
            symbol: "ckUSDT",
            decimals: 6,
            transfer_fee: 10_000,
        },
    }
}

// ── System constants ──

pub const PROPOSER_BOND_PCT: u64 = 8;
pub const CHALLENGER_BOND_PCT: u64 = 10;
pub const EVALUATOR_BOND_PCT: u64 = 5;
pub const MIN_BOND_E8S: u64 = 10_000; // 0.0001 ICP — minimum bond to prevent 0 from integer division
pub const PLATFORM_FEE_PCT: u64 = 8; // 8% platform fee on payouts
pub const EVALUATOR_REWARD_PCT: u64 = 5; // 5% of bounty pool split among evaluators
pub const CHALLENGE_WINDOW_NS: u64 = 24 * 60 * 60 * 1_000_000_000; // 24 hours
pub const EVALUATOR_ACCEPTANCE_NS: u64 = 4 * 60 * 60 * 1_000_000_000; // 4 hours
pub const EVALUATOR_DEADLINE_NS: u64 = 2 * 60 * 60 * 1_000_000_000; // 2 hours
pub const BTS_LAMBDA: f64 = 1.0;
pub const PROPOSER_THRESHOLD_DELTA: f64 = 5.0;
pub const MIN_EVALUATORS: usize = 5;
pub const MIN_EVALUATORS_FLOOR: usize = 3;
pub const EVALUATOR_INVITE_MULTIPLIER: usize = 2;
pub const EVALUATOR_SCALE_DIVISOR: u64 = 100_000_000_00; // 100 ICP in e8s — 1 extra evaluator per 100 ICP
pub const INITIAL_REPUTATION: f64 = 0.0; // RBTS: start at 0, must be earned
pub const REPUTATION_MIN: f64 = 0.0;
pub const REPUTATION_MAX: f64 = 3.0;
pub const INACTIVITY_DECAY: f64 = 0.98;
pub const INACTIVITY_PERIOD_NS: u64 = 30 * 24 * 60 * 60 * 1_000_000_000; // 30 days
pub const REFERRAL_SHARE_PCT: u64 = 50; // referrer gets 50% of platform fee
pub const REFERRAL_DURATION_NS: u64 = 90 * 24 * 60 * 60 * 1_000_000_000; // 3 months

// ── Bounty types ──

#[derive(CandidType, Deserialize, Clone, Debug, PartialEq)]
pub enum BountyType {
    /// Best of Pool: all submit before deadline, best wins
    BestOfPool,
    /// First Accepted: first submission that passes BTS evaluation wins, bounty closes
    FirstAccepted,
    /// Continuous: pay per valid submission from a replenishable pool (bug bounties)
    Continuous,
}

// ── Bounty lifecycle phases ──

#[derive(CandidType, Deserialize, Clone, Debug, PartialEq)]
pub enum BountyPhase {
    Commit,
    Reveal,
    ProposedEvaluation,
    ChallengeWindow { deadline: u64 },
    EvaluatorAcceptance { deadline: u64 },
    BtsEvaluation { deadline: u64 },
    Settled,
    Cancelled,
}

// ── Commitment ──

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct Commitment {
    pub hash: [u8; 32],
    pub revealed: bool,
    pub solution_data: Option<Vec<u8>>, // ZIP bytes after reveal
}

// ── Proposed evaluation ──

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct ProposedEvaluation {
    pub scores: HashMap<Principal, u8>, // submitter → score 0..100
    pub distribution: HashMap<Principal, Tokens>,
}

// ── BTS evaluator report ──

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct EvaluatorReport {
    pub scores: HashMap<Principal, u8>,          // submission → score 0..100
    pub predictions: HashMap<Principal, Vec<f64>>, // submission → 101 probabilities
}

// ── Bounty ──

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct Bounty {
    pub id: BountyId,
    pub bounty_type: BountyType,
    #[serde(default)]
    pub token: TokenId,
    pub creator: Principal,
    pub description: String,
    pub category: String,
    pub deadline: u64, // nanosecond timestamp (0 = no deadline for Continuous)
    pub amount: Tokens,
    pub proposer_bond: Tokens,
    pub phase: BountyPhase,
    pub created_at: u64,
    pub total_paid: Tokens, // for Continuous: tracks how much has been paid out

    // AI agents policy: true = allow agent submissions, false = humans only
    #[serde(default = "default_allow_agents")]
    pub allow_agents: bool,

    // Commit/Reveal
    pub commitments: HashMap<Principal, Commitment>,

    // Evaluation
    pub proposed_eval: Option<ProposedEvaluation>,

    // Challenge
    pub challenger: Option<Principal>,
    pub challenger_bond: Tokens,

    // BTS
    pub invited_evaluators: Vec<Principal>, // candidates selected by VRF
    pub evaluators: Vec<Principal>,         // those who accepted
    pub evaluator_bonds: HashMap<Principal, Tokens>,
    pub evaluator_reports: HashMap<Principal, EvaluatorReport>,

    // Results
    pub final_scores: HashMap<Principal, f64>,
    pub payouts: HashMap<Principal, Tokens>,

    // Failed transfers (for retry)
    pub failed_transfers: Vec<FailedTransfer>,
}

impl Bounty {
    pub fn new(
        id: BountyId,
        bounty_type: BountyType,
        token: TokenId,
        creator: Principal,
        description: String,
        category: String,
        deadline: u64,
        amount: Tokens,
        allow_agents: bool,
    ) -> Self {
        let proposer_bond = match bounty_type {
            BountyType::Continuous => 0, // no proposer bond for continuous
            _ => amount * PROPOSER_BOND_PCT / 100,
        };
        let phase = BountyPhase::Commit;
        Self {
            id,
            bounty_type,
            token,
            creator,
            description,
            category,
            deadline,
            amount,
            proposer_bond,
            phase,
            created_at: ic_cdk::api::time(),
            total_paid: 0,
            allow_agents,
            commitments: HashMap::new(),
            proposed_eval: None,
            challenger: None,
            challenger_bond: 0,
            invited_evaluators: Vec::new(),
            evaluators: Vec::new(),
            evaluator_bonds: HashMap::new(),
            evaluator_reports: HashMap::new(),
            final_scores: HashMap::new(),
            payouts: HashMap::new(),
            failed_transfers: Vec::new(),
        }
    }

    pub fn submitters(&self) -> Vec<Principal> {
        self.commitments.keys().cloned().collect()
    }
}

// ── Reputation record ──

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct ReputationRecord {
    pub multiplier: f64,
    pub last_active: u64, // nanosecond timestamp
    #[serde(default)]
    pub current_streak: u64, // consecutive good evaluations
}

// ── User profile ──

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct ProfileVisibility {
    pub show_total_earned: bool,
    pub show_total_spent: bool,
    pub show_submitted: bool,
    pub show_won: bool,
    pub show_win_rate: bool,
    pub show_created: bool,
    #[serde(default = "default_true")]
    pub show_bounty_history: bool,
}

fn default_true() -> bool { true }
fn default_allow_agents() -> bool { true }

impl Default for ProfileVisibility {
    fn default() -> Self {
        Self {
            show_total_earned: true,
            show_total_spent: true,
            show_submitted: true,
            show_won: true,
            show_win_rate: true,
            show_created: true,
            show_bounty_history: true,
        }
    }
}

// ── Suggestions ──

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct Suggestion {
    pub id: u64,
    pub suggested_by: Principal,
    pub role: String,             // "hunter" | "evaluator" | "creator"
    pub suggestion_type: String,  // "category" | "subcategory" | ...
    pub text: String,
    pub created_at: u64,
    pub status: String,           // "pending" | "approved" | "rejected"
}

// ── Admin stats ──

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct AdminStats {
    pub total_bounties: u64,
    pub bounties_by_phase: Vec<(String, u64)>,
    pub bounties_by_type: Vec<(String, u64)>,
    pub total_volume: Tokens,        // sum of all bounty amounts
    pub total_earned: Tokens,        // sum of all payouts
    pub total_evaluators: u64,
    pub total_submissions: u64,
    pub total_challenges: u64,
    pub categories: Vec<(String, u64)>, // category → bounty count
}

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct EvaluatorInfo {
    pub principal: Principal,
    pub nickname: String,
    pub reputation_by_category: Vec<(String, f64)>,
    pub evaluations_done: u64,
    pub total_earned: Tokens,
}

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct BountySummary {
    pub id: BountyId,
    pub bounty_type: BountyType,
    #[serde(default)]
    pub token: TokenId,
    pub creator: Principal,
    pub creator_nickname: String,
    pub description: String,
    pub category: String,
    pub amount: Tokens,
    pub phase: BountyPhase,
    pub created_at: u64,
    pub deadline: u64,
    pub submission_count: u64,
    pub evaluator_count: u64,
    pub total_paid: Tokens,
    pub challenger: Option<Principal>,
}

// ── Pagination ──

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct ListBountiesRequest {
    pub offset: u64,
    pub limit: u64,
    pub phase_filter: Option<String>,    // "Commit", "Reveal", "Settled", etc.
    pub category_filter: Option<String>,
}

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct PaginatedSummaries {
    pub items: Vec<BountySummary>,
    pub total: u64,
}

// ── Failed transfer tracking ──

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct FailedTransfer {
    pub to: Principal,
    pub amount: Tokens,
    #[serde(default)]
    pub token: TokenId,
    pub error: String,
}


#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct UserProfile {
    pub principal: Principal,
    pub nickname: String,
    pub avatar_url: String,
    pub avatar: Option<Vec<u8>>,
    pub bio: String,
    pub links: Vec<SocialLink>,
    pub visibility: ProfileVisibility,
    pub created_at: u64,
    #[serde(default)]
    pub pinned_bounties: Vec<BountyId>,
    // Stats (computed on read)
    pub total_earned: Tokens,
    pub total_spent: Tokens,
    pub bounties_created: u64,
    pub bounties_submitted: u64,
    pub bounties_won: u64,
    pub evaluations_done: u64,
    // AI Agent metadata
    #[serde(default)]
    pub is_agent: bool,
    #[serde(default)]
    pub agent_metadata: Option<AgentMetadata>,
}

#[derive(CandidType, Deserialize, Clone, Debug, Default)]
pub struct AgentMetadata {
    pub model: String,                  // e.g. "claude-opus-4", "gpt-4o", "custom"
    pub capabilities: Vec<String>,      // e.g. ["code", "translation", "design"]
    pub owner: Option<Principal>,       // human owner (optional)
    pub description: String,            // what the agent does
    pub website: String,                // optional
}

// ── Portfolio ──

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct PortfolioEntry {
    pub bounty_id: BountyId,
    pub role: String,           // "created" | "submitted" | "won" | "evaluated"
    pub bounty_type: BountyType,
    pub token: TokenId,
    pub description: String,    // truncated to 120 chars
    pub category: String,
    pub amount: Tokens,
    pub phase: BountyPhase,
    pub created_at: u64,
    pub payout: Tokens,
    pub score: Option<f64>,
}

// ── Notifications ──

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct Notification {
    pub id: u64,
    pub kind: String,       // "submission_received", "submission_accepted", "challenge", etc.
    pub bounty_id: Option<BountyId>,
    pub message: String,
    pub created_at: u64,    // nanosecond timestamp
    pub read: bool,
}

// ── Bounty Comments ──

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct BountyComment {
    pub id: u64,
    pub bounty_id: BountyId,
    pub author: Principal,
    pub text: String,
    pub created_at: u64,
}

// ── HTTP interface (for Worker polling) ──

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct HttpRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

#[derive(CandidType, Clone, Debug)]
pub struct HttpResponse {
    pub status_code: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

// ── Referral system ──

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct ReferralInfo {
    pub referred_by: Principal,
    pub registered_at: u64, // nanosecond timestamp
}

#[derive(CandidType, Deserialize, Clone, Debug, Default)]
pub struct ReferralStats {
    pub promo_code: Option<String>,
    pub total_referrals: u64,
    pub active_referrals: u64,
    pub total_earned: HashMap<String, u64>,
    pub referred_users: Vec<ReferredUserInfo>,
}

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct ReferredUserInfo {
    pub principal: Principal,
    pub nickname: String,
    pub registered_at: u64,
    pub bounties_created: u64,
    pub bounties_submitted: u64,
}

#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct SocialLink {
    pub platform: String, // "github" | "linkedin" | "twitter" | "website" | "telegram" | "discord"
    pub url: String,
}
