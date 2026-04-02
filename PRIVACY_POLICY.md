# Privacy Policy

**BoBounty**

Last updated: April 2, 2026

---

## What this is

BoBounty is a decentralized bounty platform running on the Internet Computer (ICP). This document explains what data exists, where it lives, and what we can and can't do with it. We're not going to bury things in legalese — if something is a limitation of blockchain, we'll say that.

---

## What data exists on-chain

When you use BoBounty, the following is stored in ICP canisters (smart contracts). This data is on a public blockchain. Anyone can read it.

- Your **ICP principal** — a cryptographic identifier, not your name or email
- **Bounty data** — descriptions, categories, amounts, deadlines, submissions, scores, payouts
- **Evaluator data** — which categories you registered in, reputation scores, evaluation reports, bonds
- **Profile data** — nickname, bio, avatar, social links (only what you choose to provide)
- **Suggestions** — category suggestions you submit

We can't delete on-chain data. Nobody can. That's how blockchains work.

---

## What data exists in your browser

- Your **identity** (private key / seed phrase) — stored in localStorage, encrypted with your password (AES-256-GCM, PBKDF2)
- **Session password hash** — stored in localStorage
- **Auth preferences** — which login method you used

This data never leaves your browser. We don't have access to it. You can delete it anytime by signing out or clearing browser storage.

---

## What we don't collect

- No names, emails, phone numbers, addresses
- No IP addresses, cookies, fingerprints, device IDs
- No analytics, tracking pixels, or third-party scripts
- No geolocation
- No off-chain data of any kind

The frontend is a static site served from an ICP asset canister. There are no servers logging your requests.

---

## Authentication

Three options, all client-side:

- **Internet Identity** — run by DFINITY, we don't see your credentials
- **NFID** — third-party, we don't see your credentials, check their privacy policy
- **Seed phrase** — generated in your browser, encrypted locally, we never see it

---

## How data is used

Only for running the protocol:

- Creating and managing bounties
- Evaluator selection, scoring, settlement
- Reputation tracking
- Displaying profiles (subject to your visibility settings)

That's it. No ads, no marketing, no profiling, no selling data.

---

## Who can see what

**Everyone** can query on-chain data. That includes bounty details, principals involved, scores, payouts, reputation. This is public by design.

**Profile visibility settings** control what's shown in the UI (reputation, earnings, history, avatar). But the underlying on-chain data is still queryable by anyone who knows how.

---

## Canister upgrades

The canister controller can upgrade the code. This means:

- Logic can change (bug fixes, new features)
- State is migrated between versions
- Previous canister state may be observable in upgrade history

We're being upfront about this because some privacy policies for blockchain projects pretend their code is immutable when it's not. Ours isn't. The controller has upgrade authority.

---

## What we can't do

- **Delete your on-chain data** — blockchain doesn't support this
- **Identify you from your principal** — we don't know who you are
- **Access your private keys or seed phrase** — they're in your browser, encrypted
- **Comply with traditional data deletion requests** — technically impossible for on-chain data
- **Control where ICP nodes are located** — that's managed by the NNS

---

## What you can do

- **Use the platform pseudonymously** — no real name required
- **Control profile visibility** — hide reputation, earnings, history, avatar from UI
- **Export your data** — JSON download in profile settings
- **Delete client-side data** — sign out, clear browser storage
- **Modify your profile** — change or remove nickname, bio, avatar, links anytime
- **Stop using the protocol** — no lock-in, no exit penalty

---

## Data protection laws (GDPR, CCPA, etc.)

We're a decentralized protocol, not a company with an office. How data protection laws apply to this is genuinely unclear — regulators are still figuring out blockchain.

Here's what's true:

- Your principal is pseudonymous, not personally identifiable by us
- On-chain data can't be erased (right to deletion doesn't work on blockchains)
- Profile data you voluntarily provide can be modified or cleared
- We don't sell, share, or monetize any data
- We don't do profiling or automated decision-making beyond what the protocol requires (reputation scoring)

If you're in a jurisdiction with specific privacy rights and you think something applies, reach out. We'll be honest about what we can and can't do.

---

## Children

Don't use this if you're under 18.

---

## Security

- Seed phrases encrypted with AES-256-GCM, PBKDF2 key derivation (100k iterations)
- Session passwords hashed with SHA-256
- Keys never leave the browser
- Canister execution is consensus-based across ICP subnet nodes
- Bonds are held in ledger accounts controlled by canister logic

**But** — no system is perfectly secure. Smart contracts can have bugs. Browsers can be compromised. ICP's security model has its own assumptions. Don't put in more than you can afford to lose.

---

## Changes

If we change this policy, we'll update the date at the top. We're not going to promise we'll notify you through the UI or email because we might not. Check back if you care.

---

## Contact

Open an issue on our GitHub repo. That's the most reliable way to reach us.

---

*This policy tries to be honest about a system that runs on public infrastructure where we have limited control. Most of the privacy protection comes from the architecture itself — pseudonymous identifiers, client-side encryption, no servers — not from promises we make.*
