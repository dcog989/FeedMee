<script lang="ts">
import { Bookmark, Image, Tags } from "@lucide/svelte";
import type { SvelteMap } from "svelte/reactivity";
import { tooltip } from "#lib/actions/tooltip.svelte.js";
import { articleStore } from "#lib/store.svelte.js";
import type { Article } from "#lib/types.js";
import { thumbnailCacheKey } from "#lib/utils/thumbnail.js";

let {
  article,
  isSelected,
  thumbnailSize,
  thumbnailCache,
  isTagOpen = false,
  onContextMenu,
  onTagToggle,
}: {
  article: Article;
  isSelected: boolean;
  thumbnailSize: number;
  thumbnailCache: SvelteMap<string, string>;
  isTagOpen?: boolean;
  onContextMenu: (e: MouseEvent, article: Article) => void;
  onTagToggle: (e: MouseEvent, article: Article) => void;
} = $props();

let cacheKey = $derived(thumbnailSize > 0 ? thumbnailCacheKey(article.image_url, article.url, thumbnailSize) : "");
let thumbnail = $derived(cacheKey ? thumbnailCache.get(cacheKey) : undefined);

function handleKeydown(e: KeyboardEvent) {
  // Space/Enter on the bookmark or tag button must activate the button, not the card.
  if (e.target !== e.currentTarget) return;
  if (e.key === "Enter" || e.key === " ") {
    e.preventDefault();
    articleStore.selectArticle(article);
  }
}
</script>

<div
  class={[
    "article-card",
    {
      selected: isSelected,
      unread: !article.is_read,
      "has-thumbnail": thumbnailSize > 0,
    },
  ]}
  onclick={() => articleStore.selectArticle(article)}
  oncontextmenu={(e) => onContextMenu(e, article)}
  onkeydown={handleKeydown}
  role="button"
  tabindex={isSelected ? 0 : -1}
  aria-current={isSelected}
>
  {#if thumbnailSize > 0}
    <div class="thumbnail-wrap" style="width:{thumbnailSize}px;height:{thumbnailSize}px">
      {#if thumbnail}
        <img src={thumbnail} alt="">
      {:else}
        <div class="thumb-fallback" style="width:{thumbnailSize}px;height:{thumbnailSize}px">
          <Image size={Math.round(thumbnailSize * 0.4)} />
        </div>
      {/if}
    </div>
  {/if}

  <div class="card-body">
    <span class="title" {@attach tooltip(article.url)}>{article.title}</span>

    <div class="meta-line">
      <div class="meta-left">
        <span class="date">{new Date(article.timestamp * 1000).toLocaleDateString()}</span>
        <span class="separator">•</span>
        <span class="author">{article.author}</span>
      </div>

      <div class="actions">
        <button
          type="button"
          class={["icon-btn", { active: article.has_tags || isTagOpen }]}
          onclick={(e) => onTagToggle(e, article)}
          {@attach tooltip("Tags")}
          aria-label="Tags"
        >
          <Tags size={14} fill={article.has_tags ? "currentColor" : "none"} />
        </button>

        <button
          type="button"
          class={["icon-btn", { active: article.is_saved }]}
          onclick={(e) => {
            e.stopPropagation();
            articleStore.toggleSaved(article);
          }}
          {@attach tooltip("Bookmark")}
          aria-label="Bookmark"
        >
          <Bookmark size={14} fill={article.is_saved ? "currentColor" : "none"} />
        </button>
      </div>
    </div>
  </div>
</div>

<style>
.article-card {
  display: block;
  width: 100%;
  padding: 0.8rem 1rem;
  text-align: left;
  border: none;
  border-bottom: 1px solid var(--border-color);
  background: transparent;
  cursor: pointer;
  font: inherit;
  color: var(--text-secondary);
  overflow: hidden;
  outline: none;
  box-sizing: border-box;
}

.article-card.has-thumbnail {
  display: flex;
  gap: 0.75rem;
  align-items: center;
}

.article-card.unread {
  color: var(--text-primary);
  font-weight: 400;
}

.article-card:hover {
  background-color: var(--bg-hover);
}

.article-card:focus-visible {
  background-color: var(--bg-hover);
  box-shadow: inset 4px 0 0 var(--border-color);
}

.article-card.selected {
  background-color: var(--bg-row-selected);
  border-left: 4px solid var(--accent-focus);
  padding-left: calc(1rem - 4px);
  color: var(--text-primary);
}

.thumbnail-wrap {
  flex-shrink: 0;
  border-radius: 6px;
  overflow: hidden;
  background: var(--bg-hover);
  display: flex;
  align-items: center;
  justify-content: center;
}

.thumbnail-wrap img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
  transition:
    filter 0.15s,
    opacity 0.15s;
}

/* Read articles: dim and desaturate the cached thumbnail instead of refetching it. */
.article-card:not(.unread) .thumbnail-wrap img {
  filter: grayscale(1) brightness(0.7);
  opacity: 0.6;
}

.thumb-fallback {
  color: var(--text-secondary);
  display: flex;
  align-items: center;
  justify-content: center;
}

.article-card:not(.unread) .thumb-fallback {
  opacity: 0.5;
}

.card-body {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  justify-content: center;
}

.title {
  display: -webkit-box;
  -webkit-line-clamp: 3;
  -webkit-box-orient: vertical;
  line-clamp: 3;
  overflow: hidden;
  font-family: var(--font-title, var(--font-serif));
  margin-bottom: 0.2rem;
  font-size: var(--font-size-md);
  font-weight: 400;
  line-height: 1.3;
  text-decoration: line-through;
  opacity: 0.7;
}

.unread .title {
  text-decoration: none;
  opacity: 1;
}

.meta-line {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: var(--font-size-xs);
  color: var(--text-secondary);
  margin-top: 0.4rem;
  font-weight: 400;
}

.meta-left {
  display: flex;
  gap: 6px;
  align-items: center;
  overflow: hidden;
}

.separator {
  opacity: 0.5;
}

.author {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.actions {
  display: flex;
  gap: 8px;
}

.icon-btn {
  opacity: 0.4;
  transition: opacity 0.2s;
}

.icon-btn:hover {
  opacity: 1;
}

.icon-btn.active {
  opacity: 1;
}
</style>
