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

<Modal isOpen={true} onclose={closeDialog} label="Manage Content" class="manage-modal">
  <div class="modal-header bordered">
    <h3><Rss size={18} /> Manage Content</h3>
    <button type="button" class="icon-btn" onclick={closeDialog} aria-label="Close">
      <X size={18} />
    </button>
  </div>

  <div class="modal-content">
    <div class="form-container">
      <h4 class="section-label">Add Feed</h4>

      <div class="hint">Add RSS/Atom, websites, or Bluesky profiles</div>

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

      <hr>

      <h4 class="section-label">Import / Export</h4>

      <div class="opml-row">
        <button type="button" class="secondary" onclick={handleImport}>Import OPML File</button>
        <button type="button" class="secondary" onclick={handleExport}>Export OPML File</button>
      </div>

      <hr>

      <h4 class="section-label">Blocked Phrases</h4>

      <div class="textarea-group">
        <label for="blocked-phrases" class="hint">Block articles matching phrases, one per line</label>
        <textarea id="blocked-phrases" bind:value={blockedText} placeholder="Bad Content" rows="4"></textarea>
      </div>
    </div>
  </div>
</Modal>

<style>
:global(.manage-modal) {
  --modal-padding: 0;
  min-width: 460px;
  max-width: 640px;
  display: flex;
  flex-direction: column;
}

.modal-content {
  padding: 0.75rem 1rem;
  overflow-y: auto;
  overflow-x: hidden;
}

.form-container {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
  min-width: 0;
}

.section-label {
  margin: 0 0 0.25rem;
}

.input-group {
  display: flex;
  gap: 8px;
  padding-left: 0.75rem;
}

.input-group input {
  flex: 1;
  min-width: 0;
}

.opml-row {
  display: flex;
  gap: 8px;
  padding-left: 0.75rem;
}

.opml-row button {
  flex: 1;
}

.form-group {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  padding-left: 0.75rem;
}

.form-group label {
  flex: 0 0 180px;
  font-size: var(--font-size-base);
  color: var(--text-secondary);
}

.form-group select {
  flex: 1;
  min-width: 0;
  cursor: pointer;
}

.hint {
  display: block;
  font-size: var(--font-size-xs);
  color: var(--text-secondary);
  margin: 0;
  padding: 0 0.75rem;
}

.success-message {
  color: #2ecc71;
  font-size: var(--font-size-base);
  margin: 0 0 0 0.75rem;
  padding: 6px 10px;
  background: rgba(46, 204, 113, 0.1);
  border-radius: 4px;
}

.error-message {
  color: var(--color-danger);
  font-size: var(--font-size-base);
  margin: 0 0 0 0.75rem;
  padding: 6px 10px;
  background: var(--color-danger-bg);
  border-radius: 4px;
  word-break: break-word;
}

.textarea-group {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
  padding-left: 0.75rem;
}

.textarea-group .hint {
  margin: 0;
  padding: 0;
}

textarea {
  width: 100%;
  resize: vertical;
}

hr {
  border: none;
  border-top: 1px solid var(--border-color);
  margin: 0.5rem 0;
  width: 100%;
}
</style>
