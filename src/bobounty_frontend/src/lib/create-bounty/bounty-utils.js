import { TOKENS } from '$lib/tokens.js';

// ── Constants (mirror backend types.rs) ──

export const PROPOSER_BOND_PCT = 8;
export const CHALLENGER_BOND_PCT = 10;
export const EVALUATOR_BOND_PCT = 5;
export const CHALLENGE_WINDOW_HOURS = 24;
export const MIN_EVALUATORS_BASE = 10;

// ── Bounty types ──

export const BOUNTY_TYPES = [
  {
    value: "BestOfPool",
    label: "Best of Pool",
    icon: "trophy",
    description: "Everyone submits before the deadline. The best submission wins.",
    detail: "Ideal for design contests, hackathons, and competitive tasks where you want multiple options to choose from.",
    hasDeadline: true,
  },
  {
    value: "FirstAccepted",
    label: "First Accepted",
    icon: "zap",
    description: "First submission that passes evaluation takes the reward.",
    detail: "Like a freelance gig — fast turnaround. Once someone delivers quality work, they get paid and the bounty closes.",
    hasDeadline: true,
  },
  {
    value: "Continuous",
    label: "Continuous",
    icon: "repeat",
    description: "Pay for every valid submission from a pool of funds.",
    detail: "Perfect for bug bounties, QA testing, translation tasks. Each accepted submission gets paid until the pool runs out.",
    hasDeadline: false,
  },
  {
    value: "Milestone",
    label: "Milestone",
    icon: "flag",
    description: "Pay in stages as work progresses through checkpoints.",
    detail: "Coming soon.",
    hasDeadline: true,
    comingSoon: true,
  },
];

// ── Categories with subcategories ──

export const CATEGORIES = [
  {
    label: "Programming",
    value: "programming",
    subs: [
      { label: "JavaScript / TypeScript", value: "javascript" },
      { label: "Python", value: "python" },
      { label: "Rust", value: "rust" },
      { label: "Go", value: "go" },
      { label: "Java / Kotlin", value: "java" },
      { label: "C / C++", value: "cpp" },
      { label: "Other Language", value: "programming-other" },
    ],
  },
  {
    label: "Smart Contracts",
    value: "smart-contracts",
    subs: [
      { label: "Solidity (EVM)", value: "solidity" },
      { label: "Motoko (ICP)", value: "motoko" },
      { label: "Rust Canister (ICP)", value: "rust-canister" },
      { label: "Soroban (Stellar)", value: "soroban" },
      { label: "Move (Aptos/Sui)", value: "move" },
      { label: "CosmWasm", value: "cosmwasm" },
    ],
  },
  {
    label: "Design",
    value: "design",
    subs: [
      { label: "UI/UX Design", value: "ui-ux" },
      { label: "Logo & Branding", value: "logo-branding" },
      { label: "Illustrations", value: "illustrations" },
      { label: "3D / Motion", value: "3d-motion" },
    ],
  },
  {
    label: "Content",
    value: "content",
    subs: [
      { label: "Writing / Articles", value: "writing" },
      { label: "Video Production", value: "video" },
      { label: "Translation", value: "translation" },
      { label: "Documentation", value: "documentation" },
    ],
  },
  {
    label: "Security",
    value: "security",
    subs: [
      { label: "Smart Contract Audit", value: "contract-audit" },
      { label: "Penetration Testing", value: "pentest" },
      { label: "Bug Bounty", value: "bug-bounty" },
      { label: "Code Review", value: "code-review" },
    ],
  },
  {
    label: "Research",
    value: "research",
    subs: [
      { label: "Cryptography", value: "cryptography" },
      { label: "Tokenomics", value: "tokenomics" },
      { label: "Market Analysis", value: "market-analysis" },
      { label: "Academic Paper", value: "academic" },
    ],
  },
  {
    label: "DevOps",
    value: "devops",
    subs: [
      { label: "CI/CD Pipelines", value: "ci-cd" },
      { label: "Infrastructure", value: "infrastructure" },
      { label: "Monitoring", value: "monitoring" },
      { label: "Docker / K8s", value: "docker-k8s" },
    ],
  },
  {
    label: "Community",
    value: "community",
    subs: [
      { label: "Memes", value: "memes" },
      { label: "Social Media", value: "social-media" },
      { label: "Community Management", value: "community-mgmt" },
      { label: "Events / AMAs", value: "events" },
    ],
  },
  {
    label: "Data",
    value: "data",
    subs: [
      { label: "Data Analysis", value: "data-analysis" },
      { label: "Machine Learning", value: "ml" },
      { label: "Scraping / ETL", value: "scraping" },
      { label: "Dashboards", value: "dashboards" },
    ],
  },
];

// Flat list for backward compat
export const CATEGORY_PRESETS = CATEGORIES.map(c => ({ label: c.label, value: c.value }));

// ── Deadline presets ──

export const DEADLINE_PRESETS = [
  { label: "1 Day", hours: 24 },
  { label: "3 Days", hours: 72 },
  { label: "1 Week", hours: 168 },
  { label: "2 Weeks", hours: 336 },
];

// ── Calculation functions ──

export function calcProposerBond(amountIcp) {
  return amountIcp * PROPOSER_BOND_PCT / 100;
}

export function calcTotalCost(amountIcp) {
  return amountIcp + calcProposerBond(amountIcp);
}

export function calcMinEvaluators(amountIcp) {
  return Math.max(MIN_EVALUATORS_BASE, Math.floor(amountIcp / 100));
}

export function calcChallengerBond(amountIcp) {
  return amountIcp * CHALLENGER_BOND_PCT / 100;
}

export function calcEvaluatorBond(amountIcp) {
  return amountIcp * EVALUATOR_BOND_PCT / 100;
}

// ── Validation functions ──
// Each returns { valid: boolean, error: string | null }

export function validateTitle(title) {
  if (!title || !title.trim()) return { valid: false, error: "Title is required" };
  return { valid: true, error: null };
}

export function validateDescription(desc) {
  if (!desc || !desc.trim()) return { valid: false, error: "Description is required" };
  return { valid: true, error: null };
}

export function validateCategory(category, subcategory) {
  if (!category) return { valid: false, error: "Select a category" };
  if (!subcategory) return { valid: false, error: "Select a subcategory" };
  return { valid: true, error: null };
}

export function validateAmount(amount, tokenId) {
  const token = TOKENS[tokenId] || TOKENS.ICP;
  if (!amount || amount <= 0) return { valid: false, error: "Amount must be positive" };

  const limits = {
    ICP:    { min: 0.01,    max: 100000 },
    ckBTC:  { min: 0.00001, max: 10 },
    ckETH:  { min: 0.0001,  max: 100 },
    ckUSDT: { min: 0.01,    max: 1000000 },
  };
  const { min, max } = limits[tokenId] || limits.ICP;

  if (amount < min) return { valid: false, error: `Minimum ${min} ${token.symbol}` };
  if (amount > max) return { valid: false, error: `Maximum ${max.toLocaleString()} ${token.symbol}` };
  return { valid: true, error: null };
}

export function validateDeadline(deadlineDate) {
  if (!deadlineDate) return { valid: false, error: "Set a deadline" };
  const now = Date.now();
  const dl = deadlineDate.getTime();
  if (dl <= now) return { valid: false, error: "Deadline must be in the future" };
  if (dl - now < 3600000) return { valid: false, error: "At least 1 hour from now" };
  if (dl - now > 90 * 24 * 3600000) return { valid: false, error: "Max 90 days out" };
  return { valid: true, error: null };
}

// ── Format helpers ──

export function formatICP(n) {
  return Number(n).toFixed(2);
}

export function formatToken(n, tokenId) {
  const token = TOKENS[tokenId] || TOKENS.ICP;
  return Number(n).toFixed(Math.min(token.decimals, 4));
}

export function formatDate(date) {
  return date.toLocaleDateString(undefined, { month: "short", day: "numeric", year: "numeric" });
}

export function formatDateTime(date) {
  return date.toLocaleString(undefined, { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" });
}
