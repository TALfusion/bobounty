<script>
  let { onnavigate } = $props();

  function nav(view) {
    if (onnavigate) onnavigate(view);
  }
</script>

<footer class="footer">
  <div class="footer-inner">
    <!-- Top section with columns -->
    <div class="footer-top">
      <!-- Brand -->
      <div class="footer-brand">
        <div class="footer-logo">
          <span class="footer-logo-icon">B</span>
          <span class="footer-logo-text">BoBounty</span>
        </div>
        <p class="footer-desc">Decentralized bounty evaluation,<br/>fully on-chain.</p>
      </div>

      <!-- Columns -->
      <div class="footer-columns">
        <div class="footer-col">
          <h4>Platform</h4>
          <button onclick={() => nav("list")}>Browse Bounties</button>
          <button onclick={() => nav("create")}>Create Bounty</button>
          <button onclick={() => nav("admin")}>Admin Panel</button>
          <button onclick={() => nav("profile")}>Profile</button>
        </div>

        <div class="footer-col">
          <h4>Resources</h4>
          <a href="https://internetcomputer.org" target="_blank" rel="noopener">ICP Blockchain</a>
          <a href="https://identity.ic0.app" target="_blank" rel="noopener">Internet Identity</a>
          <a href="https://wiki.internetcomputer.org/wiki/BTS" target="_blank" rel="noopener">BTS Mechanism</a>
        </div>

        <div class="footer-col">
          <h4>Legal</h4>
          <button onclick={() => nav("privacy")}>Privacy Policy</button>
          <button onclick={() => nav("terms")}>Terms of Service</button>
        </div>
      </div>
    </div>

    <!-- Divider -->
    <div class="footer-divider"></div>

    <!-- Bottom bar with product links -->
    <div class="footer-bottom">
      <p class="footer-copy">&copy; 2025 BoBounty. Built on the Internet Computer.</p>
    </div>
  </div>
</footer>

<style>
  .footer {
    margin-top: auto;
    background: linear-gradient(180deg, var(--bg) 0%, #080a0d 100%);
    border-top: 1px solid var(--border);
  }

  .footer-inner {
    max-width: 1200px;
    margin: 0 auto;
    padding: 56px 32px 32px;
  }

  .footer-top {
    display: flex;
    gap: 80px;
    margin-bottom: 40px;
  }

  /* Brand */
  .footer-brand {
    min-width: 220px;
    flex-shrink: 0;
  }

  .footer-logo {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 14px;
  }

  .footer-logo-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 30px;
    height: 30px;
    background: var(--accent);
    color: #000;
    border-radius: 50%;
    font-size: 14px;
    font-weight: 800;
  }

  .footer-logo-text {
    font-size: 17px;
    font-weight: 700;
    color: var(--text);
    letter-spacing: -0.3px;
  }

  .footer-desc {
    font-size: 13px;
    color: var(--text-muted);
    line-height: 1.6;
  }

  /* Columns */
  .footer-columns {
    display: flex;
    gap: 48px;
    flex: 1;
  }

  .footer-col {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 120px;
  }

  .footer-col h4 {
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.8px;
    color: var(--text-dim);
    margin-bottom: 4px;
  }

  .footer-col button,
  .footer-col a {
    background: none;
    border: none;
    padding: 0;
    text-align: left;
    font-size: 13px;
    color: var(--text-muted);
    cursor: pointer;
    text-decoration: none;
    transition: color 0.15s;
    font-family: inherit;
  }

  .footer-col button:hover,
  .footer-col a:hover {
    color: var(--text);
  }

  .footer-soon-link {
    font-size: 13px;
    color: var(--text-muted);
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .soon-tag {
    font-size: 9px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.5px;
    color: var(--text-muted);
    background: rgba(255, 255, 255, 0.06);
    padding: 2px 7px;
    border-radius: 4px;
  }

  /* Divider */
  .footer-divider {
    height: 1px;
    background: var(--border);
    margin-bottom: 24px;
  }

  /* Bottom */
  .footer-bottom {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 16px;
  }

  .footer-products {
    display: flex;
    align-items: center;
    gap: 24px;
  }

  .footer-product {
    font-size: 13px;
    font-weight: 500;
    color: var(--text-muted);
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .footer-product.active {
    color: var(--accent);
    font-weight: 600;
  }

  .footer-product.disabled {
    opacity: 0.5;
  }

  .footer-copy {
    font-size: 12px;
    color: var(--text-muted);
    opacity: 0.5;
  }

  @media (max-width: 768px) {
    .footer-top {
      flex-direction: column;
      gap: 32px;
    }
    .footer-columns {
      flex-wrap: wrap;
      gap: 28px;
    }
    .footer-col { min-width: 140px; }
  }
</style>
