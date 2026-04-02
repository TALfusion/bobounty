# Terms of Service

**BoBounty**

Last updated: April 2, 2026

---

## What you're agreeing to

By using BoBounty you agree to these terms. If you don't agree, don't use it. There's no signup, no account creation — your first interaction with the protocol means you accept these terms.

---

## What BoBounty is

BoBounty is open-source software deployed as smart contracts (canisters) on the Internet Computer. It lets people create bounties for work, submit solutions, and resolve disputes through Schelling Point consensus.

BoBounty is **not** a company, foundation, financial institution, escrow service, employment agency, or marketplace operator. It's a protocol. Code running on a blockchain.

---

## No guarantees

The protocol is provided **as-is**. We make no warranties of any kind — explicit or implied — including but not limited to:

- That the protocol will work correctly, continuously, or without bugs
- That smart contract logic is free of vulnerabilities
- That funds deposited won't be lost due to bugs, exploits, or ICP network issues
- That evaluations or dispute resolutions will be fair or accurate
- That the protocol will be available at any specific time
- That canister upgrades won't introduce issues

**Use at your own risk.** This is experimental software on a public blockchain.

---

## Your responsibilities

You are responsible for:

- **Your keys.** If you lose your seed phrase or private key, your funds and identity are gone. We can't recover them.
- **Your interactions.** Every transaction you sign is your decision. We don't review, approve, or reverse transactions.
- **Your compliance.** You're responsible for following the laws of your jurisdiction. We don't know where you are and can't advise you on local law.
- **Your device security.** If your browser, device, or credentials are compromised, that's on you.
- **Understanding the risks.** You're interacting with smart contracts that handle real value (ICP). Understand how the protocol works before putting money in.

---

## Funds and bonds

- When you create a bounty, you deposit ICP (bounty amount + proposer bond).
- When you challenge, you deposit a challenger bond.
- When you accept an evaluation, you deposit an evaluator bond.
- Bonds are redistributed by smart contract logic based on the outcome of the dispute.

**These transfers are irreversible.** There is no chargeback, refund button, or customer support that can reverse a blockchain transaction. The canister controller cannot manually move your funds outside of the protocol's defined logic.

You may lose your bond if:
- You propose scores that diverge significantly from the Schelling Point consensus
- You challenge and the original proposer turns out to be correct
- You accept an evaluation and fail to submit your scores, or score dishonestly

This is by design. The bond system is what makes the protocol work.

---

## Canister controller

The canisters have a controller (the deployer). The controller can:

- Upgrade canister code (bug fixes, new features)
- Migrate state during upgrades

The controller **cannot**:
- Arbitrarily move user funds (transfers are executed by protocol logic)
- Reverse settled bounties
- Alter historical evaluation results

We're being transparent: the controller has upgrade authority. If this concerns you, review the open-source code and make your own judgment. In the future, control may be transferred to a DAO or the NNS.

---

## What we don't do

- We don't custody your funds (the ICP ledger does)
- We don't verify anyone's identity
- We don't review bounty descriptions for legality, accuracy, or quality
- We don't mediate disputes outside the protocol's mechanisms
- We don't guarantee any particular outcome
- We don't provide financial, legal, or tax advice
- We don't operate a money transmission service

---

## Prohibited use

Don't use BoBounty for:

- Anything illegal in your jurisdiction
- Money laundering or sanctions evasion
- Funding terrorism or violence
- Creating bounties for illegal activities
- Submitting malicious code as solutions
- Attempting to exploit, attack, or manipulate the protocol or other users
- Sybil attacks (creating multiple identities to game the reputation system)
- Colluding with other evaluators to manipulate scores

We can't technically prevent all of this (it's a permissionless protocol), but if we become aware of it, we reserve the right to upgrade canister logic to address it.

---

## Intellectual property

- **The protocol code** is open source. Check the repo for the license.
- **Bounty descriptions and submissions** are the intellectual property of whoever created them. The protocol stores them on-chain but doesn't claim ownership.
- **By submitting a solution** to a bounty, you're making it available to the bounty creator and (after reveal) to the public. Don't submit work you don't have the right to share.

---

## Limitation of liability

**To the maximum extent permitted by applicable law:**

The protocol developers, contributors, canister controllers, and anyone associated with BoBounty shall not be liable for any damages — direct, indirect, incidental, consequential, special, or exemplary — arising from:

- Use or inability to use the protocol
- Loss of funds, tokens, or digital assets
- Smart contract bugs or vulnerabilities
- Incorrect evaluation outcomes
- Missed deadlines or failed transactions
- ICP network downtime, congestion, or failures
- Unauthorized access to your device or credentials
- Actions of other users
- Canister upgrades or migrations
- Any other cause related to the protocol

**Your total maximum claim against us for any reason is zero.** The protocol is free to use (you pay gas and bonds to the blockchain, not to us).

---

## Indemnification

You agree to hold harmless the protocol developers, contributors, and canister controllers from any claims, losses, or expenses (including legal fees) arising from:

- Your use of the protocol
- Your violation of these terms
- Your violation of any applicable law
- Disputes between you and other users

---

## Dispute resolution between users

Disputes about bounty evaluations are resolved by the protocol's Schelling Point consensus mechanism. That's the whole point.

If you disagree with an evaluation outcome, the protocol has a challenge mechanism. Use it.

We do not mediate, arbitrate, or intervene in disputes between users outside of what the protocol code does automatically.

---

## Availability

The protocol runs on the Internet Computer. We don't control ICP uptime. Canisters can run out of cycles (computation credits). The frontend is served from an asset canister that depends on ICP infrastructure.

We don't guarantee uptime, and we don't promise to keep the canisters funded forever. If the canisters run out of cycles, the protocol stops working until someone tops them up.

---

## Changes to these terms

We can change these terms. The "Last updated" date shows when. Continued use after changes means you accept the new terms. If a change is significant, we'll try to make it visible, but we're not committing to a specific notification mechanism.

---

## Severability

If any part of these terms is found unenforceable by a court, that part gets dropped. Everything else stays.

---

## Entire agreement

These terms, together with the Privacy Policy, are the complete agreement between you and the protocol. No side deals, no verbal promises.

---

## Age requirement

You must be 18 or older (or the age of majority in your jurisdiction) to use BoBounty.

---

## No class actions

To the extent permitted by law, any dispute must be brought individually. You waive any right to participate in class actions, class arbitrations, or representative proceedings related to BoBounty.

---

## Acknowledgment of risk

By using BoBounty, you acknowledge that:

1. You understand how the bounty lifecycle, bond system, and Schelling Point consensus work
2. You understand that funds deposited in smart contracts can be lost
3. You understand that on-chain actions are irreversible
4. You understand that evaluation outcomes depend on other users' behavior, not our intervention
5. You understand that this is experimental software and you're using it at your own risk
6. You have not been told or led to believe that using BoBounty is risk-free or guaranteed to be profitable
7. You are not relying on any statement by the developers as investment or financial advice

---

*These terms exist to be clear about what BoBounty is and isn't. It's a protocol, not a service. It's code, not a company. Use it if it's useful to you. Don't use it if it's not.*
