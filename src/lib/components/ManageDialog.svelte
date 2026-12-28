<script lang="ts">
import { Rss, X } from "@lucide/svelte";
import type { Attachment } from "svelte/attachments";
import { feedStore, uiStore } from "#lib/store.svelte.js";
import { normaliseFeedUrl } from "#lib/utils/feeds.js";
import Modal from "./Modal.svelte";

let newFeedUrl = $state("");
let selectedFolderId = $state<number | null>(null);
let isSubmitting = $state(false);
let errorMessage = $state("");
let successMessage = $state("");

let blockedText = $state(feedStore.blockedPhrases.join("\n"));

let feedUrl = $derived(normaliseFeedUrl(newFeedUrl));
let canSubmit = $derived(feedUrl !== null && !isSubmitting);

function closeDialog() {
  const phrases = blockedText
    .split("\n")
    .map((s) => s.trim())
    .filter((s) => s.length > 0);
  // Saving unconditionally reloads the article list, which drops the reader's
  // scroll position and selection.
  if (phrases.join("\n") !== feedStore.blockedPhrases.join("\n")) {
    feedStore.setBlockedPhrases(phrases);
  }
  uiStore.showAddDialog = false;
}

async function submitAddFeed() {
  const url = normaliseFeedUrl(newFeedUrl);
  if (!url || isSubmitting) return;
  isSubmitting = true;
  errorMessage = "";
  successMessage = "";
  try {
    await feedStore.addFeed(url, selectedFolderId);
    successMessage = "Feed added successfully";
    await new Promise((r) => setTimeout(r, 1200));
    closeDialog();
  } catch (e) {
    errorMessage = String(e);
  } finally {
    isSubmitting = false;
  }
}

function handleImport() {
  feedStore.importOpml();
  closeDialog();
}

async function handleExport() {
  await feedStore.exportOpml();
  closeDialog();
}

function onKeyDown(e: KeyboardEvent) {
  if (e.key === "Enter" && canSubmit) {
    submitAddFeed();
  }
}

const focusOnMount: Attachment<HTMLElement> = (node) => {
  node.focus();
};
</script>

<Modal isOpen={true} onclose={closeDialog} width="400px" label="Manage Content">
  <div class="modal-header">
    <h3><Rss size={18} /> Manage Content</h3>
    <button type="button" class="icon-btn" onclick={closeDialog} aria-label="Close">
      <X size={18} />
    </button>
  </div>
  <div class="input-group">
    <input
      type="text"
      bind:value={newFeedUrl}
      placeholder="Feed URL or Bluesky profile URL"
      onkeydown={onKeyDown}
      {@attach focusOnMount}
      disabled={isSubmitting}
    >
    <button type="button" class="primary" disabled={!canSubmit} onclick={submitAddFeed}>
      {#if successMessage}
        Added!
      {:else if isSubmitting}
        Adding Feed...
      {:else}
        Add Feed
      {/if}
    </button>
  </div>

  <div class="hint">Supports RSS/Atom feeds, websites, and Bluesky profiles</div>

  {#if successMessage}
    <div class="success-message">{successMessage}</div>
  {:else if errorMessage}
    <div class="error-message">{errorMessage}</div>
  {/if}

  <div class="form-group">
    <label for="folder-select">Add to folder</label>
    <select id="folder-select" bind:value={selectedFolderId}>
      <option value={null}>Root (no folder)</option>
      {#each feedStore.folders.filter((f) => f.id !== 0) as folder (folder.id)}
        <option value={folder.id}>{folder.name}</option>
      {/each}
    </select>
  </div>

  <div class="divider">
    <span>OR</span>
  </div>

  <div class="opml-row">
    <button type="button" class="secondary" onclick={handleImport}>Import OPML File</button>
    <button type="button" class="secondary" onclick={handleExport}>Export OPML File</button>
  </div>

  <div class="divider">
    <span>Blocked Phrases</span>
  </div>

  <div class="form-group">
    <label for="blocked-phrases">One phrase per line — articles matching any will be hidden</label>
    <textarea id="blocked-phrases" bind:value={blockedText} placeholder="Bad Content" rows="4"></textarea>
  </div>
</Modal>

<style>
.input-group {
  display: flex;
  gap: 8px;
  margin-bottom: 1rem;
}

.input-group input {
  flex: 1;
}

.opml-row {
  display: flex;
  gap: 8px;
}

.opml-row button {
  flex: 1;
}

.form-group {
  margin-bottom: 1rem;
}

.form-group label {
  display: block;
  font-size: var(--font-size-base);
  color: var(--text-secondary);
  margin-bottom: 4px;
}

.form-group select {
  width: 100%;
  cursor: pointer;
}

.hint {
  font-size: var(--font-size-xs);
  color: var(--text-secondary);
  margin-bottom: 0.75rem;
  padding: 0 2px;
}

.success-message {
  color: #2ecc71;
  font-size: var(--font-size-base);
  margin-bottom: 0.75rem;
  padding: 6px 10px;
  background: rgba(46, 204, 113, 0.1);
  border-radius: 4px;
}

.error-message {
  color: var(--color-danger);
  font-size: var(--font-size-base);
  margin-bottom: 0.75rem;
  padding: 6px 10px;
  background: var(--color-danger-bg);
  border-radius: 4px;
  word-break: break-word;
}

.divider {
  display: flex;
  align-items: center;
  text-align: center;
  margin: 1rem 0;
  color: var(--text-secondary);
  font-size: var(--font-size-base);
}

.divider::before,
.divider::after {
  content: "";
  flex: 1;
  border-bottom: 1px solid var(--border-color);
}

.divider span {
  padding: 0 10px;
}

textarea {
  width: 100%;
  resize: vertical;
}
</style>
