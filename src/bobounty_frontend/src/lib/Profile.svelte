<script>
  import CropModal from '$lib/CropModal.svelte';
  import { authMethod, getEncryptedMnemonic, verifySessionPassword, setSessionPassword, saveEncryptedMnemonic, logout } from '$lib/auth.js';
  import { shortPrincipal, formatICP, principalToString, toPrincipal, fiatCurrency, FIAT_CURRENCIES } from '$lib/utils.js';
  import { toastSuccess } from '$lib/toast.svelte.js';
  import { onDestroy } from 'svelte';

  let { backend, principal, isOwn, onback } = $props();

  let profile = $state(null);
  let reputation = $state([]);
  let loading = $state(true);
  let error = $state("");

  // Avatar
  let avatarUrl = $state("");
  let cropSrc = $state("");
  let savingAvatar = $state(false);

  // Settings modal
  let showSettings = $state(false);
  let settingsTab = $state("profile"); // "profile" | "links" | "security"
  let editNickname = $state("");
  let editBio = $state("");
  let editLinks = $state([]);
  let editAvatarUrl = $state("");
  let editVisibility = $state({ show_total_earned: true, show_total_spent: true, show_submitted: true, show_won: true, show_win_rate: true, show_created: true });
  let saving = $state(false);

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
  }

  async function save() {
    error = ""; saving = true;
    try {
      await backend.update_profile(editNickname, editAvatarUrl, editBio, editVisibility);
      showSettings = false;
      await load();
    } catch (e) { error = e.message || "Failed to save"; }
    saving = false;
  }

  async function setupProfile() {
    saving = true;
    try {
      await backend.update_profile(editNickname || "Anonymous", "", "", editVisibility);
      await load();
    } catch (e) { error = e.message || "Failed"; }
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
    } catch (e) { error = e.message || "Failed to save links"; }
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
    } catch (e) { error = 'Failed to upload avatar: ' + e.message; }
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

  const roleLabels = { hunter: "Bounty Hunter", creator: "Bounty Creator", evaluator: "Evaluator" };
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
  {:else if !profile && isOwn}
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
            <button class="gear-btn" onclick={() => openSettings("profile")} title="Settings">
              <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83-2.83l.06-.06A1.65 1.65 0 0 0 4.68 15a1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 2.83-2.83l.06.06A1.65 1.65 0 0 0 9 4.68a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 2.83l-.06.06A1.65 1.65 0 0 0 19.4 9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg>
            </button>
          {/if}
        </div>
      </div>

      <!-- Role Tabs -->
      {#if roles.length > 0}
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
    </div>
  {/if}
</div>

<!-- Settings Modal -->
{#if showSettings}
  <div class="modal-overlay" onclick={() => showSettings = false}>
    <div class="modal" onclick={(e) => e.stopPropagation()}>
      <div class="modal-header">
        <h2>Settings</h2>
        <button class="modal-close" onclick={() => showSettings = false}>
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M18 6L6 18M6 6l12 12"/></svg>
        </button>
      </div>

      <!-- Settings tabs -->
      <div class="stabs">
        <button class="stab" class:active={settingsTab === "profile"} onclick={() => settingsTab = "profile"}>Profile</button>
        <button class="stab" class:active={settingsTab === "links"} onclick={() => settingsTab = "links"}>Links</button>
        <button class="stab" class:active={settingsTab === "preferences"} onclick={() => settingsTab = "preferences"}>Preferences</button>
        <button class="stab" class:active={settingsTab === "security"} onclick={() => { settingsTab = "security"; resetSeedState(); }}>Security</button>
      </div>

      <div class="modal-body">
        {#if error}<div class="error-msg">{error}</div>{/if}

        <!-- Profile tab: avatar + nickname + bio + privacy -->
        {#if settingsTab === "profile"}
          <div class="avatar-edit-section">
            <label class="avatar-edit-trigger">
              {#if avatarUrl}
                <img src={avatarUrl} alt="" class="avatar-edit-img" />
              {:else}
                <div class="avatar-edit-fallback">{editNickname ? editNickname.charAt(0).toUpperCase() : "?"}</div>
              {/if}
              <div class="avatar-edit-overlay">
                <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M23 19a2 2 0 01-2 2H3a2 2 0 01-2-2V8a2 2 0 012-2h4l2-3h6l2 3h4a2 2 0 012 2z"/><circle cx="12" cy="13" r="4"/></svg>
                Change
              </div>
              <input type="file" accept="image/png,image/jpeg,image/webp" onchange={handleAvatarSelect} hidden />
            </label>
          </div>

          <div class="field">
            <label for="nick">Nickname</label>
            <input id="nick" type="text" bind:value={editNickname} maxlength="50" />
          </div>
          <div class="field">
            <label for="bio">Bio</label>
            <textarea id="bio" rows="3" bind:value={editBio} maxlength="500" placeholder="Tell us about yourself..."></textarea>
            <span class="char-count">{editBio.length}/500</span>
          </div>

          <div class="sec-divider"></div>

          <p class="privacy-hint">Choose what others can see on your profile.</p>
          <div class="privacy-list">
            <button class="privacy-item" class:on={editVisibility.show_total_earned} onclick={() => { editVisibility.show_total_earned = !editVisibility.show_total_earned; editVisibility = editVisibility; }}>
              <div class="privacy-info"><span class="privacy-label">Total Earned</span><span class="privacy-desc">ICP earned from bounties</span></div>
              <div class="toggle-switch"><div class="toggle-thumb"></div></div>
            </button>
            <button class="privacy-item" class:on={editVisibility.show_total_spent} onclick={() => { editVisibility.show_total_spent = !editVisibility.show_total_spent; editVisibility = editVisibility; }}>
              <div class="privacy-info"><span class="privacy-label">Total Spent</span><span class="privacy-desc">ICP spent on bounties</span></div>
              <div class="toggle-switch"><div class="toggle-thumb"></div></div>
            </button>
            <button class="privacy-item" class:on={editVisibility.show_submitted} onclick={() => { editVisibility.show_submitted = !editVisibility.show_submitted; editVisibility = editVisibility; }}>
              <div class="privacy-info"><span class="privacy-label">Submitted</span><span class="privacy-desc">Number of bounties submitted</span></div>
              <div class="toggle-switch"><div class="toggle-thumb"></div></div>
            </button>
            <button class="privacy-item" class:on={editVisibility.show_won} onclick={() => { editVisibility.show_won = !editVisibility.show_won; editVisibility = editVisibility; }}>
              <div class="privacy-info"><span class="privacy-label">Won</span><span class="privacy-desc">Number of bounties won</span></div>
              <div class="toggle-switch"><div class="toggle-thumb"></div></div>
            </button>
            <button class="privacy-item" class:on={editVisibility.show_win_rate} onclick={() => { editVisibility.show_win_rate = !editVisibility.show_win_rate; editVisibility = editVisibility; }}>
              <div class="privacy-info"><span class="privacy-label">Win Rate</span><span class="privacy-desc">Your win percentage</span></div>
              <div class="toggle-switch"><div class="toggle-thumb"></div></div>
            </button>
            <button class="privacy-item" class:on={editVisibility.show_created} onclick={() => { editVisibility.show_created = !editVisibility.show_created; editVisibility = editVisibility; }}>
              <div class="privacy-info"><span class="privacy-label">Created</span><span class="privacy-desc">Number of bounties created</span></div>
              <div class="toggle-switch"><div class="toggle-thumb"></div></div>
            </button>
          </div>

          <div class="modal-actions">
            <button class="cancel-btn" onclick={() => { showSettings = false; load(); }}>Cancel</button>
            <button class="primary-btn" onclick={save} disabled={saving}>{saving ? "Saving..." : "Save"}</button>
          </div>

        <!-- Links tab -->
        {:else if settingsTab === "links"}
          <p class="links-hint">Add your social profiles and website so others can find you.</p>

          {#each editLinks as link, i}
            <div class="link-entry">
              <div class="link-row">
                <select class="link-platform" bind:value={link.platform} onchange={() => { link.url = ""; editLinks = editLinks; }}>
                  {#each PLATFORMS as p}
                    <option value={p.value}>{p.label}</option>
                  {/each}
                </select>
                <input
                  class="link-url"
                  class:invalid={linkErrors[i]}
                  type="url"
                  bind:value={link.url}
                  oninput={() => editLinks = editLinks}
                  placeholder={PLATFORMS.find(p => p.value === link.platform)?.placeholder || "https://..."}
                />
                <button class="link-remove" onclick={() => removeLink(i)} title="Remove">
                  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M18 6L6 18M6 6l12 12"/></svg>
                </button>
              </div>
              {#if linkErrors[i]}
                <span class="link-error">{linkErrors[i]}</span>
              {/if}
            </div>
          {/each}

          {#if editLinks.length < 10}
            <button class="add-link-btn" onclick={addLink}>
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 5v14M5 12h14"/></svg>
              Add link
            </button>
          {/if}

          <div class="modal-actions">
            <button class="cancel-btn" onclick={() => { showSettings = false; load(); }}>Cancel</button>
            <button class="primary-btn" onclick={saveLinks} disabled={saving}>{saving ? "Saving..." : "Save Links"}</button>
          </div>

        <!-- Preferences tab: fiat currency -->
        {:else if settingsTab === "preferences"}
          <div class="sec-block">
            <h4>Display Currency</h4>
            <p class="sec-desc">Token amounts will show fiat equivalent in your chosen currency.</p>
            <div class="currency-grid">
              {#each Object.entries(FIAT_CURRENCIES) as [key, cur]}
                <button
                  class="currency-chip"
                  class:selected={$fiatCurrency === key}
                  onclick={() => $fiatCurrency = key}
                >
                  <span class="cur-symbol">{cur.symbol}</span>
                  <span class="cur-code">{cur.code}</span>
                </button>
              {/each}
            </div>
          </div>

        <!-- Security tab: recovery, password, principal, auth, sign out -->
        {:else if settingsTab === "security"}
          {#if currentAuthMethod === "mnemonic"}
            <div class="sec-block">
              <h4>Recovery Phrase</h4>
              <p class="sec-desc">View your 12-word seed phrase to back up your account.</p>
              {#if !seedRevealed}
                <div class="seed-warning">
                  <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="var(--accent)" stroke-width="2"><path d="M10.29 3.86L1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z"/><line x1="12" y1="9" x2="12" y2="13"/><line x1="12" y1="17" x2="12.01" y2="17"/></svg>
                  <span>Never share your seed phrase with anyone.</span>
                </div>
                {#if seedError}<div class="error-msg">{seedError}</div>{/if}
                <div class="field">
                  <label for="seed-pwd">Password</label>
                  <input id="seed-pwd" type="password" bind:value={seedPassword} placeholder="Enter session password" onkeydown={(e) => e.key === 'Enter' && recoverSeed()} />
                </div>
                <button class="primary-btn full" onclick={recoverSeed} disabled={seedLoading || !seedPassword}>
                  {seedLoading ? "Decrypting..." : "Reveal"}
                </button>
              {:else}
                <div class="seed-words">
                  {#each seedPhrase.split(" ") as word, i}
                    <div class="seed-word"><span class="seed-num">{i + 1}</span><span>{word}</span></div>
                  {/each}
                </div>
                <div class="seed-actions">
                  <button class="primary-btn full" onclick={copySeed}>Copy</button>
                  <button class="cancel-btn full" onclick={resetSeedState}>Hide</button>
                </div>
              {/if}
            </div>

            <div class="sec-divider"></div>

            <div class="sec-block">
              <h4>Change Password</h4>
              <p class="sec-desc">Update the password used to encrypt your seed phrase.</p>
              {#if passwordError}<div class="error-msg">{passwordError}</div>{/if}
              {#if passwordSuccess}
                <div class="success-msg">Password changed!</div>
              {:else}
                <div class="field">
                  <label for="cur-pwd">Current</label>
                  <input id="cur-pwd" type="password" bind:value={currentPassword} />
                </div>
                <div class="field">
                  <label for="new-pwd">New</label>
                  <input id="new-pwd" type="password" bind:value={newPassword} placeholder="Min 6 characters" />
                </div>
                <div class="field">
                  <label for="confirm-pwd">Confirm</label>
                  <input id="confirm-pwd" type="password" bind:value={confirmPassword} onkeydown={(e) => e.key === 'Enter' && changePassword()} />
                </div>
                <button class="primary-btn full" onclick={changePassword} disabled={passwordLoading}>
                  {passwordLoading ? "Changing..." : "Update Password"}
                </button>
              {/if}
            </div>

            <div class="sec-divider"></div>
          {/if}

          <div class="sec-block">
            <h4>Principal ID</h4>
            <div class="principal-display">
              <code>{principalToString(principal)}</code>
              <button class="copy-sm" onclick={copyPrincipal}>{copiedPid ? "Copied" : "Copy"}</button>
            </div>
          </div>

          <div class="sec-divider"></div>

          <div class="sec-block">
            <h4>Auth Method</h4>
            <div class="auth-method-tag">{currentAuthMethod === "mnemonic" ? "Seed Phrase" : currentAuthMethod === "ii" ? "Internet Identity" : currentAuthMethod === "dev" ? "Dev Identity" : currentAuthMethod || "Unknown"}</div>
          </div>

          <div class="sec-divider"></div>

          <div class="sec-block">
            <h4>Export Data</h4>
            <p class="sec-desc">Download your profile, stats, and reputation as JSON.</p>
            <button class="primary-btn full" onclick={exportData}>Download JSON</button>
          </div>

          <div class="sec-divider"></div>

          <div class="sec-block">
            <button class="signout-btn" onclick={async () => { await logout(); showSettings = false; if (onback) onback(); }}>Sign out</button>
          </div>
        {/if}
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
  .hero-content { position: relative; display: flex; align-items: center; gap: 24px; }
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
</style>
