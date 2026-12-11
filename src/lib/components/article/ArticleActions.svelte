<script lang="ts">
import { Bookmark, Eye, Tags } from "@lucide/svelte";
import { tooltip } from "#lib/actions/tooltip.svelte.js";
import TagPopover from "#lib/components/TagPopover.svelte";
import { articleStore } from "#lib/store.svelte.js";
import { createTagPopover } from "#lib/tagPopover.svelte.js";
import type { Article } from "#lib/types.js";

let {
  article,
  isLoadingFull = false,
  hasFullContent = false,
  onLoadFullContent,
}: {
  article: Article;
  isLoadingFull?: boolean;
  hasFullContent?: boolean;
  onLoadFullContent?: () => void;
} = $props();

const tags = createTagPopover();
</script>

<span class="meta-actions">
  <button
    type="button"
    class="icon-btn action-btn"
    class:active={article.has_tags || tags.articleId !== null}
    onclick={(e) => tags.toggle(e, article.id)}
    use:tooltip={"Tags"}
    aria-label="Tags"
  >
    <Tags size={24} fill={article.has_tags ? "currentColor" : "none"} />
  </button>

  <button
    type="button"
    class="icon-btn action-btn"
    class:active={article.is_saved}
    onclick={() => articleStore.toggleSaved(article)}
    use:tooltip={"Bookmark"}
    aria-label="Bookmark"
  >
    <Bookmark size={24} fill={article.is_saved ? "currentColor" : "none"} />
  </button>

  <button
    type="button"
    class="icon-btn action-btn"
    onclick={onLoadFullContent}
    use:tooltip={"Load Full Content"}
    disabled={isLoadingFull || hasFullContent}
    aria-label="Load Full Content"
  >
    {#if isLoadingFull}
      <span class="spinner"></span>
    {:else}
      <Eye size={24} />
    {/if}
  </button>
</span>

<TagPopover articleId={tags.articleId} x={tags.x} y={tags.y} onClose={tags.close} />

<style>
.meta-actions {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 0.25rem;
}

.action-btn {
  padding: 6px;
  transition:
    background-color 0.2s,
    opacity 0.2s;
}

.spinner {
  width: 14px;
  height: 14px;
  border: 2px solid var(--text-secondary);
  border-top-color: transparent;
  border-radius: 50%;
  animation: spin 1s linear infinite;
}
</style>
