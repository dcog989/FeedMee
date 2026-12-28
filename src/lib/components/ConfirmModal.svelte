<script lang="ts">
import { Check, TriangleAlert, X } from "@lucide/svelte";
import { uiStore } from "#lib/store.svelte.js";
import Modal from "./Modal.svelte";

const title = $derived(
  uiStore.modalState.type === "confirm" ? "Confirmation" : uiStore.modalState.type === "success" ? "Success" : "Alert",
);
</script>

<Modal isOpen={uiStore.modalState.isOpen} label={title} onclose={() => uiStore.closeModal()}>
  <div class="modal-header">
    <h3>
      {#if uiStore.modalState.type === "confirm"}
        <TriangleAlert size={18} />
      {:else if uiStore.modalState.type === "success"}
        <Check size={18} />
      {/if}
      {title}
    </h3>
    <button type="button" class="icon-btn" onclick={() => uiStore.closeModal()} aria-label="Close">
      <X size={18} />
    </button>
  </div>
  <p>{uiStore.modalState.message}</p>
  <div class="modal-actions">
    {#if uiStore.modalState.type === "confirm"}
      <button type="button" class="secondary" onclick={() => uiStore.closeModal()}>Cancel</button>
    {/if}
    <button
      type="button"
      class={uiStore.modalState.type === "confirm" ? "danger" : "primary"}
      onclick={uiStore.modalState.onConfirm}
    >
      {uiStore.modalState.type === "confirm" ? "Confirm" : "OK"}
    </button>
  </div>
</Modal>

<style>
p {
  margin: 1rem 0 1.5rem 0;
  color: var(--text-secondary);
}
</style>
