<script>
  let { type = "privacy", onback } = $props();
</script>

<div class="legal">
  <button class="back-btn" onclick={onback}>
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M19 12H5M12 19l-7-7 7-7"/></svg>
    Back
  </button>

  {#if type === "privacy"}
    <div class="legal-content">
      <h1>Privacy Policy</h1>
      <p class="legal-meta"><strong>BoBounty</strong> — Last updated: April 2, 2026</p>

      <h2>What this is</h2>
      <p>BoBounty is a decentralized bounty platform running on the Internet Computer (ICP). This document explains what data exists, where it lives, and what we can and can't do with it. We're not going to bury things in legalese — if something is a limitation of blockchain, we'll say that.</p>

      <h2>What data exists on-chain</h2>
      <p>When you use BoBounty, the following is stored in ICP canisters (smart contracts). This data is on a public blockchain. Anyone can read it.</p>
      <ul>
        <li>Your <strong>ICP principal</strong> — a cryptographic identifier, not your name or email</li>
        <li><strong>Bounty data</strong> — descriptions, categories, amounts, deadlines, submissions, scores, payouts</li>
        <li><strong>Evaluator data</strong> — which categories you registered in, reputation scores, evaluation reports, bonds</li>
        <li><strong>Profile data</strong> — nickname, bio, avatar, social links (only what you choose to provide)</li>
        <li><strong>Suggestions</strong> — category suggestions you submit</li>
      </ul>
      <p>We can't delete on-chain data. Nobody can. That's how blockchains work.</p>

      <h2>What data exists in your browser</h2>
      <ul>
        <li>Your <strong>identity</strong> (private key / seed phrase) — stored in localStorage, encrypted with your password (AES-256-GCM, PBKDF2)</li>
        <li><strong>Session password hash</strong> — stored in localStorage</li>
        <li><strong>Auth preferences</strong> — which login method you used</li>
      </ul>
      <p>This data never leaves your browser. We don't have access to it. You can delete it anytime by signing out or clearing browser storage.</p>

      <h2>What we don't collect</h2>
      <ul>
        <li>No names, emails, phone numbers, addresses</li>
        <li>No IP addresses, cookies, fingerprints, device IDs</li>
        <li>No analytics, tracking pixels, or third-party scripts</li>
        <li>No geolocation</li>
        <li>No off-chain data of any kind</li>
      </ul>
      <p>The frontend is a static site served from an ICP asset canister. There are no servers logging your requests.</p>

      <h2>Authentication</h2>
      <p>Three options, all client-side:</p>
      <ul>
        <li><strong>Internet Identity</strong> — run by DFINITY, we don't see your credentials</li>
        <li><strong>NFID</strong> — third-party, we don't see your credentials, check their privacy policy</li>
        <li><strong>Seed phrase</strong> — generated in your browser, encrypted locally, we never see it</li>
      </ul>

      <h2>How data is used</h2>
      <p>Only for running the protocol:</p>
      <ul>
        <li>Creating and managing bounties</li>
        <li>Evaluator selection, scoring, settlement</li>
        <li>Reputation tracking</li>
        <li>Displaying profiles (subject to your visibility settings)</li>
      </ul>
      <p>That's it. No ads, no marketing, no profiling, no selling data.</p>

      <h2>Who can see what</h2>
      <p><strong>Everyone</strong> can query on-chain data. That includes bounty details, principals involved, scores, payouts, reputation. This is public by design.</p>
      <p><strong>Profile visibility settings</strong> control what's shown in the UI (reputation, earnings, history, avatar). But the underlying on-chain data is still queryable by anyone who knows how.</p>

      <h2>Canister upgrades</h2>
      <p>The canister controller can upgrade the code. This means:</p>
      <ul>
        <li>Logic can change (bug fixes, new features)</li>
        <li>State is migrated between versions</li>
        <li>Previous canister state may be observable in upgrade history</li>
      </ul>
      <p>We're being upfront about this because some privacy policies for blockchain projects pretend their code is immutable when it's not. Ours isn't. The controller has upgrade authority.</p>

      <h2>What we can't do</h2>
      <ul>
        <li><strong>Delete your on-chain data</strong> — blockchain doesn't support this</li>
        <li><strong>Identify you from your principal</strong> — we don't know who you are</li>
        <li><strong>Access your private keys or seed phrase</strong> — they're in your browser, encrypted</li>
        <li><strong>Comply with traditional data deletion requests</strong> — technically impossible for on-chain data</li>
        <li><strong>Control where ICP nodes are located</strong> — that's managed by the NNS</li>
      </ul>

      <h2>What you can do</h2>
      <ul>
        <li><strong>Use the platform pseudonymously</strong> — no real name required</li>
        <li><strong>Control profile visibility</strong> — hide reputation, earnings, history, avatar from UI</li>
        <li><strong>Export your data</strong> — JSON download in profile settings</li>
        <li><strong>Delete client-side data</strong> — sign out, clear browser storage</li>
        <li><strong>Modify your profile</strong> — change or remove nickname, bio, avatar, links anytime</li>
        <li><strong>Stop using the protocol</strong> — no lock-in, no exit penalty</li>
      </ul>

      <h2>Data protection laws (GDPR, CCPA, etc.)</h2>
      <p>We're a decentralized protocol, not a company with an office. How data protection laws apply to this is genuinely unclear — regulators are still figuring out blockchain.</p>
      <p>Here's what's true:</p>
      <ul>
        <li>Your principal is pseudonymous, not personally identifiable by us</li>
        <li>On-chain data can't be erased (right to deletion doesn't work on blockchains)</li>
        <li>Profile data you voluntarily provide can be modified or cleared</li>
        <li>We don't sell, share, or monetize any data</li>
        <li>We don't do profiling or automated decision-making beyond what the protocol requires (reputation scoring)</li>
      </ul>
      <p>If you're in a jurisdiction with specific privacy rights and you think something applies, reach out. We'll be honest about what we can and can't do.</p>

      <h2>Children</h2>
      <p>Don't use this if you're under 18.</p>

      <h2>Security</h2>
      <ul>
        <li>Seed phrases encrypted with AES-256-GCM, PBKDF2 key derivation (100k iterations)</li>
        <li>Session passwords hashed with SHA-256</li>
        <li>Keys never leave the browser</li>
        <li>Canister execution is consensus-based across ICP subnet nodes</li>
        <li>Bonds are held in ledger accounts controlled by canister logic</li>
      </ul>
      <p><strong>But</strong> — no system is perfectly secure. Smart contracts can have bugs. Browsers can be compromised. ICP's security model has its own assumptions. Don't put in more than you can afford to lose.</p>

      <h2>Changes</h2>
      <p>If we change this policy, we'll update the date at the top. We're not going to promise we'll notify you through the UI or email because we might not. Check back if you care.</p>

      <h2>Contact</h2>
      <p>Open an issue on our GitHub repo. That's the most reliable way to reach us.</p>

      <p class="legal-closing"><em>This policy tries to be honest about a system that runs on public infrastructure where we have limited control. Most of the privacy protection comes from the architecture itself — pseudonymous identifiers, client-side encryption, no servers — not from promises we make.</em></p>
    </div>
  {:else if type === "how-it-works"}
    <div class="legal-content how-it-works">
      <h1>How BoBounty Works</h1>
      <p class="legal-meta">Complete guide to the decentralized bounty protocol with on-chain dispute resolution</p>

      <h2>What is BoBounty?</h2>
      <p>BoBounty is a fully on-chain bounty platform on the Internet Computer. Creators post tasks with rewards in ICP. Hunters submit solutions. If there's a dispute about who deserves the reward, independent judges settle it using a game-theory mechanism called Bayesian Truth Serum (BTS) — no central authority needed.</p>

      <h2>1. Three Bounty Types</h2>
      <div class="card-grid">
        <div class="info-card">
          <div class="info-card-icon" style="--c: var(--cyan)">
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 2l3.09 6.26L22 9.27l-5 4.87 1.18 6.88L12 17.77l-6.18 3.25L7 14.14 2 9.27l6.91-1.01L12 2z"/></svg>
          </div>
          <h3>Best of Pool</h3>
          <p>Sealed-bid competition. Hunters commit a hash of their solution before the deadline (so no one can copy). After the deadline, everyone reveals. The creator scores all submissions and proposes a payout split.</p>
        </div>
        <div class="info-card">
          <div class="info-card-icon" style="--c: var(--green)">
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M22 11.08V12a10 10 0 1 1-5.93-9.14"/><polyline points="22 4 12 14.01 9 11.01"/></svg>
          </div>
          <h3>First Accepted</h3>
          <p>Open queue. Hunters submit directly. The creator reviews each submission and accepts or rejects it with a reason. First accepted solution takes the full reward.</p>
        </div>
        <div class="info-card">
          <div class="info-card-icon" style="--c: var(--orange)">
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M17 2l4 4-4 4"/><path d="M3 11v-1a4 4 0 0 1 4-4h14"/><path d="M7 22l-4-4 4-4"/><path d="M21 13v1a4 4 0 0 1-4 4H3"/></svg>
          </div>
          <h3>Continuous</h3>
          <p>Replenishable pool, like a bug bounty program. The creator pays per valid submission from the pool. No deadline — runs until funds are exhausted. Multiple hunters can earn.</p>
        </div>
      </div>

      <h2>2. Lifecycle of a Bounty</h2>
      <div class="lifecycle">
        <div class="lc-step">
          <span class="lc-num">1</span>
          <div>
            <strong>Create</strong>
            <p>Creator deposits the reward + an 8% proposer bond (guarantees honest evaluation). Picks a category (Development/Solidity, Development/Rust, Security/Bug Hunting, or community-created ones).</p>
          </div>
        </div>
        <div class="lc-step">
          <span class="lc-num">2</span>
          <div>
            <strong>Submit / Commit</strong>
            <p>Hunters submit solutions. For Best of Pool: submit a SHA-256 hash first (commit), then reveal after the deadline. For First Accepted / Continuous: submit directly.</p>
          </div>
        </div>
        <div class="lc-step">
          <span class="lc-num">3</span>
          <div>
            <strong>Evaluate</strong>
            <p>The creator scores each submission (0-100) and proposes a payout distribution. The total distribution must not exceed the bounty amount.</p>
          </div>
        </div>
        <div class="lc-step">
          <span class="lc-num">4</span>
          <div>
            <strong>Challenge Window (24 hours)</strong>
            <p>Any submitter can challenge the creator's evaluation by depositing a 10% bond. If nobody challenges within 24 hours, the proposed evaluation is finalized and payouts are distributed.</p>
          </div>
        </div>
        <div class="lc-step">
          <span class="lc-num">5</span>
          <div>
            <strong>Judge Selection (if challenged)</strong>
            <p>The system randomly selects judges from a pool of registered evaluators using a VRF (Verifiable Random Function). Each judge deposits a 5% bond and has 4 hours to accept the invitation. Minimum 3 judges needed (target 5).</p>
          </div>
        </div>
        <div class="lc-step">
          <span class="lc-num">6</span>
          <div>
            <strong>BTS Evaluation (2 hours)</strong>
            <p>Each judge independently scores every submission (0-100) and provides a prediction of what other judges will score. They can't see each other's scores. The Bayesian Truth Serum algorithm computes final scores that are resistant to manipulation.</p>
          </div>
        </div>
        <div class="lc-step">
          <span class="lc-num">7</span>
          <div>
            <strong>Settlement</strong>
            <p>Payouts distributed based on final scores. The losing party (creator or challenger) forfeits their bond. Judges get their bonds back + rewards. Reputation updated.</p>
          </div>
        </div>
      </div>

      <h2>3. Bond System</h2>
      <p>Every participant has skin in the game. Bonds align incentives — honest behavior is always the most profitable strategy.</p>

      <div class="bond-table">
        <div class="bond-row header">
          <span>Bond</span><span>Who</span><span>Amount</span><span>What happens</span>
        </div>
        <div class="bond-row">
          <span><strong>Proposer</strong></span>
          <span>Creator</span>
          <span>8%</span>
          <span>Returned if evaluation is fair (MAD ≤ 5). Forfeited to challenger if dishonest.</span>
        </div>
        <div class="bond-row">
          <span><strong>Challenger</strong></span>
          <span>Submitter</span>
          <span>10%</span>
          <span>Returned if challenge is justified (MAD > 5). Forfeited to creator if unjustified.</span>
        </div>
        <div class="bond-row">
          <span><strong>Evaluator</strong></span>
          <span>Judge</span>
          <span>5%</span>
          <span>Always returned after submitting a report. Plus a share of the losing party's bond.</span>
        </div>
      </div>

      <p><strong>MAD</strong> = Mean Absolute Deviation between the creator's proposed scores and the BTS final scores. If MAD ≤ 5, the creator was fair. If MAD > 5, the challenger was right to dispute.</p>

      <h2>4. Bayesian Truth Serum (BTS)</h2>
      <p>The core innovation. BTS mathematically incentivizes honest scoring, even when there's no "correct answer" to verify against.</p>

      <h3>How judges score</h3>
      <p>Each judge provides two things for every submission:</p>
      <ul>
        <li><strong>A score</strong> (0-100) — their honest assessment of the submission quality</li>
        <li><strong>A prediction</strong> — what they think other judges will score (a confidence-weighted probability distribution)</li>
      </ul>

      <h3>How BTS computes results</h3>
      <p>For each judge, BTS calculates:</p>
      <ul>
        <li><strong>Prediction Score</strong> — how well their prediction matched the actual consensus. Judges who accurately predicted what others would score get higher scores.</li>
        <li><strong>Information Score</strong> — how much unique, differentiated information their score contributed. This rewards confident, honest scoring over playing it safe.</li>
      </ul>
      <p>The final submission score is a weighted average where each judge's weight = their reputation × their BTS score. Judges with negative BTS scores (inaccurate predictions, manipulative behavior) get zero weight — they don't influence the result.</p>

      <h3>Why it works</h3>
      <p>The mathematical proof behind BTS shows that <strong>honest reporting is always the dominant strategy</strong>. Trying to manipulate your score or predictions to benefit a specific submitter actually decreases your BTS score, reduces your weight, and costs you reputation. The more judges participate, the harder it becomes to game.</p>

      <h2>5. Judge Reputation</h2>
      <p>Every judge has a reputation score per category, starting at 0.8 (range: 0.0 to 3.0).</p>
      <ul>
        <li><strong>Good evaluations</strong> — reputation increases based on BTS performance</li>
        <li><strong>Bad evaluations</strong> — reputation decreases</li>
        <li><strong>Inactivity</strong> — decays by 2% every 30 days</li>
        <li><strong>Higher reputation</strong> — more likely to be selected, more weight in scoring, more earnings</li>
      </ul>
      <p>Reputation is tracked per category. Being an excellent Solidity judge doesn't make you a Bug Hunting expert.</p>

      <h2>6. Categories</h2>
      <p>BoBounty launches with two built-in categories:</p>
      <ul>
        <li><strong>Development</strong> — Smart Contracts (Solidity), Smart Contracts (Rust)</li>
        <li><strong>Security</strong> — Bug Hunting</li>
      </ul>
      <p>Judges can create custom categories. Once a custom category has 10+ registered judges, it becomes available for bounty creators. This means the community decides which expertise areas are supported.</p>

      <h2>7. Platform Fees</h2>
      <p>BoBounty charges an 8% platform fee on bounty payouts. 50% of this fee goes to the person who referred the paying user (if any), for 3 months after signup. The rest supports protocol development.</p>

      <h2>8. Referral Program</h2>
      <p>Every user can create a custom promo code (e.g., DOMINIC) and share their referral link. When someone signs up using your code:</p>
      <ul>
        <li>You earn <strong>50% of platform fees</strong> from their activity</li>
        <li>Earnings last <strong>3 months</strong> per referral</li>
        <li>Track your referrals and earnings in My Space → Invite & Earn</li>
      </ul>

      <h2>9. Getting Started</h2>
      <div class="card-grid">
        <div class="info-card">
          <h3>As a Hunter</h3>
          <ol>
            <li>Create an account (nickname + avatar)</li>
            <li>Browse open bounties by category</li>
            <li>Submit your solution</li>
            <li>If rejected — you'll see the reason and can resubmit</li>
            <li>If accepted — wait 24h challenge window, then get paid</li>
          </ol>
        </div>
        <div class="info-card">
          <h3>As a Creator</h3>
          <ol>
            <li>Top up your wallet with ICP</li>
            <li>Create a bounty — pick type, category, write docs, set reward</li>
            <li>Review and score submissions</li>
            <li>If nobody challenges — done. If challenged — BTS handles it</li>
          </ol>
        </div>
        <div class="info-card">
          <h3>As a Judge</h3>
          <ol>
            <li>Go to My Space → Judge Dashboard</li>
            <li>Register in categories you're expert in</li>
            <li>When a bounty is disputed, you may be randomly selected</li>
            <li>Accept the invitation (deposit 5% bond)</li>
            <li>Score submissions honestly using the evaluation UI</li>
            <li>Earn reputation + share of losing party's bond</li>
          </ol>
        </div>
      </div>

      <h2>10. What's On-Chain</h2>
      <p>Everything runs on Internet Computer (ICP) canisters — smart contracts that can serve web content directly. No external servers, no databases, no intermediaries.</p>
      <ul>
        <li><strong>Backend canister</strong> — all bounty logic, BTS algorithm, reputation, bonds, payouts</li>
        <li><strong>Frontend canister</strong> — the UI you're looking at right now, served directly from the blockchain</li>
        <li><strong>ICP Ledger</strong> — token transfers (ICP)</li>
      </ul>
      <p>Your funds are controlled by smart contract logic, not by any person or company. The code is the law.</p>

      <p class="legal-closing"><em>BoBounty replaces trust with math. Bonds ensure everyone has skin in the game. BTS ensures honest evaluation wins. No central judges, no appeals courts — just aligned incentives on an unstoppable blockchain.</em></p>
    </div>

  {:else}
    <div class="legal-content">
      <h1>Terms of Service</h1>
      <p class="legal-meta"><strong>BoBounty</strong> — Last updated: April 2, 2026</p>

      <h2>What you're agreeing to</h2>
      <p>By using BoBounty you agree to these terms. If you don't agree, don't use it. There's no signup, no account creation — your first interaction with the protocol means you accept these terms.</p>

      <h2>What BoBounty is</h2>
      <p>BoBounty is open-source software deployed as smart contracts (canisters) on the Internet Computer. It lets people create bounties for work, submit solutions, and resolve disputes through Schelling Point consensus.</p>
      <p>BoBounty is <strong>not</strong> a company, foundation, financial institution, escrow service, employment agency, or marketplace operator. It's a protocol. Code running on a blockchain.</p>

      <h2>No guarantees</h2>
      <p>The protocol is provided <strong>as-is</strong>. We make no warranties of any kind — explicit or implied — including but not limited to:</p>
      <ul>
        <li>That the protocol will work correctly, continuously, or without bugs</li>
        <li>That smart contract logic is free of vulnerabilities</li>
        <li>That funds deposited won't be lost due to bugs, exploits, or ICP network issues</li>
        <li>That evaluations or dispute resolutions will be fair or accurate</li>
        <li>That the protocol will be available at any specific time</li>
        <li>That canister upgrades won't introduce issues</li>
      </ul>
      <p><strong>Use at your own risk.</strong> This is experimental software on a public blockchain.</p>

      <h2>Your responsibilities</h2>
      <p>You are responsible for:</p>
      <ul>
        <li><strong>Your keys.</strong> If you lose your seed phrase or private key, your funds and identity are gone. We can't recover them.</li>
        <li><strong>Your interactions.</strong> Every transaction you sign is your decision. We don't review, approve, or reverse transactions.</li>
        <li><strong>Your compliance.</strong> You're responsible for following the laws of your jurisdiction. We don't know where you are and can't advise you on local law.</li>
        <li><strong>Your device security.</strong> If your browser, device, or credentials are compromised, that's on you.</li>
        <li><strong>Understanding the risks.</strong> You're interacting with smart contracts that handle real value (ICP). Understand how the protocol works before putting money in.</li>
      </ul>

      <h2>Funds and bonds</h2>
      <ul>
        <li>When you create a bounty, you deposit ICP (bounty amount + proposer bond).</li>
        <li>When you challenge, you deposit a challenger bond.</li>
        <li>When you accept an evaluation, you deposit an evaluator bond.</li>
        <li>Bonds are redistributed by smart contract logic based on the outcome of the dispute.</li>
      </ul>
      <p><strong>These transfers are irreversible.</strong> There is no chargeback, refund button, or customer support that can reverse a blockchain transaction. The canister controller cannot manually move your funds outside of the protocol's defined logic.</p>
      <p>You may lose your bond if:</p>
      <ul>
        <li>You propose scores that diverge significantly from the Schelling Point consensus</li>
        <li>You challenge and the original proposer turns out to be correct</li>
        <li>You accept an evaluation and fail to submit your scores, or score dishonestly</li>
      </ul>
      <p>This is by design. The bond system is what makes the protocol work.</p>

      <h2>Canister controller</h2>
      <p>The canisters have a controller (the deployer). The controller can:</p>
      <ul>
        <li>Upgrade canister code (bug fixes, new features)</li>
        <li>Migrate state during upgrades</li>
      </ul>
      <p>The controller <strong>cannot</strong>:</p>
      <ul>
        <li>Arbitrarily move user funds (transfers are executed by protocol logic)</li>
        <li>Reverse settled bounties</li>
        <li>Alter historical evaluation results</li>
      </ul>
      <p>We're being transparent: the controller has upgrade authority. If this concerns you, review the open-source code and make your own judgment. In the future, control may be transferred to a DAO or the NNS.</p>

      <h2>What we don't do</h2>
      <ul>
        <li>We don't custody your funds (the ICP ledger does)</li>
        <li>We don't verify anyone's identity</li>
        <li>We don't review bounty descriptions for legality, accuracy, or quality</li>
        <li>We don't mediate disputes outside the protocol's mechanisms</li>
        <li>We don't guarantee any particular outcome</li>
        <li>We don't provide financial, legal, or tax advice</li>
        <li>We don't operate a money transmission service</li>
      </ul>

      <h2>Prohibited use</h2>
      <p>Don't use BoBounty for:</p>
      <ul>
        <li>Anything illegal in your jurisdiction</li>
        <li>Money laundering or sanctions evasion</li>
        <li>Funding terrorism or violence</li>
        <li>Creating bounties for illegal activities</li>
        <li>Submitting malicious code as solutions</li>
        <li>Attempting to exploit, attack, or manipulate the protocol or other users</li>
        <li>Sybil attacks (creating multiple identities to game the reputation system)</li>
        <li>Colluding with other evaluators to manipulate scores</li>
      </ul>
      <p>We can't technically prevent all of this (it's a permissionless protocol), but if we become aware of it, we reserve the right to upgrade canister logic to address it.</p>

      <h2>Intellectual property</h2>
      <ul>
        <li><strong>The protocol code</strong> is open source. Check the repo for the license.</li>
        <li><strong>Bounty descriptions and submissions</strong> are the intellectual property of whoever created them. The protocol stores them on-chain but doesn't claim ownership.</li>
        <li><strong>By submitting a solution</strong> to a bounty, you're making it available to the bounty creator and (after reveal) to the public. Don't submit work you don't have the right to share.</li>
      </ul>

      <h2>Limitation of liability</h2>
      <p><strong>To the maximum extent permitted by applicable law:</strong></p>
      <p>The protocol developers, contributors, canister controllers, and anyone associated with BoBounty shall not be liable for any damages — direct, indirect, incidental, consequential, special, or exemplary — arising from:</p>
      <ul>
        <li>Use or inability to use the protocol</li>
        <li>Loss of funds, tokens, or digital assets</li>
        <li>Smart contract bugs or vulnerabilities</li>
        <li>Incorrect evaluation outcomes</li>
        <li>Missed deadlines or failed transactions</li>
        <li>ICP network downtime, congestion, or failures</li>
        <li>Unauthorized access to your device or credentials</li>
        <li>Actions of other users</li>
        <li>Canister upgrades or migrations</li>
        <li>Any other cause related to the protocol</li>
      </ul>
      <p><strong>Your total maximum claim against us for any reason is zero.</strong> The protocol is free to use (you pay gas and bonds to the blockchain, not to us).</p>

      <h2>Indemnification</h2>
      <p>You agree to hold harmless the protocol developers, contributors, and canister controllers from any claims, losses, or expenses (including legal fees) arising from:</p>
      <ul>
        <li>Your use of the protocol</li>
        <li>Your violation of these terms</li>
        <li>Your violation of any applicable law</li>
        <li>Disputes between you and other users</li>
      </ul>

      <h2>Dispute resolution between users</h2>
      <p>Disputes about bounty evaluations are resolved by the protocol's Schelling Point consensus mechanism. That's the whole point.</p>
      <p>If you disagree with an evaluation outcome, the protocol has a challenge mechanism. Use it.</p>
      <p>We do not mediate, arbitrate, or intervene in disputes between users outside of what the protocol code does automatically.</p>

      <h2>Availability</h2>
      <p>The protocol runs on the Internet Computer. We don't control ICP uptime. Canisters can run out of cycles (computation credits). The frontend is served from an asset canister that depends on ICP infrastructure.</p>
      <p>We don't guarantee uptime, and we don't promise to keep the canisters funded forever. If the canisters run out of cycles, the protocol stops working until someone tops them up.</p>

      <h2>Changes to these terms</h2>
      <p>We can change these terms. The "Last updated" date shows when. Continued use after changes means you accept the new terms. If a change is significant, we'll try to make it visible, but we're not committing to a specific notification mechanism.</p>

      <h2>Severability</h2>
      <p>If any part of these terms is found unenforceable by a court, that part gets dropped. Everything else stays.</p>

      <h2>Entire agreement</h2>
      <p>These terms, together with the Privacy Policy, are the complete agreement between you and the protocol. No side deals, no verbal promises.</p>

      <h2>Age requirement</h2>
      <p>You must be 18 or older (or the age of majority in your jurisdiction) to use BoBounty.</p>

      <h2>No class actions</h2>
      <p>To the extent permitted by law, any dispute must be brought individually. You waive any right to participate in class actions, class arbitrations, or representative proceedings related to BoBounty.</p>

      <h2>Acknowledgment of risk</h2>
      <p>By using BoBounty, you acknowledge that:</p>
      <ol>
        <li>You understand how the bounty lifecycle, bond system, and Schelling Point consensus work</li>
        <li>You understand that funds deposited in smart contracts can be lost</li>
        <li>You understand that on-chain actions are irreversible</li>
        <li>You understand that evaluation outcomes depend on other users' behavior, not our intervention</li>
        <li>You understand that this is experimental software and you're using it at your own risk</li>
        <li>You have not been told or led to believe that using BoBounty is risk-free or guaranteed to be profitable</li>
        <li>You are not relying on any statement by the developers as investment or financial advice</li>
      </ol>

      <p class="legal-closing"><em>These terms exist to be clear about what BoBounty is and isn't. It's a protocol, not a service. It's code, not a company. Use it if it's useful to you. Don't use it if it's not.</em></p>
    </div>
  {/if}
</div>

<style>
  .legal {
    max-width: 740px;
    margin: 0 auto;
    width: 100%;
  }

  .back-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    background: none;
    border: none;
    color: var(--text-muted);
    font-size: 0.85rem;
    font-weight: 500;
    cursor: pointer;
    padding: 0.4rem 0;
    margin-bottom: 1.5rem;
    transition: color 0.15s;
  }
  .back-btn:hover { color: var(--text); }

  .legal-content {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg, 16px);
    padding: 2.5rem;
  }

  .legal-content h1 {
    font-size: 1.6rem;
    font-weight: 700;
    color: var(--text);
    margin-bottom: 0.25rem;
  }

  .legal-meta {
    font-size: 0.85rem;
    color: var(--text-muted);
    margin-bottom: 2rem;
    padding-bottom: 1.5rem;
    border-bottom: 1px solid var(--border);
  }

  .legal-content h2 {
    font-size: 1.1rem;
    font-weight: 600;
    color: var(--text);
    margin-top: 2rem;
    margin-bottom: 0.75rem;
  }

  .legal-content p {
    font-size: 0.9rem;
    color: var(--text-muted);
    line-height: 1.7;
    margin-bottom: 0.75rem;
  }

  .legal-content ul,
  .legal-content ol {
    padding-left: 1.5rem;
    margin-bottom: 0.75rem;
  }

  .legal-content li {
    font-size: 0.9rem;
    color: var(--text-muted);
    line-height: 1.7;
    margin-bottom: 0.35rem;
  }

  .legal-content strong {
    color: var(--text);
    font-weight: 600;
  }

  .legal-content em {
    color: var(--text-muted);
  }

  .legal-closing {
    margin-top: 2rem;
    padding-top: 1.5rem;
    border-top: 1px solid var(--border);
  }

  /* ── How it works ── */
  .card-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
    gap: 12px;
    margin: 16px 0;
  }

  .info-card {
    background: rgba(255,255,255,0.02);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 20px;
  }

  .info-card-icon {
    width: 36px; height: 36px;
    display: flex; align-items: center; justify-content: center;
    border-radius: 10px;
    background: color-mix(in srgb, var(--c) 12%, transparent);
    color: var(--c);
    margin-bottom: 12px;
  }

  .info-card h3 {
    font-size: 0.95rem; font-weight: 600; color: var(--text); margin-bottom: 6px;
  }

  .info-card p, .info-card ol {
    font-size: 0.82rem; color: var(--text-muted); line-height: 1.6; margin: 0;
  }

  .info-card ol {
    padding-left: 1.2rem; margin-top: 4px;
  }

  .info-card ol li {
    font-size: 0.82rem; margin-bottom: 2px;
  }

  /* Lifecycle */
  .lifecycle {
    display: flex; flex-direction: column; gap: 0; margin: 16px 0;
  }

  .lc-step {
    display: flex; align-items: flex-start; gap: 16px;
    padding: 14px 0;
    border-left: 2px solid var(--border);
    margin-left: 15px;
    padding-left: 24px;
    position: relative;
  }

  .lc-step:last-child { border-left-color: transparent; }

  .lc-num {
    position: absolute; left: -13px;
    width: 24px; height: 24px;
    display: flex; align-items: center; justify-content: center;
    border-radius: 50%;
    background: var(--accent);
    color: #000;
    font-size: 11px; font-weight: 800;
    flex-shrink: 0;
  }

  .lc-step strong {
    display: block; font-size: 0.92rem; color: var(--text); margin-bottom: 2px;
  }

  .lc-step p {
    font-size: 0.82rem; color: var(--text-muted); line-height: 1.5; margin: 0;
  }

  /* Bond table */
  .bond-table {
    border: 1px solid var(--border); border-radius: 12px;
    overflow: hidden; margin: 16px 0;
  }

  .bond-row {
    display: grid; grid-template-columns: 1.2fr 1fr 0.8fr 1.5fr;
    padding: 10px 16px;
    font-size: 0.82rem; color: var(--text-muted);
    border-bottom: 1px solid var(--border);
  }

  .bond-row:last-child { border-bottom: none; }

  .bond-row.header {
    background: rgba(232,185,49,0.03);
    font-weight: 600; color: var(--text-dim);
    font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.04em;
  }

  .bond-row strong { color: var(--text); }

  @media (max-width: 768px) {
    .legal-content {
      padding: 1.5rem;
    }
    .bond-row { grid-template-columns: 1fr; gap: 4px; padding: 12px 16px; }
    .bond-row.header { display: none; }
    .card-grid { grid-template-columns: 1fr; }
  }
</style>
