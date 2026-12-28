<script lang="ts">
import { Pencil, X } from "@lucide/svelte";
import type { Attachment } from "svelte/attachments";
import { feedStore, uiStore } from "#lib/store.svelte.js";
import { findFeedFolderId } from "#lib/utils/feeds.js";
import Modal from "./Modal.svelte";

const target = $state(uiStore.editFeedTarget);
let name = $state(target?.name ?? "");
const sourceId = $state(target?.source_id ?? "");
const sourceType = $state(target?.source_type ?? "");
let selectedFolderId = $state<number | null>(getFeedFolderId(target?.id));
let isBluesky = $derived(sourceType === "bluesky");

function getFeedFolderId(feedId: number | undefined): number | null {
  if (feedId === undefined) return null;
  return findFeedFolderId(feedStore.folders, feedId);
}

function closeDialog() {
  uiStore.showEditFeedDialog = false;
  uiStore.editFeedTarget = null;
}

async function submit() {
  if (!(name.trim() && target)) return;
  const url = isBluesky ? `bsky:${sourceId.trim()}` : sourceId.trim();
  // Move only when the feed itself saved, so a rejected rename cannot still
  // change the folder.
  if (await feedStore.renameFeed(target.id, name.trim(), url)) {
    await feedStore.moveFeed(target.id, selectedFolderId === 0 ? null : selectedFolderId);
  }
  closeDialog();
}

function onKeyDown(e: KeyboardEvent) {
  if (e.key === "Enter" && name.trim()) {
    submit();
  }
}

const focusOnMount: Attachment<HTMLInputElement> = (node) => {
  node.focus();
  node.select();
};
</script>

<Modal isOpen={true} onclose={closeDialog} width="420px" label="Edit Feed">
  <div class="modal-header">
    <h3><Pencil size={18} /> Edit Feed</h3>
    <button type="button" class="icon-btn" onclick={closeDialog} aria-label="Close">
      <X size={18} />
    </button>
  </div>
  <label class="field">
    <span>Name</span>
    <input type="text" bind:value={name} placeholder="Feed name" onkeydown={onKeyDown} {@attach focusOnMount}>
  </label>
  <div class="field">
    <span id="feed-source-id-label">{isBluesky ? "Bluesky DID" : "URL"}</span>
    <input aria-labelledby="feed-source-id-label" type="text" value={sourceId} readonly>
  </div>
  <span class="field-note">The address is fixed — remove the feed and add it again to change the source.</span>
  <div class="field">
    <span id="feed-folder-label">Folder</span>
    <select id="feed-folder-select" aria-labelledby="feed-folder-label" bind:value={selectedFolderId}>
      <option value={0}>Root (no folder)</option>
      {#each feedStore.folders.filter((f) => f.id !== 0) as folder (folder.id)}
        <option value={folder.id}>{folder.name}</option>
      {/each}
    </select>
  </div>
  <div class="modal-actions">
    <button type="button" class="secondary" onclick={closeDialog}>Cancel</button>
    <button type="button" class="primary" disabled={!name.trim()} onclick={submit}>Save</button>
  </div>
</Modal>

<style>
.field {
  display: flex;
  flex-direction: column;
  gap: 4px;
  margin-bottom: 0.75rem;
}

.field span {
  font-size: var(--font-size-base);
  color: var(--text-secondary);
}

.field input {
  width: 100%;
}

.field input[readonly] {
  color: var(--text-secondary);
  cursor: text;
  user-select: text;
}

.field select {
  width: 100%;
  cursor: pointer;
}

.field-note {
  display: block;
  font-size: var(--font-size-base);
  color: var(--text-secondary);
  margin: -0.25rem 0 0.75rem;
}
</style>
