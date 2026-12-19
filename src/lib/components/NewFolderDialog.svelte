<script lang="ts">
import { FolderPen, FolderPlus, X } from "@lucide/svelte";
import type { Attachment } from "svelte/attachments";
import { feedStore, uiStore } from "#lib/store.svelte.js";
import Modal from "./Modal.svelte";

let isRename = $derived(!!uiStore.renameFolderTarget);
let name = $state(uiStore.renameFolderTarget?.name ?? "");

function closeDialog() {
  uiStore.showNewFolderDialog = false;
  uiStore.renameFolderTarget = null;
}

function submit() {
  if (!name.trim()) return;
  if (isRename && uiStore.renameFolderTarget) {
    feedStore.renameFolder(uiStore.renameFolderTarget.id, name.trim());
  } else {
    feedStore.createFolder(name.trim());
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
  if (isRename) node.select();
};
</script>

<Modal isOpen={true} onclose={closeDialog} width="350px" label={isRename ? "Rename Folder" : "New Folder"}>
  <div class="modal-header">
    <h3>
      {#if isRename}
        <FolderPen size={18} />
      {:else}
        <FolderPlus size={18} />
      {/if}
      {isRename ? "Rename Folder" : "New Folder"}
    </h3>
    <button type="button" class="icon-btn" onclick={closeDialog} aria-label="Close">
      <X size={18} />
    </button>
  </div>
  <input type="text" bind:value={name} placeholder="Enter folder name" onkeydown={onKeyDown} {@attach focusOnMount}>
  <div class="modal-actions">
    <button type="button" class="secondary" onclick={closeDialog}>Cancel</button>
    <button type="button" class="primary" disabled={!name.trim()} onclick={submit}>
      {isRename ? "Rename" : "Create"}
    </button>
  </div>
</Modal>

<style>
input {
  width: 100%;
}
</style>
