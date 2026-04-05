<script>
  import CropModal from '$lib/CropModal.svelte';
  import { authMethod, getEncryptedMnemonic, verifySessionPassword, setSessionPassword, saveEncryptedMnemonic, logout } from '$lib/auth.js';
  import { shortPrincipal, formatICP, principalToString, toPrincipal, fiatCurrency, FIAT_CURRENCIES, relativeTime, parseError } from '$lib/utils.js';
  import { TOKENS, parseTokenId, formatTokenAmount } from '$lib/tokens.js';
  import { toastSuccess } from '$lib/toast.svelte.js';
  import { isTelegramSubscribed, getTelegramSubscribeLink } from '$lib/notifications.js';
  import { onDestroy } from 'svelte';

  let { backend, principal, isOwn, onback, onbountyclick, onadmin, initialTab, showSettingsOnMount = false } = $props();

  let isAdmin = $state(false);
  async function checkAdmin() {
    if (!isOwn || !backend) return;
    try { await backend.get_platform_fees(); isAdmin = true; } catch { isAdmin = false; }
  }
  $effect(() => { if (isOwn) checkAdmin(); });

  let profile = $state(null);
  let reputation = $state([]);
  let loading = $state(true);
  let error = $state("");

  // Avatar
  let avatarUrl = $state("");
  let cropSrc = $state("");
  let savingAvatar = $state(false);

  // Settings modal
  let showSettings = $state(!!initialTab);
  let settingsTab = $state(initialTab || "profile");
  let openSections = $state(new Set(["account"])); // accordion state
  function toggleSection(s) {
    const next = new Set(openSections);
    if (next.has(s)) next.delete(s); else next.add(s);
    openSections = next;
  }
  let editNickname = $state("");
  let editBio = $state("");
  let editLinks = $state([]);
  let editAvatarUrl = $state("");
  let editVisibility = $state({ show_total_earned: true, show_total_spent: true, show_submitted: true, show_won: true, show_win_rate: true, show_created: true, show_bounty_history: true });
  let tgSubscribed = $state(false);
  let tgChecking = $state(false);

  // Referral / Affiliate
  let refStats = $state(null);
  let refLoading = $state(false);
  let refCopied = $state(false);
  let inviteLink = $derived(principal ? `${window.location.origin}/?ref=${principalToString(principal)}` : '');

  async function loadReferralStats() {
    if (!isOwn || !backend) return;
    refLoading = true;
    try {
      refStats = await backend.get_my_referral_stats();
    } catch { refStats = null; }
    refLoading = false;
  }

  function copyRefLink() {
    navigator.clipboard.writeText(inviteLink);
    refCopied = true;
    setTimeout(() => refCopied = false, 2000);
  }

  async function checkTgSubscription() {
    if (!isOwn || !principal) return;
    tgChecking = true;
    tgSubscribed = await isTelegramSubscribed(principalToString(principal));
    tgChecking = false;
  }

  $effect(() => { if (isOwn && principal) checkTgSubscription(); });
  let saving = $state(false);

  // Portfolio
  let portfolio = $state([]);
  let portfolioFilter = $state("all"); // "all" | "created" | "submitted" | "won" | "evaluated"
  let portfolioLimit = $state(10);
  let pinning = $state(false);

  let filteredPortfolio = $derived(() => {
    const items = portfolioFilter === "all" ? portfolio : portfolio.filter(e => e.role === portfolioFilter);
    return items;
  });
  let visiblePortfolio = $derived(() => filteredPortfolio().slice(0, portfolioLimit));
  let hasMorePortfolio = $derived(() => filteredPortfolio().length > portfolioLimit);

  let pinnedEntries = $derived(() => {
    if (!profile) return [];
    const ids = (profile.pinned_bounties || []).map(Number);
    return portfolio.filter(e => ids.includes(Number(e.bounty_id)));
  });

  // Activity timeline (derived from portfolio, newest first, max 20)
  let timelineExpanded = $state(false);
  let timeline = $derived(() => {
    const limit = timelineExpanded ? 50 : 8;
    return portfolio.slice(0, limit);
  });

  // Achievements
  const ACHIEVEMENTS = [
    { id: "first_bounty", name: "First Steps", desc: "Created your first bounty", icon: "🚀", check: (p) => Number(p.bounties_created) >= 1 },
    { id: "first_win", name: "Victor", desc: "Won your first bounty", icon: "🏆", check: (p) => Number(p.bounties_won) >= 1 },
    { id: "5_wins", name: "Streak Hunter", desc: "Won 5 bounties", icon: "🔥", check: (p) => Number(p.bounties_won) >= 5 },
    { id: "10_submissions", name: "Prolific", desc: "Submitted to 10 bounties", icon: "⚡", check: (p) => Number(p.bounties_submitted) >= 10 },
    { id: "50_win_rate", name: "Sharpshooter", desc: "50%+ win rate (min 5)", icon: "🎯", check: (p) => Number(p.bounties_submitted) >= 5 && Number(p.bounties_won) / Number(p.bounties_submitted) >= 0.5 },
    { id: "creator_10", name: "Patron", desc: "Created 10 bounties", icon: "💎", check: (p) => Number(p.bounties_created) >= 10 },
    { id: "evaluator_5", name: "Judge", desc: "Completed 5 evaluations", icon: "⚖️", check: (p) => Number(p.evaluations_done) >= 5 },
    { id: "multi_cat", name: "Renaissance", desc: "Won in 3+ categories", icon: "🌟", check: (p, port) => new Set(port.filter(e => e.role === "won").map(e => e.category)).size >= 3 },
    { id: "high_rep", name: "Trusted", desc: "2.0+ reputation", icon: "🛡️", check: (p, port, rep) => rep.some(([_, m]) => m >= 2.0) },
    { id: "big_spender", name: "Big Spender", desc: "Spent 100+ ICP", icon: "💰", check: (p) => Number(p.total_spent) >= 10_000_000_000 },
  ];

  let earnedBadges = $derived(() => {
    if (!profile) return [];
    return ACHIEVEMENTS.filter(a => a.check(profile, portfolio, reputation));
  });

  async function loadPortfolio() {
    try {
      const pid = toPrincipal(principal);
      if (pid) portfolio = await backend.get_user_portfolio(pid);
    } catch (e) { console.error('Failed to load portfolio:', e); }
  }

  async function togglePin(bountyId) {
    if (!isOwn || pinning) return;
    pinning = true;
    try {
      const current = (profile.pinned_bounties || []).map(Number);
      const id = Number(bountyId);
      const updated = current.includes(id) ? current.filter(x => x !== id) : [...current, id].slice(0, 6);
      await backend.update_pinned_bounties(updated.map(BigInt));
      profile.pinned_bounties = updated.map(BigInt);
      toastSuccess(current.includes(id) ? "Unpinned" : "Pinned to featured");
    } catch (e) { console.error(e); }
    pinning = false;
  }

  function isPinned(bountyId) {
    return (profile?.pinned_bounties || []).map(Number).includes(Number(bountyId));
  }

  // Legacy aliases
  let myCreatedBounties = $state([]);
  let mySubmittedBounties = $state([]);
  let bountyTab = $state("created");
  let expandedBountySubmission = $state(null);

  function getPhaseLabel(b) {
    const p = b.phase;
    if (p.Commit !== undefined) return "Open";
    if (p.Reveal !== undefined) return "Reveal";
    if (p.ChallengeWindow !== undefined) return "Challenge";
    if (p.EvaluatorAcceptance !== undefined) return "Evaluating";
    if (p.BtsEvaluation !== undefined) return "BTS";
    if (p.Settled !== undefined) return "Settled";
    return "Cancelled";
  }

  const phaseColorMap = { Open: "var(--cyan)", Reveal: "var(--orange)", Challenge: "var(--yellow)",
    Evaluating: "var(--purple, #a855f7)", BTS: "var(--red)", Settled: "var(--green)", Cancelled: "var(--text-muted)" };

  function getPhaseColor(b) {
    return phaseColorMap[getPhaseLabel(b)] || "var(--text-muted)";
  }

  function getPhaseColorByEntry(entry) {
    return phaseColorMap[getPhaseLabel(entry)] || "var(--text-muted)";
  }

  // Security
  let seedPassword = $state("");
  let seedPhrase = $state("");
  let seedError = $state("");
  let seedRevealed = $state(false);
  let seedLoading = $state(false);
  let seedCopied = $state(false);
  let currentPassword = $state("");
  let newPassword = $state("");
  let confirmPassword = $state("");
  let passwordError = $state("");
  let passwordSuccess = $state(false);
  let passwordLoading = $state(false);

  // Auth method
  let currentAuthMethod = $state(null);
  const unsubAuth = authMethod.subscribe(v => { currentAuthMethod = v; });
  onDestroy(() => unsubAuth());

  async function load() {
    loading = true;
    try {
      const profileResult = isOwn ? await backend.get_my_profile() : await backend.get_profile(principal);
      let repResult = [];
      try {
        const pid = toPrincipal(principal);
        if (pid) repResult = await backend.get_reputation_map(pid);
      } catch (_) {}
      profile = profileResult.length > 0 ? profileResult[0] : null;
      reputation = repResult;
      if (profile) {
        editNickname = profile.nickname;
        editBio = profile.bio;
        editAvatarUrl = profile.avatar_url;
        editVisibility = { ...profile.visibility };
        editLinks = profile.links ? [...profile.links] : [];
        if (profile.avatar && profile.avatar.length > 0) {
          const bytes = new Uint8Array(profile.avatar[0]);
          if (avatarUrl) URL.revokeObjectURL(avatarUrl);
          avatarUrl = URL.createObjectURL(new Blob([bytes]));
        } else {
          avatarUrl = "";
        }
      }
    } catch (e) { console.error(e); }
    loading = false;
    if (showSettingsOnMount && profile) {
      showSettings = true;
      settingsTab = "profile";
    }
    loadPortfolio();
  }

  async function save() {
    error = ""; saving = true;
    try {
      await backend.update_profile(editNickname, editAvatarUrl, editBio, editVisibility);
      showSettings = false;
      await load();
    } catch (e) { error = parseError(e); }
    saving = false;
  }

  async function setupProfile() {
    saving = true;
    try {
      await backend.update_profile(editNickname || "Anonymous", "", "", editVisibility);
      await load();
    } catch (e) { error = parseError(e); }
    saving = false;
  }

  function toggleVis(key) { editVisibility = { ...editVisibility, [key]: !editVisibility[key] }; }

  // Links
  const PLATFORMS = [
    { value: "github", label: "GitHub", icon: "M12 2C6.477 2 2 6.484 2 12.017c0 4.425 2.865 8.18 6.839 9.504.5.092.682-.217.682-.483 0-.237-.008-.868-.013-1.703-2.782.605-3.369-1.343-3.369-1.343-.454-1.158-1.11-1.466-1.11-1.466-.908-.62.069-.608.069-.608 1.003.07 1.531 1.032 1.531 1.032.892 1.53 2.341 1.088 2.91.832.092-.647.35-1.088.636-1.338-2.22-.253-4.555-1.113-4.555-4.951 0-1.093.39-1.988 1.029-2.688-.103-.253-.446-1.272.098-2.65 0 0 .84-.27 2.75 1.026A9.564 9.564 0 0112 6.844c.85.004 1.705.115 2.504.337 1.909-1.296 2.747-1.027 2.747-1.027.546 1.379.202 2.398.1 2.651.64.7 1.028 1.595 1.028 2.688 0 3.848-2.339 4.695-4.566 4.943.359.309.678.92.678 1.855 0 1.338-.012 2.419-.012 2.747 0 .268.18.58.688.482A10.019 10.019 0 0022 12.017C22 6.484 17.522 2 12 2z", placeholder: "https://github.com/username" },
    { value: "linkedin", label: "LinkedIn", icon: "M20.447 20.452h-3.554v-5.569c0-1.328-.027-3.037-1.852-3.037-1.853 0-2.136 1.445-2.136 2.939v5.667H9.351V9h3.414v1.561h.046c.477-.9 1.637-1.85 3.37-1.85 3.601 0 4.267 2.37 4.267 5.455v6.286zM5.337 7.433c-1.144 0-2.063-.926-2.063-2.065 0-1.138.92-2.063 2.063-2.063 1.14 0 2.064.925 2.064 2.063 0 1.139-.925 2.065-2.064 2.065zm1.782 13.019H3.555V9h3.564v11.452zM22.225 0H1.771C.792 0 0 .774 0 1.729v20.542C0 23.227.792 24 1.771 24h20.451C23.2 24 24 23.227 24 22.271V1.729C24 .774 23.2 0 22.222 0h.003z", placeholder: "https://linkedin.com/in/username" },
    { value: "twitter", label: "X (Twitter)", icon: "M18.244 2.25h3.308l-7.227 8.26 8.502 11.24H16.17l-5.214-6.817L4.99 21.75H1.68l7.73-8.835L1.254 2.25H8.08l4.713 6.231zm-1.161 17.52h1.833L7.084 4.126H5.117z", placeholder: "https://x.com/username" },
    { value: "telegram", label: "Telegram", icon: "M11.944 0A12 12 0 0 0 0 12a12 12 0 0 0 12 12 12 12 0 0 0 12-12A12 12 0 0 0 12 0a12 12 0 0 0-.056 0zm4.962 7.224c.1-.002.321.023.465.14a.506.506 0 0 1 .171.325c.016.093.036.306.02.472-.18 1.898-.962 6.502-1.36 8.627-.168.9-.499 1.201-.82 1.23-.696.065-1.225-.46-1.9-.902-1.056-.693-1.653-1.124-2.678-1.8-1.185-.78-.417-1.21.258-1.91.177-.184 3.247-2.977 3.307-3.23.007-.032.014-.15-.056-.212s-.174-.041-.249-.024c-.106.024-1.793 1.14-5.061 3.345-.48.33-.913.49-1.302.48-.428-.008-1.252-.241-1.865-.44-.752-.245-1.349-.374-1.297-.789.027-.216.325-.437.893-.663 3.498-1.524 5.83-2.529 6.998-3.014 3.332-1.386 4.025-1.627 4.476-1.635z", placeholder: "https://t.me/username" },
    { value: "discord", label: "Discord", icon: "M20.317 4.3698a19.7913 19.7913 0 00-4.8851-1.5152.0741.0741 0 00-.0785.0371c-.211.3753-.4447.8648-.6083 1.2495-1.8447-.2762-3.68-.2762-5.4868 0-.1636-.3933-.4058-.8742-.6177-1.2495a.077.077 0 00-.0785-.037 19.7363 19.7363 0 00-4.8852 1.515.0699.0699 0 00-.0321.0277C.5334 9.0458-.319 13.5799.0992 18.0578a.0824.0824 0 00.0312.0561c2.0528 1.5076 4.0413 2.4228 5.9929 3.0294a.0777.0777 0 00.0842-.0276c.4616-.6304.8731-1.2952 1.226-1.9942a.076.076 0 00-.0416-.1057c-.6528-.2476-1.2743-.5495-1.8722-.8923a.077.077 0 01-.0076-.1277c.1258-.0943.2517-.1923.3718-.2914a.0743.0743 0 01.0776-.0105c3.9278 1.7933 8.18 1.7933 12.0614 0a.0739.0739 0 01.0785.0095c.1202.099.246.1981.3728.2924a.077.077 0 01-.0066.1276 12.2986 12.2986 0 01-1.873.8914.0766.0766 0 00-.0407.1067c.3604.698.7719 1.3628 1.225 1.9932a.076.076 0 00.0842.0286c1.961-.6067 3.9495-1.5219 6.0023-3.0294a.077.077 0 00.0313-.0552c.5004-5.177-.8382-9.6739-3.5485-13.6604a.061.061 0 00-.0312-.0286z", placeholder: "discord.gg/invite" },
    { value: "website", label: "Website", icon: "M12 2C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm-1 17.93c-3.95-.49-7-3.85-7-7.93 0-.62.08-1.21.21-1.79L9 15v1c0 1.1.9 2 2 2v1.93zm6.9-2.54c-.26-.81-1-1.39-1.9-1.39h-1v-3c0-.55-.45-1-1-1H8v-2h2c.55 0 1-.45 1-1V7h2c1.1 0 2-.9 2-2v-.41c2.93 1.19 5 4.06 5 7.41 0 2.08-.8 3.97-2.1 5.39z", placeholder: "https://yoursite.com" },
  ];

  // Trusted domains per platform
  const TRUSTED_DOMAINS = {
    github: ["github.com"],
    linkedin: ["linkedin.com", "www.linkedin.com"],
    twitter: ["x.com", "twitter.com"],
    telegram: ["t.me", "telegram.me"],
    discord: ["discord.gg", "discord.com"],
    website: [], // any domain allowed but still warned
  };

  function validateLinkUrl(platform, url) {
    if (!url.trim()) return null; // empty = skip
    try {
      const u = new URL(url);
      const trusted = TRUSTED_DOMAINS[platform] || [];
      if (trusted.length === 0) return null; // website = anything
      const host = u.hostname.replace(/^www\./, '');
      if (trusted.some(d => host === d || host.endsWith('.' + d))) return null;
      return `Must be a ${PLATFORMS.find(p => p.value === platform)?.label} URL (${trusted.join(', ')})`;
    } catch {
      return "Invalid URL";
    }
  }

  let linkErrors = $derived(editLinks.map(l => validateLinkUrl(l.platform, l.url)));
  let hasLinkErrors = $derived(linkErrors.some(e => e !== null));

  // External link warning
  let pendingUrl = $state("");
  let showLinkWarning = $state(false);

  function handleExternalLink(e, url, platform) {
    e.preventDefault();
    const trusted = TRUSTED_DOMAINS[platform] || [];
    try {
      const u = new URL(url);
      const host = u.hostname.replace(/^www\./, '');
      const isTrusted = trusted.some(d => host === d || host.endsWith('.' + d));
      if (isTrusted) {
        window.open(url, '_blank', 'noopener');
      } else {
        pendingUrl = url;
        showLinkWarning = true;
      }
    } catch {
      pendingUrl = url;
      showLinkWarning = true;
    }
  }

  function confirmExternalLink() {
    window.open(pendingUrl, '_blank', 'noopener');
    showLinkWarning = false;
    pendingUrl = "";
  }

  function addLink() {
    if (editLinks.length >= 10) return;
    editLinks = [...editLinks, { platform: "github", url: "" }];
  }

  function removeLink(idx) {
    editLinks = editLinks.filter((_, i) => i !== idx);
  }

  async function saveLinks() {
    if (hasLinkErrors) { error = "Fix link errors before saving"; return; }
    saving = true; error = "";
    try {
      await backend.update_links(editLinks.filter(l => l.url.trim()));
      await load();
      showSettings = false;
    } catch (e) { error = parseError(e); }
    saving = false;
  }

  function handleAvatarSelect(e) {
    const file = e.target.files[0];
    if (!file) return;
    if (cropSrc) URL.revokeObjectURL(cropSrc);
    cropSrc = URL.createObjectURL(file);
    e.target.value = '';
  }
  function handleCropReupload(e) {
    const file = e.target.files[0];
    if (!file) return;
    if (cropSrc) URL.revokeObjectURL(cropSrc);
    cropSrc = URL.createObjectURL(file);
    e.target.value = '';
  }
  async function handleCropConfirm(blob) {
    if (cropSrc) URL.revokeObjectURL(cropSrc);
    cropSrc = '';
    savingAvatar = true; error = '';
    try {
      const buffer = await blob.arrayBuffer();
      await backend.update_avatar([...new Uint8Array(buffer)]);
      if (avatarUrl) URL.revokeObjectURL(avatarUrl);
      avatarUrl = URL.createObjectURL(blob);
    } catch (e) { error = 'Failed to upload avatar: ' + parseError(e); }
    savingAvatar = false;
  }
  function handleCropCancel() { if (cropSrc) URL.revokeObjectURL(cropSrc); cropSrc = ''; }

  function copyPrincipal() {
    navigator.clipboard.writeText(principalToString(principal));
    toastSuccess('Copied!');
  }

  let level = $derived(profile ? getLevel(profile) : { name: "Newcomer", color: "var(--text-dim)" });

  // Role detection
  let isHunter = $derived(!!profile); // always show for everyone
  let isCreator = $derived(profile && Number(profile.bounties_created) > 0);
  let isEval = $derived(reputation.length > 0 || (profile && Number(profile.evaluations_done) > 0));
  let roles = $derived([
    isHunter ? "hunter" : null,
    isCreator ? "creator" : null,
    isEval ? "evaluator" : null,
  ].filter(Boolean));
  let activeRole = $state(null);

  // Auto-select first role
  $effect(() => {
    if (roles.length > 0 && (!activeRole || !roles.includes(activeRole))) {
      activeRole = roles[0];
    }
  });

  let winRate = $derived(profile && Number(profile.bounties_submitted) > 0
    ? Math.round(Number(profile.bounties_won) / Number(profile.bounties_submitted) * 100)
    : 0
  );

  const roleLabels = { hunter: "Bounty Hunter", creator: "Bounty Creator", evaluator: "Judge" };
  const roleIcons = {
    hunter: '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="10"/><path d="M8 14s1.5 2 4 2 4-2 4-2"/><line x1="9" y1="9" x2="9.01" y2="9"/><line x1="15" y1="9" x2="15.01" y2="9"/></svg>',
    creator: '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 2L2 7l10 5 10-5-10-5z"/><path d="M2 17l10 5 10-5"/><path d="M2 12l10 5 10-5"/></svg>',
    evaluator: '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M22 11.08V12a10 10 0 1 1-5.93-9.14"/><polyline points="22 4 12 14.01 9 11.01"/></svg>',
  };
  const roleColors = { hunter: "var(--green)", creator: "var(--accent)", evaluator: "var(--cyan)" };

  function getLevel(p) {
    const t = Number(p.bounties_created) + Number(p.bounties_submitted) + Number(p.bounties_won) + Number(p.evaluations_done);
    if (t >= 50) return { name: "Expert", color: "var(--accent)" };
    if (t >= 20) return { name: "Veteran", color: "#34c759" };
    if (t >= 5) return { name: "Active", color: "#68b5b5" };
    return { name: "Newcomer", color: "var(--text-dim)" };
  }

  // Security actions
  async function recoverSeed() {
    seedError = ""; seedLoading = true;
    try {
      const m = await getEncryptedMnemonic(seedPassword);
      if (m) { seedPhrase = m; seedRevealed = true; }
      else { seedError = "Wrong password or no saved seed phrase"; }
    } catch { seedError = "Decryption failed"; }
    seedLoading = false;
  }
  function copySeed() {
    navigator.clipboard.writeText(seedPhrase);
    toastSuccess('Seed phrase copied!');
  }
  function resetSeedState() {
    seedPassword = ""; seedPhrase = ""; seedError = ""; seedRevealed = false; seedCopied = false;
  }

  async function changePassword() {
    passwordError = ""; passwordSuccess = false; passwordLoading = true;
    try {
      if (newPassword.length < 6) { passwordError = "Min 6 characters"; passwordLoading = false; return; }
      if (newPassword !== confirmPassword) { passwordError = "Passwords don't match"; passwordLoading = false; return; }
      const valid = await verifySessionPassword(currentPassword);
      if (!valid) { passwordError = "Current password is incorrect"; passwordLoading = false; return; }
      const mnemonic = await getEncryptedMnemonic(currentPassword);
      if (mnemonic) await saveEncryptedMnemonic(mnemonic, newPassword);
      await setSessionPassword(newPassword);
      passwordSuccess = true;
      setTimeout(() => { passwordSuccess = false; currentPassword = ""; newPassword = ""; confirmPassword = ""; }, 2000);
    } catch { passwordError = "Failed to change password"; }
    passwordLoading = false;
  }

  function exportData() {
    const data = {
      principal: principalToString(principal),
      profile: profile ? { nickname: profile.nickname, bio: profile.bio, total_earned: formatICP(profile.total_earned), total_spent: formatICP(profile.total_spent), bounties_created: Number(profile.bounties_created), bounties_submitted: Number(profile.bounties_submitted), bounties_won: Number(profile.bounties_won), evaluations_done: Number(profile.evaluations_done) } : null,
      reputation: reputation.map(([c, r]) => ({ category: c, multiplier: r })),
      exported_at: new Date().toISOString(),
    };
    const blob = new Blob([JSON.stringify(data, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url; a.download = `bobounty-profile-${Date.now()}.json`; a.click();
    URL.revokeObjectURL(url);
  }

  function openSettings(tab = "profile") {
    settingsTab = tab;
    resetSeedState();
    passwordError = ""; passwordSuccess = false;
    currentPassword = ""; newPassword = ""; confirmPassword = "";
    showSettings = true;
  }

  $effect(() => { load(); });
</script>

<div class="profile-page">
  {#if loading}
    <div class="loading-state"><div class="spinner"></div></div>
  {:else if !profile && isOwn && initialTab !== "settings"}
    <div class="setup-page">
      <div class="setup-glow"></div>
      <div class="setup-card">
        <div class="setup-icon">&#128100;</div>
        <h2>Set up your profile</h2>
        <p class="setup-sub">Choose a nickname to get started on BoBounty.</p>
        {#if error}<div class="error-msg">{error}</div>{/if}
        <div class="field">
          <label for="setup-nick">Nickname</label>
          <input id="setup-nick" type="text" bind:value={editNickname} maxlength="50" placeholder="satoshi" />
        </div>
        <button class="primary-btn" onclick={setupProfile} disabled={saving || !editNickname.trim()}>
          {saving ? "Creating..." : "Continue"}
        </button>
      </div>
    </div>
  {:else if !profile}
    <div class="empty-state">
      <h3>User not found</h3>
      <p>This user hasn't registered yet.</p>
    </div>
  {:else}
    <div class="profile-layout">
      <!-- Hero -->
      <div class="hero">
        <div class="hero-glow"></div>
        <div class="hero-content">
          <div class="avatar-wrapper">
            {#if isOwn}
              <label class="avatar-clickable" title="Change avatar">
                {#if avatarUrl}
                  <img src={avatarUrl} alt="" class="avatar" />
                {:else}
                  <div class="avatar-fallback">{profile.nickname ? profile.nickname.charAt(0).toUpperCase() : "?"}</div>
                {/if}
                <div class="avatar-hover-icon">
                  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M23 19a2 2 0 01-2 2H3a2 2 0 01-2-2V8a2 2 0 012-2h4l2-3h6l2 3h4a2 2 0 012 2z"/><circle cx="12" cy="13" r="4"/></svg>
                </div>
                <input type="file" accept="image/png,image/jpeg,image/webp" onchange={handleAvatarSelect} hidden />
              </label>
            {:else if avatarUrl}
              <img src={avatarUrl} alt="" class="avatar" />
            {:else}
              <div class="avatar-fallback">{profile.nickname ? profile.nickname.charAt(0).toUpperCase() : "?"}</div>
            {/if}
            <span class="level-badge" style="background: {level.color}">{level.name}</span>
          </div>
          <div class="hero-info">
            <h1>{profile.nickname || "Anonymous"}</h1>
            <button class="pid-btn" onclick={copyPrincipal} title="Copy principal">
              {shortPrincipal(principal)}
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg>
            </button>
            {#if profile.bio}<p class="hero-bio">{profile.bio}</p>{/if}
            {#if profile.links?.length > 0}
              <div class="hero-links">
                {#each profile.links as link}
                  {@const pl = PLATFORMS.find(p => p.value === link.platform)}
                  <a href={link.url} class="hero-link" title={pl?.label || link.platform}
                     onclick={(e) => handleExternalLink(e, link.url, link.platform)}>
                    <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor"><path d={pl?.icon || ""}/></svg>
                  </a>
                {/each}
              </div>
            {/if}
          </div>
          {#if isOwn}
            <button class="edit-profile-btn" onclick={() => openSettings("profile")}>
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M11 4H4a2 2 0 00-2 2v14a2 2 0 002 2h14a2 2 0 002-2v-7"/><path d="M18.5 2.5a2.121 2.121 0 013 3L12 15l-4 1 1-4 9.5-9.5z"/></svg>
              Edit Profile
            </button>
          {/if}
        </div>
      </div>

      <!-- Achievements -->
      {#if earnedBadges().length > 0 || isOwn}
        <div class="badges-section">
          <h3 class="section-title">Achievements</h3>
          <div class="badges-row">
            {#each ACHIEVEMENTS as badge}
              {@const earned = earnedBadges().some(b => b.id === badge.id)}
              {#if earned || isOwn}
                <div class="badge-item" class:earned class:locked={!earned} title={badge.desc}>
                  <span class="badge-icon">{earned ? badge.icon : "?"}</span>
                  <span class="badge-name">{earned ? badge.name : "???"}</span>
                </div>
              {/if}
            {/each}
          </div>
        </div>
      {/if}

      <!-- Featured / Pinned Work -->
      {#if pinnedEntries().length > 0}
        <div class="featured-section">
          <h3 class="section-title">Featured Work</h3>
          <div class="featured-grid">
            {#each pinnedEntries() as entry}
              {@const tk = parseTokenId(entry.token)}
              <div class="featured-card" onclick={() => onbountyclick?.({ id: entry.bounty_id })}>
                <div class="featured-top">
                  <span class="p-role-tag {entry.role}">{entry.role}</span>
                  <span class="p-phase" style="color: {getPhaseColorByEntry(entry)}">{getPhaseLabel(entry)}</span>
                </div>
                <p class="featured-desc">{entry.description}</p>
                <div class="featured-bottom">
                  <span class="p-category">{entry.category}</span>
                  <span class="p-amount">{formatTokenAmount(entry.amount, tk)} {TOKENS[tk].symbol}</span>
                  {#if Number(entry.payout) > 0}
                    <span class="p-payout">+{formatTokenAmount(entry.payout, tk)}</span>
                  {/if}
                </div>
                {#if isOwn}
                  <button class="pin-btn pinned" onclick={(e) => { e.stopPropagation(); togglePin(entry.bounty_id); }} title="Unpin">
                    <svg width="14" height="14" viewBox="0 0 24 24" fill="var(--accent)" stroke="var(--accent)" stroke-width="2"><path d="M12 2l3.09 6.26L22 9.27l-5 4.87 1.18 6.88L12 17.77l-6.18 3.25L7 14.14 2 9.27l6.91-1.01L12 2z"/></svg>
                  </button>
                {/if}
              </div>
            {/each}
          </div>
        </div>
      {/if}

      <!-- Activity Timeline -->
      {#if portfolio.length > 0 && (isOwn || profile?.visibility?.show_bounty_history !== false)}
        <div class="timeline-section">
          <h3 class="section-title">Activity</h3>
          <div class="timeline">
            {#each timeline() as entry}
              {@const tk = parseTokenId(entry.token)}
              <div class="tl-item" onclick={() => onbountyclick?.({ id: entry.bounty_id })}>
                <div class="tl-dot {entry.role}"></div>
                <div class="tl-content">
                  <span class="tl-action">
                    {entry.role === "created" ? "Created" : entry.role === "won" ? "Won" : entry.role === "evaluated" ? "Evaluated" : "Submitted to"}
                    bounty #{Number(entry.bounty_id)}
                  </span>
                  <span class="tl-desc">{entry.category} — {formatTokenAmount(entry.amount, tk)} {TOKENS[tk].symbol}</span>
                  {#if Number(entry.payout) > 0}<span class="tl-payout">+{formatTokenAmount(entry.payout, tk)} {TOKENS[tk].symbol}</span>{/if}
                  <span class="tl-time">{relativeTime(entry.created_at)}</span>
                </div>
              </div>
            {/each}
          </div>
          {#if portfolio.length > 8}
            <button class="show-more-btn" onclick={() => timelineExpanded = !timelineExpanded}>
              {timelineExpanded ? "Show less" : `Show all (${portfolio.length})`}
            </button>
          {/if}
        </div>
      {/if}

      <!-- Role Tabs (hide if only hunter) -->
      {#if roles.length > 1}
        <div class="role-tabs">
          {#each roles as role}
            <button
              class="role-tab"
              class:active={activeRole === role}
              style="--rc: {roleColors[role]}"
              onclick={() => activeRole = role}
            >
              <span class="role-tab-icon">{@html roleIcons[role]}</span>
              {roleLabels[role]}
            </button>
          {/each}
        </div>
      {/if}

      {#if roles.length > 0}

        <div class="role-content">
          {#if activeRole === "hunter"}
            <div class="role-stats">
              <div class="rs-card highlight" style="--rc: var(--green)">
                {#if isOwn}<span class="card-vis" class:hidden={!profile.visibility.show_total_earned}>{profile.visibility.show_total_earned ? "Visible" : "Hidden"}</span>{/if}
                <span class="rs-value">{formatICP(profile.total_earned)}</span>
                <span class="rs-unit">ICP</span>
                <span class="rs-label">Total Earned</span>
              </div>
              <div class="rs-card">
                {#if isOwn}<span class="card-vis" class:hidden={!profile.visibility.show_submitted}>{profile.visibility.show_submitted ? "Visible" : "Hidden"}</span>{/if}
                <span class="rs-value">{Number(profile.bounties_submitted)}</span>
                <span class="rs-label">Submitted</span>
              </div>
              <div class="rs-card">
                {#if isOwn}<span class="card-vis" class:hidden={!profile.visibility.show_won}>{profile.visibility.show_won ? "Visible" : "Hidden"}</span>{/if}
                <span class="rs-value">{Number(profile.bounties_won)}</span>
                <span class="rs-label">Won</span>
              </div>
              <div class="rs-card">
                {#if isOwn}<span class="card-vis" class:hidden={!profile.visibility.show_win_rate}>{profile.visibility.show_win_rate ? "Visible" : "Hidden"}</span>{/if}
                <span class="rs-value">{winRate}%</span>
                <span class="rs-label">Win Rate</span>
              </div>
            </div>

          {:else if activeRole === "creator"}
            <div class="role-stats">
              <div class="rs-card highlight" style="--rc: var(--accent)">
                {#if isOwn}<span class="card-vis" class:hidden={!profile.visibility.show_total_spent}>{profile.visibility.show_total_spent ? "Visible" : "Hidden"}</span>{/if}
                <span class="rs-value">{formatICP(profile.total_spent)}</span>
                <span class="rs-unit">ICP</span>
                <span class="rs-label">Total Spent</span>
              </div>
              <div class="rs-card">
                {#if isOwn}<span class="card-vis" class:hidden={!profile.visibility.show_created}>{profile.visibility.show_created ? "Visible" : "Hidden"}</span>{/if}
                <span class="rs-value">{Number(profile.bounties_created)}</span>
                <span class="rs-label">Created</span>
              </div>
              <div class="rs-card">
                {#if isOwn}<span class="card-vis" class:hidden={!profile.visibility.show_submitted}>{profile.visibility.show_submitted ? "Visible" : "Hidden"}</span>{/if}
                <span class="rs-value">{Number(profile.bounties_submitted)}</span>
                <span class="rs-label">Submissions Received</span>
              </div>
            </div>

          {:else if activeRole === "evaluator"}
            <div class="role-stats">
              <div class="rs-card highlight" style="--rc: var(--cyan)">
                <span class="rs-value">{Number(profile.evaluations_done)}</span>
                <span class="rs-label">Evaluations Done</span>
              </div>
              <div class="rs-card">
                <span class="rs-value">{reputation.length}</span>
                <span class="rs-label">Categories</span>
              </div>
              {#if reputation.length > 0}
                <div class="rs-card">
                  <span class="rs-value">{(reputation.reduce((s, [,m]) => s + m, 0) / reputation.length).toFixed(1)}</span>
                  <span class="rs-label">Avg Reputation</span>
                </div>
              {/if}
            </div>

            {#if reputation.length > 0}
              <div class="rep-grid">
                {#each reputation as [category, multiplier]}
                  <div class="rep-card">
                    <div class="rep-card-header">
                      <span class="rep-card-name">{category}</span>
                      <span class="rep-card-score" style="color: {multiplier >= 2 ? 'var(--accent)' : multiplier >= 1 ? 'var(--green)' : 'var(--text-dim)'}">{multiplier.toFixed(2)}</span>
                    </div>
                    <div class="rep-bar-bg">
                      <div class="rep-bar-fill" style="width: {Math.min(multiplier / 3 * 100, 100)}%; background: {multiplier >= 2 ? 'var(--accent)' : multiplier >= 1 ? 'var(--green)' : 'var(--text-dim)'}"></div>
                    </div>
                    <div class="rep-card-range"><span>0</span><span>1</span><span>2</span><span>3</span></div>
                  </div>
                {/each}
              </div>
            {/if}
          {/if}
        </div>
      {:else}
        <div class="empty-tab"><p>{isOwn ? "Start by creating or submitting to a bounty!" : "No activity yet."}</p></div>
      {/if}

      <!-- Bounty History -->
      {#if portfolio.length > 0 && (isOwn || profile?.visibility?.show_bounty_history !== false)}
        <div class="history-section">
          <h3 class="section-title">Bounty History</h3>
          <div class="history-filters">
            {#each [["all","All"],["created","Created"],["submitted","Submitted"],["won","Won"],["evaluated","Evaluated"]] as [val, label]}
              <button class="filter-pill" class:active={portfolioFilter === val} onclick={() => { portfolioFilter = val; portfolioLimit = 10; }}>{label}</button>
            {/each}
          </div>
          <div class="history-list">
            {#each visiblePortfolio() as entry}
              {@const tk = parseTokenId(entry.token)}
              <div class="history-card" onclick={() => onbountyclick?.({ id: entry.bounty_id })}>
                <div class="history-card-top">
                  <span class="p-role-tag {entry.role}">{entry.role}</span>
                  <span class="history-id">#{Number(entry.bounty_id)}</span>
                  <span class="p-phase" style="color: {getPhaseColorByEntry(entry)}">{getPhaseLabel(entry)}</span>
                </div>
                <p class="history-desc">{entry.description}</p>
                <div class="history-card-bottom">
                  <span class="p-category">{entry.category}</span>
                  <span class="p-amount">{formatTokenAmount(entry.amount, tk)} {TOKENS[tk].symbol}</span>
                  {#if Number(entry.payout) > 0}
                    <span class="p-payout">+{formatTokenAmount(entry.payout, tk)}</span>
                  {/if}
                  {#if entry.score?.[0] != null}
                    <span class="p-score">Score: {entry.score[0].toFixed(1)}</span>
                  {/if}
                  <span class="history-time">{relativeTime(entry.created_at)}</span>
                  {#if isOwn}
                    <button class="pin-btn-sm" class:pinned={isPinned(entry.bounty_id)} onclick={(e) => { e.stopPropagation(); togglePin(entry.bounty_id); }} title={isPinned(entry.bounty_id) ? "Unpin" : "Pin to featured"}>
                      <svg width="12" height="12" viewBox="0 0 24 24" fill={isPinned(entry.bounty_id) ? "var(--accent)" : "none"} stroke="currentColor" stroke-width="2"><path d="M12 2l3.09 6.26L22 9.27l-5 4.87 1.18 6.88L12 17.77l-6.18 3.25L7 14.14 2 9.27l6.91-1.01L12 2z"/></svg>
                    </button>
                  {/if}
                </div>
              </div>
            {/each}
          </div>
          {#if hasMorePortfolio()}
            <button class="show-more-btn" onclick={() => portfolioLimit += 10}>
              Show more ({filteredPortfolio().length - portfolioLimit} remaining)
            </button>
          {/if}
        </div>
      {/if}
    </div>
  {/if}
</div>

<!-- Settings Modal -->
{#if showSettings}
  <div class="modal-overlay" onclick={() => showSettings = false}>
    <div class="modal settings-modal" onclick={(e) => e.stopPropagation()}>
      <div class="modal-header">
        <h2>Settings</h2>
        <button class="modal-close" onclick={() => showSettings = false}>
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M18 6L6 18M6 6l12 12"/></svg>
        </button>
      </div>

      <div class="modal-body settings-scroll">
        {#if error}<div class="error-msg">{error}</div>{/if}

        <!-- ═══ Account ═══ -->
        <button class="acc-header" onclick={() => toggleSection('account')}>
          <span class="acc-title">Account</span>
          <svg class="acc-chev" class:open={openSections.has('account')} width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5"><path d="M6 9l6 6 6-6"/></svg>
        </button>
        {#if openSections.has('account')}
          <div class="acc-body">
            <div class="acc-row"><span class="acc-label">Principal</span><span class="acc-val mono">{principalToString(principal)} <button class="copy-inline" onclick={copyPrincipal}>{copiedPid ? "✓" : "⎘"}</button></span></div>
            <div class="acc-row"><span class="acc-label">Nickname</span><span class="acc-val">{profile?.nickname || shortPrincipal(principal)}</span></div>
            <div class="acc-row"><span class="acc-label">Auth Method</span><span class="acc-val">{currentAuthMethod === "mnemonic" ? "Seed Phrase" : currentAuthMethod === "ii" ? "Internet Identity" : currentAuthMethod === "dev" ? "Dev" : currentAuthMethod || "Unknown"}</span></div>
          </div>
        {/if}

        <!-- ═══ Edit Profile ═══ -->
        <button class="acc-header" onclick={() => toggleSection('profile')}>
          <span class="acc-title">Edit Profile</span>
          <svg class="acc-chev" class:open={openSections.has('profile')} width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5"><path d="M6 9l6 6 6-6"/></svg>
        </button>
        {#if openSections.has('profile')}
          <div class="acc-body">
            <div class="avatar-edit-section">
              <label class="avatar-edit-trigger">
                {#if avatarUrl}
                  <img src={avatarUrl} alt="" class="avatar-edit-img" />
                {:else}
                  <div class="avatar-edit-fallback">{editNickname ? editNickname.charAt(0).toUpperCase() : "?"}</div>
                {/if}
                <div class="avatar-edit-overlay">
                  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M23 19a2 2 0 01-2 2H3a2 2 0 01-2-2V8a2 2 0 012-2h4l2-3h6l2 3h4a2 2 0 012 2z"/><circle cx="12" cy="13" r="4"/></svg>
                </div>
                <input type="file" accept="image/png,image/jpeg,image/webp" onchange={handleAvatarSelect} hidden />
              </label>
            </div>
            <div class="field"><label for="nick">Nickname</label><input id="nick" type="text" bind:value={editNickname} maxlength="50" /></div>
            <div class="field"><label for="bio">Bio</label><textarea id="bio" rows="2" bind:value={editBio} maxlength="500" placeholder="Tell us about yourself..."></textarea></div>
            <button class="primary-btn" onclick={save} disabled={saving} style="margin-top:8px">{saving ? "Saving..." : "Save"}</button>
          </div>
        {/if}

        <!-- ═══ Privacy ═══ -->
        <button class="acc-header" onclick={() => toggleSection('privacy')}>
          <span class="acc-title">Privacy</span>
          <svg class="acc-chev" class:open={openSections.has('privacy')} width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5"><path d="M6 9l6 6 6-6"/></svg>
        </button>
        {#if openSections.has('privacy')}
          <div class="acc-body">
            <p class="sec-desc">Choose what others can see on your public profile.</p>
            {#if !profile}
              <p class="sec-desc">Create a profile first.</p>
            {:else}
              <div class="privacy-list">
                {#each [
                  ['show_total_earned', 'Total Earned', 'ICP earned from bounties'],
                  ['show_total_spent', 'Total Spent', 'ICP spent on bounties'],
                  ['show_submitted', 'Submitted', 'Number of bounties submitted'],
                  ['show_won', 'Won', 'Number of bounties won'],
                  ['show_win_rate', 'Win Rate', 'Your win percentage'],
                  ['show_created', 'Created', 'Number of bounties created'],
                  ['show_bounty_history', 'Bounty History', 'Activity history and bounty list'],
                ] as [key, label, desc]}
                  <button class="privacy-item" class:on={editVisibility[key]} onclick={() => { editVisibility[key] = !editVisibility[key]; editVisibility = editVisibility; }}>
                    <div class="privacy-info"><span class="privacy-label">{label}</span><span class="privacy-desc">{desc}</span></div>
                    <div class="toggle-switch"><div class="toggle-thumb"></div></div>
                  </button>
                {/each}
              </div>
              <button class="primary-btn" onclick={save} disabled={saving} style="margin-top:8px">{saving ? "Saving..." : "Save"}</button>
            {/if}
          </div>
        {/if}

        <!-- ═══ Notifications ═══ -->
        <button class="acc-header" onclick={() => toggleSection('notifs')}>
          <span class="acc-title">Notifications</span>
          <svg class="acc-chev" class:open={openSections.has('notifs')} width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5"><path d="M6 9l6 6 6-6"/></svg>
        </button>
        {#if openSections.has('notifs')}
          <div class="acc-body">
            <h4 style="margin:0 0 4px">Telegram</h4>
            <p class="sec-desc">Get notified about bounty events directly in Telegram.</p>
            {#if tgChecking}
              <p class="sec-desc">Checking...</p>
            {:else if tgSubscribed}
              <div style="display:flex;align-items:center;gap:10px">
                <span style="color:var(--green);font-size:0.85rem">Connected</span>
                <a href={getTelegramSubscribeLink(principalToString(principal))} target="_blank" rel="noopener" class="link-btn" style="font-size:0.8rem">Manage</a>
              </div>
            {:else}
              <a href={getTelegramSubscribeLink(principalToString(principal))} target="_blank" rel="noopener" class="primary-btn" onclick={() => setTimeout(checkTgSubscription, 5000)} style="display:inline-block;text-decoration:none;text-align:center">
                Connect Telegram
              </a>
            {/if}
          </div>
        {/if}

        <!-- ═══ Display ═══ -->
        <button class="acc-header" onclick={() => toggleSection('display')}>
          <span class="acc-title">Display</span>
          <svg class="acc-chev" class:open={openSections.has('display')} width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5"><path d="M6 9l6 6 6-6"/></svg>
        </button>
        {#if openSections.has('display')}
          <div class="acc-body">
            <h4 style="margin:0 0 4px">Fiat Currency</h4>
            <p class="sec-desc">Token amounts show equivalent in your chosen currency.</p>
            <div class="currency-grid">
              {#each Object.entries(FIAT_CURRENCIES) as [key, cur]}
                <button class="currency-chip" class:selected={$fiatCurrency === key} onclick={() => $fiatCurrency = key}>
                  <span class="cur-symbol">{cur.symbol}</span>
                  <span class="cur-code">{cur.code}</span>
                </button>
              {/each}
            </div>
          </div>
        {/if}

        <!-- ═══ Links ═══ -->
        <button class="acc-header" onclick={() => toggleSection('links')}>
          <span class="acc-title">Social Links</span>
          <svg class="acc-chev" class:open={openSections.has('links')} width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5"><path d="M6 9l6 6 6-6"/></svg>
        </button>
        {#if openSections.has('links')}
          <div class="acc-body">
            {#each editLinks as link, i}
              <div class="link-entry">
                <div class="link-row">
                  <select class="link-platform" bind:value={link.platform} onchange={() => { link.url = ""; editLinks = editLinks; }}>
                    {#each PLATFORMS as p}<option value={p.value}>{p.label}</option>{/each}
                  </select>
                  <input class="link-url" class:invalid={linkErrors[i]} type="url" bind:value={link.url} oninput={() => editLinks = editLinks} placeholder={PLATFORMS.find(p => p.value === link.platform)?.placeholder || "https://..."} />
                  <button class="link-remove" onclick={() => removeLink(i)}><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M18 6L6 18M6 6l12 12"/></svg></button>
                </div>
                {#if linkErrors[i]}<span class="link-error">{linkErrors[i]}</span>{/if}
              </div>
            {/each}
            {#if editLinks.length < 10}
              <button class="add-link-btn" onclick={addLink}><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 5v14M5 12h14"/></svg> Add link</button>
            {/if}
            <button class="primary-btn" onclick={saveLinks} disabled={saving} style="margin-top:8px">{saving ? "Saving..." : "Save Links"}</button>
          </div>
        {/if}

        <!-- ═══ Invite & Earn ═══ -->
        <button class="acc-header" onclick={() => { toggleSection('invite'); loadReferralStats(); }}>
          <span class="acc-title">Invite & Earn</span>
          <svg class="acc-chev" class:open={openSections.has('invite')} width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5"><path d="M6 9l6 6 6-6"/></svg>
        </button>
        {#if openSections.has('invite')}
          <div class="acc-body">
            <p class="sec-desc">Share your link. Earn 50% of platform fees from their activity for 3 months.</p>
            <div class="inv-link-row">
              <code class="inv-link">{inviteLink}</code>
              <button class="inv-copy" onclick={copyRefLink}>{refCopied ? 'Copied!' : 'Copy'}</button>
            </div>
            {#if refStats}
              <div class="inv-stats" style="margin-top:12px">
                <div class="inv-stat"><span class="inv-stat-val">{Number(refStats.total_referrals)}</span><span class="inv-stat-label">Total</span></div>
                <div class="inv-stat"><span class="inv-stat-val green">{Number(refStats.active_referrals)}</span><span class="inv-stat-label">Active</span></div>
                <div class="inv-stat"><span class="inv-stat-val">{refStats.total_earned?.length > 0 ? refStats.total_earned.map(([t, a]) => `${(Number(a) / 1e8).toFixed(4)} ${t}`).join(', ') : '0'}</span><span class="inv-stat-label">Earned</span></div>
              </div>
            {/if}
          </div>
        {/if}

        <!-- ═══ Security ═══ -->
        <button class="acc-header" onclick={() => { toggleSection('security'); resetSeedState(); }}>
          <span class="acc-title">Security</span>
          <svg class="acc-chev" class:open={openSections.has('security')} width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5"><path d="M6 9l6 6 6-6"/></svg>
        </button>
        {#if openSections.has('security')}
          <div class="acc-body">
            {#if currentAuthMethod === "mnemonic"}
              <h4 style="margin:0 0 4px">Recovery Phrase</h4>
              {#if !seedRevealed}
                <div class="seed-warning"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="var(--accent)" stroke-width="2"><path d="M10.29 3.86L1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z"/><line x1="12" y1="9" x2="12" y2="13"/><line x1="12" y1="17" x2="12.01" y2="17"/></svg><span>Never share your seed phrase.</span></div>
                {#if seedError}<div class="error-msg">{seedError}</div>{/if}
                <div class="field"><label for="seed-pwd">Password</label><input id="seed-pwd" type="password" bind:value={seedPassword} placeholder="Enter password" onkeydown={(e) => e.key === 'Enter' && recoverSeed()} /></div>
                <button class="primary-btn full" onclick={recoverSeed} disabled={seedLoading || !seedPassword}>{seedLoading ? "Decrypting..." : "Reveal"}</button>
              {:else}
                <div class="seed-words">{#each seedPhrase.split(" ") as word, i}<div class="seed-word"><span class="seed-num">{i + 1}</span><span>{word}</span></div>{/each}</div>
                <div class="seed-actions"><button class="primary-btn full" onclick={copySeed}>Copy</button><button class="cancel-btn full" onclick={resetSeedState}>Hide</button></div>
              {/if}
              <div class="sec-divider"></div>
            {/if}

            {#if (currentAuthMethod === "mnemonic") || isPasswordSet()}
              <h4 style="margin:0 0 4px">Change Password</h4>
              {#if passwordError}<div class="error-msg">{passwordError}</div>{/if}
              {#if passwordSuccess}
                <div class="success-msg">Password changed!</div>
              {:else}
                <div class="field"><label for="cur-pwd">Current</label><input id="cur-pwd" type="password" bind:value={currentPassword} /></div>
                <div class="field"><label for="new-pwd">New</label><input id="new-pwd" type="password" bind:value={newPassword} placeholder="Min 6 characters" /></div>
                <div class="field"><label for="confirm-pwd">Confirm</label><input id="confirm-pwd" type="password" bind:value={confirmPassword} onkeydown={(e) => e.key === 'Enter' && changePassword()} /></div>
                <button class="primary-btn full" onclick={changePassword} disabled={passwordLoading}>{passwordLoading ? "Changing..." : "Update Password"}</button>
              {/if}
              <div class="sec-divider"></div>
            {/if}

            <h4 style="margin:0 0 4px">Export Data</h4>
            <p class="sec-desc">Download your profile, stats, and reputation as JSON.</p>
            <button class="primary-btn full" onclick={exportData}>Download JSON</button>
          </div>
        {/if}

        <!-- ═══ Actions ═══ -->
        <div class="settings-actions">
          {#if isAdmin}
            <button class="admin-btn" onclick={() => { showSettings = false; onadmin?.(); }}>
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 15v2m-6 4h12a2 2 0 0 0 2-2v-6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v6a2 2 0 0 0 2 2zm10-10V7a4 4 0 0 0-8 0v4h8z"/></svg>
              Admin Panel
            </button>
          {/if}
          <button class="signout-btn" onclick={async () => { await logout(); showSettings = false; if (onback) onback(); }}>Sign out</button>
        </div>
      </div>
    </div>
  </div>
{/if}

<CropModal imageSrc={cropSrc} onConfirm={handleCropConfirm} onCancel={handleCropCancel} onReupload={handleCropReupload} />

{#if showLinkWarning}
  <div class="modal-overlay" onclick={() => showLinkWarning = false}>
    <div class="warn-modal" onclick={(e) => e.stopPropagation()}>
      <div class="warn-icon">
        <svg width="32" height="32" viewBox="0 0 24 24" fill="none" stroke="var(--accent)" stroke-width="2"><path d="M10.29 3.86L1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z"/><line x1="12" y1="9" x2="12" y2="13"/><line x1="12" y1="17" x2="12.01" y2="17"/></svg>
      </div>
      <h3>External Link</h3>
      <p class="warn-text">You are about to visit an external website. BoBounty is not responsible for its content. Proceed at your own risk.</p>
      <p class="warn-url">{pendingUrl}</p>
      <div class="warn-actions">
        <button class="cancel-btn" onclick={() => showLinkWarning = false}>Cancel</button>
        <button class="primary-btn" onclick={confirmExternalLink}>Open Link</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .card-vis {
    position: absolute;
    top: 6px;
    right: 6px;
    font-size: 0.6rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    padding: 2px 6px;
    border-radius: 4px;
    color: var(--accent); opacity: 0.6;
    background: rgba(232,185,49,0.04);
  }
  .card-vis.hidden {
    color: var(--red, #ef4444);
    background: rgba(239, 68, 68, 0.1);
  }

  .profile-page { width: 100%; animation: fadeIn 0.25s ease-out; }
  @keyframes fadeIn { from { opacity: 0; } to { opacity: 1; } }

  .loading-state { display: flex; justify-content: center; padding: 80px; }
  .spinner { width: 28px; height: 28px; border: 3px solid rgba(232,185,49,0.08); border-top-color: var(--accent); border-radius: 50%; animation: spin 0.7s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }

  .setup-page { display: flex; justify-content: center; align-items: center; min-height: 50vh; position: relative; }
  .setup-glow { position: absolute; top: -40px; left: 50%; transform: translateX(-50%); width: 400px; height: 300px; background: radial-gradient(ellipse, rgba(232,162,48,0.06) 0%, transparent 70%); pointer-events: none; }
  .setup-card { position: relative; background: var(--bg); border: 1px solid rgba(232,185,49,0.12); border-radius: 20px; padding: 2.5rem; width: 380px; max-width: 100%; text-align: center; backdrop-filter: blur(10px); box-shadow: 0 0 20px rgba(232,185,49,0.04); }
  .setup-icon { font-size: 2.5rem; margin-bottom: 1rem; }
  .setup-card h2 { font-size: 1.5rem; font-weight: 700; margin-bottom: 0.4rem; color: var(--accent); }
  .setup-sub { font-size: 0.88rem; color: var(--text-dim); margin-bottom: 1.5rem; }
  .setup-card .field { text-align: left; }
  .empty-state { text-align: center; padding: 80px 20px; }
  .empty-state h3 { font-size: 18px; margin-bottom: 6px; color: var(--accent); }
  .empty-state p { color: var(--text-dim); font-size: 14px; }
  .empty-tab { text-align: center; padding: 40px 20px; }
  .empty-tab p { color: var(--text-muted); font-size: 14px; }

  /* Hero */
  .hero { position: relative; background: var(--bg-card); border: 1px solid rgba(232,185,49,0.12); border-radius: var(--radius-lg); padding: 32px; overflow: hidden; box-shadow: 0 0 20px rgba(232,185,49,0.04); }
  .hero-glow { position: absolute; top: -60px; right: -60px; width: 240px; height: 240px; background: radial-gradient(circle, rgba(232,162,48,0.08) 0%, transparent 70%); pointer-events: none; }
  .hero-content { position: relative; display: flex; align-items: center; gap: 24px; flex-wrap: wrap; }
  .edit-profile-btn {
    display: inline-flex; align-items: center; gap: 6px;
    padding: 8px 16px; border-radius: 10px;
    background: rgba(232,185,49,0.08); border: 1px solid rgba(232,185,49,0.2);
    color: var(--accent); font-size: 0.82rem; font-weight: 600;
    transition: all 0.15s; margin-left: auto;
  }
  .edit-profile-btn:hover { background: rgba(232,185,49,0.15); border-color: rgba(232,185,49,0.3); }
  .avatar-wrapper { position: relative; flex-shrink: 0; }
  .avatar { width: 80px; height: 80px; border-radius: 50%; object-fit: cover; border: 3px solid rgba(232,185,49,0.08); }
  .avatar-clickable { position: relative; cursor: pointer; display: block; border-radius: 50%; overflow: hidden; width: 80px; height: 80px; }
  .avatar-clickable .avatar, .avatar-clickable .avatar-fallback { width: 100%; height: 100%; }
  .avatar-hover-icon { position: absolute; inset: 0; display: flex; align-items: center; justify-content: center; background: rgba(0,0,0,0.5); color: var(--text); opacity: 0; transition: opacity 0.2s; }
  .avatar-clickable:hover .avatar-hover-icon { opacity: 1; }
  .avatar-fallback { width: 80px; height: 80px; border-radius: 50%; background: linear-gradient(135deg, rgba(232,185,49,0.15), rgba(232,185,49,0.05)); border: 3px solid rgba(232,185,49,0.08); display: flex; align-items: center; justify-content: center; font-size: 30px; font-weight: 700; color: var(--accent); }
  .level-badge { position: absolute; bottom: -4px; left: 50%; transform: translateX(-50%); font-size: 10px; font-weight: 700; color: #000; padding: 2px 10px; border-radius: 10px; white-space: nowrap; text-transform: uppercase; letter-spacing: 0.3px; }
  .hero-info { flex: 1; min-width: 0; }
  .hero-info h1 { font-size: 24px; font-weight: 700; margin: 0 0 4px; letter-spacing: -0.3px; }
  .pid-btn { display: inline-flex; align-items: center; gap: 6px; background: none; color: var(--text-muted); font-size: 12px; font-family: monospace; padding: 4px 8px; border-radius: 6px; border: 1px solid transparent; transition: all 0.15s; cursor: pointer; }
  .pid-btn:hover { border-color: rgba(232,185,49,0.08); color: var(--text-dim); }
  .hero-bio { font-size: 14px; color: var(--text-dim); margin-top: 8px; line-height: 1.5; }
  .gear-btn { display: flex; align-items: center; justify-content: center; width: 40px; height: 40px; background: var(--bg); border: 1px solid rgba(232,185,49,0.08); border-radius: 50%; color: var(--text-dim); cursor: pointer; transition: all 0.2s; flex-shrink: 0; }
  .gear-btn:hover { border-color: var(--accent); color: var(--accent); transform: rotate(30deg); box-shadow: 0 0 12px rgba(232,185,49,0.08); }

  /* Role Tabs */
  .role-tabs {
    display: flex; gap: 4px; margin-top: 16px;
    border-bottom: 1px solid rgba(232,185,49,0.06); padding-bottom: 0;
  }
  .role-tab {
    display: flex; align-items: center; gap: 8px;
    background: none; color: var(--text-dim); font-size: 0.85rem; font-weight: 500;
    padding: 10px 18px; border-bottom: 2px solid transparent; margin-bottom: -1px;
    cursor: pointer; transition: all 0.15s;
  }
  .role-tab:hover { color: #bbb; }
  .role-tab.active { color: var(--rc); border-bottom-color: var(--rc); }
  .role-tab-icon { display: flex; align-items: center; }
  .role-tab.active .role-tab-icon { color: var(--rc); }

  .role-content { margin-top: 16px; animation: fadeIn 0.2s ease-out; }

  /* Role Stats */
  .role-stats {
    display: grid; grid-template-columns: repeat(auto-fit, minmax(140px, 1fr)); gap: 10px; margin-bottom: 20px;
  }
  .rs-card {
    position: relative;
    background: var(--bg-card); border: 1px solid rgba(232,185,49,0.08); border-radius: var(--radius-lg);
    padding: 20px 16px; text-align: center; display: flex; flex-direction: column; align-items: center; gap: 2px;
  }
  .rs-card:hover { box-shadow: 0 0 12px rgba(232,185,49,0.08); border-color: rgba(232,185,49,0.15); }
  .rs-card.highlight { border-color: color-mix(in srgb, var(--rc) 30%, transparent); background: linear-gradient(180deg, color-mix(in srgb, var(--rc) 5%, transparent) 0%, var(--bg-card) 100%); }
  .rs-value { font-size: 22px; font-weight: 700; }
  .rs-card.highlight .rs-value { color: var(--rc); }
  .rs-unit { font-size: 11px; color: var(--text-muted); font-weight: 500; margin-top: -2px; }
  .rs-label { font-size: 11px; color: var(--accent); opacity: 0.6; text-transform: uppercase; letter-spacing: 0.5px; margin-top: 4px; }

  /* Reputation */
  .rep-grid { display: grid; grid-template-columns: repeat(2, 1fr); gap: 12px; }
  .rep-card { background: var(--bg-card); border: 1px solid rgba(232,185,49,0.08); border-radius: var(--radius-lg); padding: 18px 20px; }
  .rep-card:hover { box-shadow: 0 0 12px rgba(232,185,49,0.08); border-color: rgba(232,185,49,0.15); }
  .rep-card-header { display: flex; justify-content: space-between; align-items: center; margin-bottom: 10px; }
  .rep-card-name { font-size: 14px; font-weight: 500; color: var(--text); }
  .rep-card-score { font-size: 18px; font-weight: 700; }
  .rep-bar-bg { height: 6px; background: var(--bg-input); border-radius: 3px; overflow: hidden; }
  .rep-bar-fill { height: 100%; border-radius: 3px; transition: width 0.4s ease; }
  .rep-card-range { display: flex; justify-content: space-between; margin-top: 4px; }
  .rep-card-range span { font-size: 9px; color: var(--text-muted); }

  /* Modal */
  .modal-overlay { position: fixed; inset: 0; background: rgba(0,0,0,0.6); backdrop-filter: blur(4px); display: flex; align-items: center; justify-content: center; z-index: 1000; animation: fadeIn 0.15s; }
  .modal { background: var(--bg-card); border: 1px solid rgba(232,185,49,0.12); border-radius: 20px; width: 500px; max-width: 92vw; max-height: 85vh; display: flex; flex-direction: column; box-shadow: 0 0 20px rgba(232,185,49,0.04); }
  .modal-header { display: flex; align-items: center; justify-content: space-between; padding: 20px 24px 0; }
  .modal-header h2 { font-size: 18px; font-weight: 700; color: var(--accent); }
  .modal-close { background: none; color: var(--text-muted); cursor: pointer; padding: 4px; border-radius: 6px; transition: color 0.15s; }
  .modal-close:hover { color: var(--text); }
  .modal-body { padding: 20px 24px 24px; overflow-y: auto; flex: 1; }
  .modal-actions { display: flex; gap: 10px; justify-content: flex-end; margin-top: 20px; padding-top: 16px; border-top: 1px solid rgba(232,185,49,0.06); }

  /* Settings tabs */
  .stabs { display: flex; gap: 0; padding: 12px 24px 0; border-bottom: 1px solid rgba(232,185,49,0.06); }
  .stab { background: none; color: var(--text-muted); font-size: 13px; font-weight: 500; padding: 10px 16px; border-bottom: 2px solid transparent; margin-bottom: -1px; cursor: pointer; transition: all 0.15s; }
  .stab:hover { color: var(--text-dim); }
  .stab.active { color: var(--accent); border-bottom-color: var(--accent); }

  /* Avatar edit in settings */
  .avatar-edit-section { display: flex; justify-content: center; margin-bottom: 18px; }
  .avatar-edit-trigger { position: relative; cursor: pointer; display: block; width: 80px; height: 80px; border-radius: 50%; overflow: hidden; }
  .avatar-edit-img { width: 100%; height: 100%; object-fit: cover; }
  .avatar-edit-fallback { width: 100%; height: 100%; background: linear-gradient(135deg, rgba(232,185,49,0.15), rgba(232,185,49,0.05)); border: 3px solid rgba(232,185,49,0.08); display: flex; align-items: center; justify-content: center; font-size: 28px; font-weight: 700; color: var(--accent); border-radius: 50%; }
  .avatar-edit-overlay { position: absolute; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 2px; background: rgba(0,0,0,0.55); color: var(--text); font-size: 10px; font-weight: 600; opacity: 0; transition: opacity 0.2s; }
  .avatar-edit-trigger:hover .avatar-edit-overlay { opacity: 1; }

  /* Security */
  .sec-block { margin-bottom: 0; }
  .sec-block h4 { font-size: 14px; font-weight: 600; margin-bottom: 6px; color: var(--accent); }
  .sec-desc { font-size: 13px; color: var(--text-dim); margin-bottom: 14px; line-height: 1.4; }
  .sec-divider { height: 1px; background: rgba(232,185,49,0.06); margin: 20px 0; }

  .seed-warning { display: flex; align-items: center; gap: 10px; background: rgba(232,162,48,0.06); border: 1px solid rgba(232,162,48,0.15); border-radius: var(--radius); padding: 10px 14px; margin-bottom: 14px; font-size: 13px; color: var(--text-dim); }
  .seed-warning svg { flex-shrink: 0; }
  .seed-words { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; margin-bottom: 12px; }
  .seed-word { display: flex; align-items: center; gap: 8px; background: var(--bg); border: 1px solid rgba(232,185,49,0.08); border-radius: var(--radius); padding: 10px 12px; font-size: 14px; font-weight: 500; }
  .seed-num { font-size: 11px; color: var(--accent); opacity: 0.6; font-weight: 600; min-width: 18px; }
  .seed-actions { display: flex; gap: 8px; }

  /* Privacy */
  .privacy-hint { font-size: 13px; color: var(--text-dim); margin-bottom: 14px; }
  .privacy-list { display: flex; flex-direction: column; gap: 6px; }
  .privacy-item { display: flex; align-items: center; justify-content: space-between; background: var(--bg); border: 1px solid rgba(232,185,49,0.08); border-radius: var(--radius); padding: 12px 14px; cursor: pointer; transition: all 0.15s; text-align: left; width: 100%; }
  .privacy-item:hover { border-color: rgba(232,185,49,0.15); box-shadow: 0 0 12px rgba(232,185,49,0.08); }
  .privacy-item.on { border-color: rgba(232,162,48,0.2); }
  .privacy-info { display: flex; flex-direction: column; gap: 2px; }
  .privacy-label { font-size: 13px; font-weight: 500; color: var(--text); }
  .privacy-desc { font-size: 11px; color: var(--text-muted); }
  .toggle-switch { width: 40px; height: 22px; border-radius: 11px; background: rgba(232,185,49,0.08); position: relative; transition: background 0.2s; flex-shrink: 0; }
  .privacy-item.on .toggle-switch { background: var(--accent); }
  .toggle-thumb { width: 18px; height: 18px; border-radius: 50%; background: #fff; position: absolute; top: 2px; left: 2px; transition: transform 0.2s; }
  .privacy-item.on .toggle-thumb { transform: translateX(18px); }

  /* Data tab */
  .principal-display { display: flex; align-items: center; gap: 10px; background: var(--bg); border: 1px solid rgba(232,185,49,0.08); border-radius: var(--radius); padding: 10px 14px; }
  .principal-display code { font-size: 12px; color: var(--text-dim); word-break: break-all; flex: 1; }
  .copy-sm { background: var(--bg); border: 1px solid rgba(232,185,49,0.08); border-radius: 6px; padding: 4px 12px; font-size: 12px; color: var(--text-dim); cursor: pointer; flex-shrink: 0; transition: all 0.15s; }
  .copy-sm:hover { color: var(--text); border-color: rgba(232,185,49,0.15); box-shadow: 0 0 12px rgba(232,185,49,0.08); }
  .auth-method-tag { display: inline-block; background: rgba(232,162,48,0.1); border: 1px solid rgba(232,162,48,0.2); border-radius: 8px; padding: 8px 16px; font-size: 13px; font-weight: 500; color: var(--accent); }

  /* Accordion settings */
  .settings-modal { max-height: 85vh; }
  .settings-scroll { overflow-y: auto; max-height: calc(85vh - 70px); padding: 0 !important; }
  .acc-header { width: 100%; display: flex; justify-content: space-between; align-items: center; padding: 16px 24px; background: rgba(255,255,255,0.02); border: none; border-bottom: 1px solid rgba(255,255,255,0.05); color: #fff; cursor: pointer; transition: background 0.15s; }
  .acc-header:hover { background: rgba(255,255,255,0.04); }
  .acc-title { font-size: 0.92rem; font-weight: 600; }
  .acc-chev { transition: transform 0.2s; color: rgba(255,255,255,0.4); }
  .acc-chev.open { transform: rotate(180deg); }
  .acc-body { padding: 16px 24px; border-bottom: 1px solid rgba(255,255,255,0.05); }
  .acc-row { display: flex; justify-content: space-between; align-items: center; padding: 10px 0; border-bottom: 1px solid rgba(255,255,255,0.04); font-size: 0.85rem; }
  .acc-row:last-child { border-bottom: none; }
  .acc-label { color: rgba(255,255,255,0.45); }
  .acc-val { color: #fff; font-size: 0.82rem; display: flex; align-items: center; gap: 6px; }
  .acc-val.mono { font-family: monospace; font-size: 0.72rem; word-break: break-all; text-align: right; max-width: 60%; }
  .copy-inline { background: none; border: none; color: var(--accent); cursor: pointer; font-size: 0.85rem; padding: 0 4px; }
  .settings-actions { padding: 16px 24px; display: flex; flex-direction: column; gap: 8px; }

  .inv-link-row { display: flex; gap: 8px; align-items: center; }
  .inv-link { flex: 1; background: rgba(255,255,255,0.04); border: 1px solid rgba(255,255,255,0.1); border-radius: 8px; padding: 10px 14px; font-size: 0.78rem; color: var(--accent); word-break: break-all; }
  .inv-copy { background: var(--accent); color: #000; border: none; padding: 10px 18px; border-radius: 8px; font-size: 0.8rem; font-weight: 600; cursor: pointer; white-space: nowrap; }
  .inv-stats { display: flex; gap: 16px; flex-wrap: wrap; }
  .inv-stat { background: rgba(255,255,255,0.04); border: 1px solid rgba(255,255,255,0.08); border-radius: 10px; padding: 16px 20px; display: flex; flex-direction: column; align-items: center; gap: 4px; min-width: 100px; flex: 1; }
  .inv-stat-val { font-size: 1.3rem; font-weight: 700; }
  .inv-stat-val.green { color: var(--green); }
  .inv-stat-label { font-size: 0.72rem; color: rgba(255,255,255,0.4); text-transform: uppercase; }
  .inv-steps { display: flex; flex-direction: column; gap: 10px; }
  .inv-step { display: flex; align-items: center; gap: 12px; font-size: 0.85rem; color: rgba(255,255,255,0.7); }
  .inv-step-num { width: 28px; height: 28px; border-radius: 50%; background: rgba(232,185,49,0.12); color: var(--accent); display: flex; align-items: center; justify-content: center; font-weight: 700; font-size: 0.8rem; flex-shrink: 0; }
  .admin-btn { width: 100%; padding: 12px; background: rgba(232,185,49,0.08); border: 1px solid rgba(232,185,49,0.2); border-radius: 10px; color: var(--accent); font-size: 14px; font-weight: 600; cursor: pointer; transition: all 0.2s; display: flex; align-items: center; justify-content: center; gap: 8px; }
  .admin-btn:hover { background: rgba(232,185,49,0.15); border-color: rgba(232,185,49,0.35); }
  .signout-btn { width: 100%; padding: 12px; background: rgba(239,68,68,0.08); border: 1px solid rgba(239,68,68,0.2); border-radius: 10px; color: var(--red, #ef4444); font-size: 14px; font-weight: 600; cursor: pointer; transition: all 0.2s; }
  .signout-btn:hover { background: rgba(239,68,68,0.15); border-color: rgba(239,68,68,0.35); }

  /* Shared */
  .field { display: flex; flex-direction: column; gap: 6px; margin-bottom: 14px; }
  label { font-size: 12px; font-weight: 600; color: var(--accent); opacity: 0.6; text-transform: uppercase; letter-spacing: 0.5px; }
  input, textarea { width: 100%; background: var(--bg); border: 1px solid rgba(232,185,49,0.08); border-radius: var(--radius); padding: 10px 14px; color: var(--text); font-size: 14px; font-family: inherit; resize: vertical; transition: all 0.15s; }
  input:focus, textarea:focus { border-color: var(--accent); box-shadow: 0 0 0 3px rgba(232,185,49,0.1); outline: none; }
  input::placeholder, textarea::placeholder { color: var(--text-muted); }
  .char-count { font-size: 11px; color: var(--text-muted); text-align: right; }

  .primary-btn { background: var(--accent); color: #0c0c0e; padding: 12px 24px; border-radius: var(--radius); font-size: 14px; font-weight: 600; cursor: pointer; border: none; transition: all 0.2s; box-shadow: 0 2px 10px rgba(232,185,49,0.15); }
  .primary-btn:hover:not(:disabled) { transform: translateY(-1px); box-shadow: 0 4px 16px rgba(232,162,48,0.3); }
  .primary-btn:disabled { opacity: 0.4; cursor: not-allowed; transform: none; }
  .primary-btn.full { width: 100%; }
  .cancel-btn { background: none; border: 1px solid rgba(232,185,49,0.08); color: var(--text-dim); padding: 10px 20px; border-radius: var(--radius); font-size: 13px; cursor: pointer; transition: all 0.15s; }
  .cancel-btn:hover { border-color: rgba(232,185,49,0.15); color: var(--text); box-shadow: 0 0 12px rgba(232,185,49,0.08); }
  .cancel-btn.full { width: 100%; }
  .error-msg { color: #f87171; font-size: 0.85rem; padding: 0.65rem 0.85rem; background: rgba(248,113,113,0.08); border: 1px solid rgba(248,113,113,0.15); border-radius: 10px; margin-bottom: 0.75rem; }
  .success-msg { color: var(--green); font-size: 0.85rem; padding: 0.65rem 0.85rem; background: rgba(52,199,89,0.08); border: 1px solid rgba(52,199,89,0.15); border-radius: 10px; text-align: center; }
  button:disabled { opacity: 0.4; cursor: not-allowed; }

  @media (max-width: 640px) {
    .stats-bar { grid-template-columns: repeat(2, 1fr); }
    .grid-3 { grid-template-columns: 1fr; }
    .rep-grid { grid-template-columns: 1fr; }
    .seed-words { grid-template-columns: repeat(2, 1fr); }
  }

  /* Hero links */
  .hero-links { display: flex; gap: 8px; margin-top: 10px; }
  .hero-link {
    display: flex; align-items: center; justify-content: center;
    width: 32px; height: 32px; border-radius: 8px;
    background: var(--bg); border: 1px solid rgba(232,185,49,0.08);
    color: var(--text-dim); transition: all 0.15s;
  }
  .hero-link:hover { color: var(--accent); border-color: rgba(232,185,49,0.3); background: rgba(232,185,49,0.06); box-shadow: 0 0 12px rgba(232,185,49,0.08); }

  /* Links settings tab */
  .links-hint { font-size: 0.85rem; color: var(--text-dim); margin-bottom: 1rem; }

  .link-row {
    display: flex; gap: 8px; align-items: center; margin-bottom: 8px;
  }
  .link-platform {
    width: 130px; flex-shrink: 0;
    background: var(--bg); border: 1px solid rgba(232,185,49,0.08);
    border-radius: 8px; padding: 0.55rem 0.7rem; color: var(--text);
    font-size: 0.85rem; cursor: pointer;
  }
  .link-platform:focus { border-color: var(--accent); box-shadow: 0 0 0 3px rgba(232,185,49,0.1); }
  .link-platform option { background: var(--bg-card); color: var(--text); }

  .link-url {
    flex: 1;
    background: var(--bg); border: 1px solid rgba(232,185,49,0.08);
    border-radius: 8px; padding: 0.55rem 0.7rem; color: var(--text);
    font-size: 0.85rem;
  }
  .link-url:focus { border-color: var(--accent); box-shadow: 0 0 0 3px rgba(232,185,49,0.1); }
  .link-url::placeholder { color: #444; }

  .link-remove {
    background: none; color: var(--text-muted); padding: 4px; border-radius: 6px;
    transition: all 0.15s; flex-shrink: 0;
  }
  .link-remove:hover { color: var(--red); background: rgba(239,68,68,0.08); }

  .add-link-btn {
    display: inline-flex; align-items: center; gap: 6px;
    background: none; color: var(--text-dim); font-size: 0.85rem; padding: 8px 0;
    transition: color 0.15s;
  }
  .add-link-btn:hover { color: var(--accent); }

  .link-entry { margin-bottom: 4px; }
  .link-url.invalid { border-color: var(--red) !important; }
  .link-error { font-size: 0.72rem; color: var(--red); margin-left: 138px; display: block; padding-top: 2px; }

  /* External link warning */
  .warn-modal {
    background: var(--bg-card); border: 1px solid rgba(232,185,49,0.12); border-radius: 20px;
    padding: 2rem; width: 400px; max-width: 90%; text-align: center; box-shadow: 0 0 20px rgba(232,185,49,0.04);
  }
  .warn-icon { margin-bottom: 12px; }
  .warn-modal h3 { font-size: 1.2rem; font-weight: 700; margin-bottom: 8px; color: var(--accent); }
  .warn-text { font-size: 0.88rem; color: var(--text-dim); line-height: 1.5; margin-bottom: 12px; }
  .warn-url {
    font-size: 0.78rem; color: var(--accent); word-break: break-all;
    background: var(--bg); padding: 8px 12px; border-radius: 8px;
    border: 1px solid rgba(232,185,49,0.08); margin-bottom: 16px;
  }
  .warn-actions { display: flex; gap: 8px; justify-content: center; }

  /* Currency selector */
  .currency-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(80px, 1fr));
    gap: 8px;
    margin-top: 12px;
  }
  .currency-chip {
    display: flex; flex-direction: column; align-items: center; gap: 2px;
    padding: 10px 6px;
    background: var(--bg);
    border: 1.5px solid rgba(232,185,49,0.08);
    border-radius: 10px;
    cursor: pointer;
    transition: all 0.15s;
  }
  .currency-chip:hover { border-color: var(--accent); background: rgba(232,185,49,0.04); box-shadow: 0 0 12px rgba(232,185,49,0.08); }
  .currency-chip.selected {
    border-color: var(--accent);
    background: rgba(232,185,49,0.08);
    box-shadow: 0 0 0 1px var(--accent);
  }
  .cur-symbol { font-size: 18px; font-weight: 600; }
  .cur-code { font-size: 11px; color: var(--text-muted); font-weight: 500; }

  /* ── My Bounties section ── */
  .my-bounties-section { margin-top: 20px; }
  .section-title {
    font-size: 14px; font-weight: 600; color: var(--accent);
    margin-bottom: 10px;
  }
  .bounty-mini-list { display: flex; flex-direction: column; gap: 8px; }
  .bounty-mini-card {
    background: var(--bg);
    border: 1px solid rgba(232,185,49,0.08);
    border-radius: 10px;
    overflow: hidden;
  }
  .bounty-mini-header {
    display: flex; justify-content: space-between; align-items: center;
    width: 100%; padding: 12px 14px; border: none; background: none;
    color: var(--text); cursor: pointer; text-align: left;
    transition: background 0.15s;
  }
  .bounty-mini-header:hover { background: rgba(232,185,49,0.03); }
  .bounty-mini-left { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; flex: 1; min-width: 0; }
  .bounty-mini-right { display: flex; flex-direction: column; align-items: flex-end; gap: 2px; flex-shrink: 0; }
  .bounty-mini-badge { font-size: 10px; font-weight: 700; padding: 2px 8px; border-radius: 10px; text-transform: uppercase; letter-spacing: 0.4px; }
  .bounty-mini-title { font-size: 13px; font-weight: 600; }
  .bounty-mini-desc { font-size: 12px; color: var(--text-dim); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 200px; }
  .bounty-mini-amount { font-size: 14px; font-weight: 700; color: var(--accent); }
  .bounty-mini-subs { font-size: 11px; color: var(--text-muted); }

  .bounty-mini-submissions {
    border-top: 1px solid rgba(232,185,49,0.06);
    padding: 0 14px 8px;
  }
  .sub-mini-row {
    display: flex; align-items: center; gap: 8px;
    width: 100%; padding: 8px 0; border: none; background: none;
    color: var(--text); cursor: pointer; font-size: 12px;
    border-bottom: 1px solid rgba(232,185,49,0.04);
  }
  .sub-mini-row:last-of-type { border-bottom: none; }
  .sub-mini-principal { flex: 1; }
  .sub-mini-paid { color: var(--green); font-weight: 600; font-size: 11px; }
  .sub-mini-pending { color: var(--accent); font-size: 11px; }
  .sub-mini-chevron { transition: transform 0.2s; color: var(--text-muted); flex-shrink: 0; }
  .sub-mini-chevron.open { transform: rotate(180deg); }
  .sub-mini-detail {
    padding: 8px 0 4px; margin-bottom: 4px;
  }
  .sub-mini-solution {
    background: var(--bg-card); border: 1px solid var(--border);
    border-radius: 8px; padding: 10px; font-size: 12px; line-height: 1.5;
    color: var(--text); white-space: pre-wrap; word-break: break-word;
    max-height: 200px; overflow-y: auto;
  }
  .sub-mini-time { font-size: 11px; color: var(--text-muted); display: block; margin-top: 4px; }

  /* ── Achievements ── */
  .badges-section { margin-bottom: 20px; }
  .badges-row { display: flex; gap: 8px; overflow-x: auto; padding: 4px 0; }
  .badge-item {
    display: flex; flex-direction: column; align-items: center; gap: 4px;
    min-width: 72px; padding: 10px 8px; border-radius: 12px;
    background: var(--bg-input); border: 1px solid var(--border);
    transition: all 0.15s;
  }
  .badge-item.earned { border-color: rgba(232,185,49,0.3); background: rgba(232,185,49,0.06); }
  .badge-item.locked { opacity: 0.35; filter: grayscale(1); }
  .badge-icon { font-size: 20px; }
  .badge-name { font-size: 10px; font-weight: 600; color: var(--text-dim); text-align: center; white-space: nowrap; }
  .badge-item.earned .badge-name { color: var(--accent); }

  /* ── Featured Work ── */
  .featured-section { margin-bottom: 20px; }
  .featured-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 10px; }
  .featured-card {
    background: var(--bg-input); border: 1px solid rgba(232,185,49,0.2);
    border-radius: 14px; padding: 16px; cursor: pointer; position: relative;
    transition: all 0.15s;
  }
  .featured-card:hover { border-color: var(--accent); transform: translateY(-2px); box-shadow: 0 4px 12px rgba(232,185,49,0.08); }
  .featured-top { display: flex; align-items: center; gap: 8px; margin-bottom: 8px; }
  .featured-desc { font-size: 13px; color: var(--text-dim); line-height: 1.5; margin-bottom: 10px; display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .featured-bottom { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .pin-btn { position: absolute; top: 10px; right: 10px; background: none; padding: 4px; cursor: pointer; opacity: 0.6; transition: opacity 0.15s; }
  .pin-btn:hover { opacity: 1; }

  /* ── Shared portfolio tags ── */
  .p-role-tag { font-size: 10px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.5px; padding: 2px 8px; border-radius: 6px; }
  .p-role-tag.created { background: rgba(232,185,49,0.12); color: var(--accent); }
  .p-role-tag.submitted { background: rgba(96,165,250,0.12); color: var(--cyan); }
  .p-role-tag.won { background: rgba(52,199,89,0.12); color: var(--green); }
  .p-role-tag.evaluated { background: rgba(168,85,247,0.12); color: var(--purple, #a855f7); }
  .p-phase { font-size: 11px; font-weight: 500; }
  .p-category { font-size: 11px; color: var(--text-muted); background: var(--bg-card); padding: 2px 8px; border-radius: 6px; }
  .p-amount { font-size: 12px; font-weight: 600; color: var(--text); }
  .p-payout { font-size: 12px; font-weight: 700; color: var(--green); }
  .p-score { font-size: 11px; color: var(--cyan); }

  /* ── Activity Timeline ── */
  .timeline-section { margin-bottom: 20px; }
  .timeline { position: relative; padding-left: 20px; }
  .timeline::before { content: ""; position: absolute; left: 5px; top: 4px; bottom: 4px; width: 2px; background: var(--border); }
  .tl-item { display: flex; gap: 12px; padding: 8px 0; cursor: pointer; position: relative; transition: opacity 0.15s; }
  .tl-item:hover { opacity: 0.8; }
  .tl-dot {
    width: 12px; height: 12px; border-radius: 50%; flex-shrink: 0;
    position: absolute; left: -20px; top: 12px;
    border: 2px solid var(--bg-card);
  }
  .tl-dot.created { background: var(--accent); }
  .tl-dot.submitted { background: var(--cyan); }
  .tl-dot.won { background: var(--green); }
  .tl-dot.evaluated { background: var(--purple, #a855f7); }
  .tl-content { display: flex; flex-direction: column; gap: 2px; }
  .tl-action { font-size: 13px; font-weight: 600; color: var(--text); }
  .tl-desc { font-size: 12px; color: var(--text-dim); }
  .tl-payout { font-size: 12px; font-weight: 700; color: var(--green); }
  .tl-time { font-size: 11px; color: var(--text-muted); }
  .show-more-btn {
    display: block; margin: 12px auto 0; background: none; color: var(--accent);
    font-size: 13px; font-weight: 500; cursor: pointer; padding: 8px 16px;
    border: 1px solid rgba(232,185,49,0.2); border-radius: 8px; transition: all 0.15s;
  }
  .show-more-btn:hover { background: rgba(232,185,49,0.06); }

  /* ── Bounty History ── */
  .history-section { margin-top: 24px; }
  .history-filters { display: flex; gap: 6px; margin-bottom: 12px; overflow-x: auto; }
  .filter-pill {
    font-size: 12px; font-weight: 500; padding: 6px 14px; border-radius: 20px;
    background: var(--bg-input); border: 1px solid var(--border); color: var(--text-muted);
    cursor: pointer; white-space: nowrap; transition: all 0.15s;
  }
  .filter-pill.active { background: rgba(232,185,49,0.1); border-color: var(--accent); color: var(--accent); }
  .filter-pill:hover:not(.active) { border-color: var(--text-dim); color: var(--text-dim); }
  .history-list { display: flex; flex-direction: column; gap: 8px; }
  .history-card {
    background: var(--bg-input); border: 1px solid var(--border); border-radius: 12px;
    padding: 14px 16px; cursor: pointer; transition: all 0.15s;
  }
  .history-card:hover { border-color: rgba(232,185,49,0.3); transform: translateY(-1px); }
  .history-card-top { display: flex; align-items: center; gap: 8px; margin-bottom: 6px; }
  .history-id { font-size: 12px; font-weight: 600; color: var(--text-dim); }
  .history-desc { font-size: 13px; color: var(--text-dim); line-height: 1.4; margin-bottom: 8px; display: -webkit-box; -webkit-line-clamp: 1; -webkit-box-orient: vertical; overflow: hidden; }
  .history-card-bottom { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .history-time { font-size: 11px; color: var(--text-muted); margin-left: auto; }
  .pin-btn-sm { background: none; padding: 2px; cursor: pointer; opacity: 0.4; transition: opacity 0.15s; flex-shrink: 0; }
  .pin-btn-sm:hover, .pin-btn-sm.pinned { opacity: 1; }
</style>
