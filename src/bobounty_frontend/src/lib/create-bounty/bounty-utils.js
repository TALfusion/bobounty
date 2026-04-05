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
    label: "Development",
    value: "development",
    subs: [
      { label: "Smart Contracts (Solidity)", value: "solidity" },
      { label: "Smart Contracts (Rust)", value: "rust" },
    ],
  },
  {
    label: "Security",
    value: "security",
    subs: [
      { label: "Bug Hunting", value: "bug-hunting" },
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
  // Built-in categories require subcategory; dynamic categories don't
  const builtIn = CATEGORIES.find(c => c.value === category);
  if (builtIn && builtIn.subs.length > 0 && !subcategory) return { valid: false, error: "Select a subcategory" };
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
