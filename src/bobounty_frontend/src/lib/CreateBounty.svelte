<script>
  import WizardProgress from './create-bounty/WizardProgress.svelte';
  import StepType from './create-bounty/StepType.svelte';
  import StepDescribe from './create-bounty/StepDescribe.svelte';
  import StepDocs from './create-bounty/StepDocs.svelte';
  import StepAmount from './create-bounty/StepAmount.svelte';
  import StepDeadline from './create-bounty/StepDeadline.svelte';
  import StepReview from './create-bounty/StepReview.svelte';
  import { calcProposerBond, calcTotalCost, calcMinEvaluators, BOUNTY_TYPES } from './create-bounty/bounty-utils.js';
  import { approveSpend, refreshBalance, balance } from '$lib/wallet.js';

  let { backend, oncreated } = $props();

  let step = $state(1);
  let maxVisited = $state(1);
  let submitting = $state(false);
  let submitError = $state("");
  let submitPhase = $state(""); // "" | "approving" | "creating"

  let bountyImageBytes = $state(null);

  let draft = $state({
    bountyType: "",
    title: "",
    description: "",
    category: "",
    subcategory: "",
    amount: 0,
    deadlinePreset: null,
    deadlineCustom: "",
    deadlineDate: null,
    docs: "",
  });

  let stepValid = $state([false, false, true, false, false, true]);

  // Derived values — send subcategory as the category to backend (more specific)
  let resolvedCategory = $derived(draft.subcategory || draft.category);
  let proposerBond = $derived(calcProposerBond(draft.amount || 0));
  let totalCost = $derived(calcTotalCost(draft.amount || 0));
  let minEvaluators = $derived(calcMinEvaluators(draft.amount || 0));
  let selectedType = $derived(BOUNTY_TYPES.find(t => t.value === draft.bountyType));
  let needsDeadline = $derived(selectedType?.hasDeadline !== false);

  // For Continuous, deadline step is auto-valid if no deadline needed
  function setStepValid(stepIdx, valid) {
    stepValid[stepIdx] = valid;
  }

  // Auto-validate deadline step for Continuous (no deadline required)
  $effect(() => {
    if (!needsDeadline) {
      stepValid[4] = true; // deadline is step 5 (index 4)
    }
  });

  let isDocsStep = $derived(step === 3);

  function next() {
    if (!stepValid[step - 1]) return;
    let nextStep = step + 1;
    // Skip deadline step for Continuous
    if (nextStep === 5 && !needsDeadline) nextStep = 6;
    if (nextStep <= 6) {
      step = nextStep;
      if (step > maxVisited) maxVisited = step;
    }
  }

  function back() {
    let prevStep = step - 1;
    // Skip deadline step for Continuous
    if (prevStep === 5 && !needsDeadline) prevStep = 4;
    if (prevStep >= 1) step = prevStep;
  }

  function goToStep(n) {
    if (n <= maxVisited) step = n;
  }

  async function submit() {
    submitError = "";
    submitting = true;
    submitPhase = "approving";
    try {
      const combinedDesc = `${draft.title}\n\n${draft.description}\n\n${draft.docs || ''}`;
      const deadlineNs = draft.deadlineDate
        ? BigInt(draft.deadlineDate.getTime()) * 1000000n
        : 0n;
      const amountE8s = BigInt(Math.floor(draft.amount * 1e8));
      const bondE8s = BigInt(Math.floor(calcProposerBond(draft.amount) * 1e8));
      const totalE8s = amountE8s + bondE8s;
      // Fee buffer: approve fee (10_000) + transfer_from fee (10_000) + safety margin
      const approveAmount = totalE8s + 30_000n;

      // Step 1: Get canister principal and approve
      const canisterPrincipal = await backend.get_canister_principal();
      const canisterPrincipalText = canisterPrincipal.toText ? canisterPrincipal.toText() : canisterPrincipal.toString();
      await approveSpend(Number(approveAmount), canisterPrincipalText);

      // Step 2: Create the bounty (backend calls icrc2_transfer_from)
      submitPhase = "creating";
      const bountyId = await backend.create_bounty(draft.bountyType, combinedDesc, resolvedCategory, deadlineNs, amountE8s);

      if (bountyImageBytes) {
        try {
          await backend.set_bounty_image(bountyId, [...bountyImageBytes]);
        } catch (e) {
          console.error("Failed to upload bounty image:", e);
        }
      }
      refreshBalance();
      oncreated();
    } catch (e) {
      const msg = e.message || "Failed to create bounty";
      if (submitPhase === "creating") {
        submitError = msg + " — Your ICP approval will auto-expire in 5 minutes. Please try again.";
      } else {
        submitError = msg;
      }
    }
    submitting = false;
    submitPhase = "";
  }

  const stepLabels = ["Type", "Describe", "Docs", "Amount", "Deadline", "Review"];
</script>

<div class="wizard">
  <WizardProgress {step} steps={stepLabels} {maxVisited} onStepClick={goToStep} />

  <div class="wizard-body" class:expanded={isDocsStep}>
    {#if step === 1}
      <StepType bind:draft onvalidate={(v) => setStepValid(0, v)} />
    {:else if step === 2}
      <StepDescribe bind:draft {backend} onvalidate={(v) => setStepValid(1, v)} onimage={(bytes) => bountyImageBytes = bytes} />
    {:else if step === 3}
      <StepDocs bind:draft onvalidate={(v) => setStepValid(2, v)} />
    {:else if step === 4}
      <StepAmount bind:draft onvalidate={(v) => setStepValid(3, v)} />
    {:else if step === 5}
      {#if needsDeadline}
        <StepDeadline bind:draft onvalidate={(v) => setStepValid(4, v)} />
      {:else}
        <div class="no-deadline">
          <div class="no-deadline-icon">
            <svg width="32" height="32" viewBox="0 0 24 24" fill="none" stroke="var(--accent)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m17 2 4 4-4 4"/><path d="M3 11v-1a4 4 0 0 1 4-4h14"/><path d="m7 22-4-4 4-4"/><path d="M21 13v1a4 4 0 0 1-4 4H3"/></svg>
          </div>
          <h3>No deadline needed</h3>
          <p>Continuous bounties stay open until the pool is exhausted. Submissions are evaluated as they come in.</p>
        </div>
      {/if}
    {:else}
      <StepReview
        {draft}
        {resolvedCategory}
        {proposerBond}
        {totalCost}
        {minEvaluators}
        {submitError}
        {selectedType}
        {needsDeadline}
        onEditStep={goToStep}
      />
    {/if}
  </div>

  <div class="wizard-actions">
    <button class="btn-ghost" onclick={oncreated}>Cancel</button>
    <div class="actions-right">
      {#if step > 1}
        <button class="btn-ghost" onclick={back}>Back</button>
      {/if}
      {#if step < 6}
        <button class="btn-primary" onclick={next} disabled={!stepValid[step - 1]}>
          Continue
        </button>
      {:else}
        <button class="btn-primary" onclick={submit} disabled={submitting}>
          {#if submitPhase === "approving"}
            Approving ICP...
          {:else if submitPhase === "creating"}
            Creating Bounty...
          {:else}
            Approve & Create Bounty
          {/if}
        </button>
      {/if}
    </div>
  </div>
</div>

<style>
  .wizard {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    padding: 32px;
    width: 640px;
    transition: width 0.25s ease;
  }

  :global(.content:has(.wizard-body.expanded)) {
    max-width: 1000px !important;
  }

  .wizard:has(.wizard-body.expanded) {
    width: 900px;
  }

  .wizard-body {
    height: 520px;
    overflow-y: auto;
  }

  .wizard-body.expanded {
    height: 560px;
  }

  .wizard-actions {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-top: 28px;
    padding-top: 20px;
    border-top: 1px solid var(--border);
  }

  .actions-right {
    display: flex;
    gap: 8px;
  }

  button:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .no-deadline {
    text-align: center;
    padding: 40px 20px;
    animation: fadeIn 0.2s ease-out;
  }

  @keyframes fadeIn {
    from { opacity: 0; transform: translateX(16px); }
    to { opacity: 1; transform: translateX(0); }
  }

  .no-deadline-icon {
    margin-bottom: 16px;
  }

  .no-deadline h3 {
    font-size: 16px;
    font-weight: 600;
    margin-bottom: 8px;
  }

  .no-deadline p {
    font-size: 14px;
    color: var(--text-dim);
    line-height: 1.5;
    max-width: 400px;
    margin: 0 auto;
  }
</style>
