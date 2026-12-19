<script lang="ts">
import { ArrowUpDown, Bookmark, CalendarDays, Clock, Mail, MailOpen } from "@lucide/svelte";
import { tooltip } from "#lib/actions/tooltip.svelte.js";
import { FEED_ID_LATEST, FEED_ID_SAVED, FEED_ID_TODAY, feedStore, settingsStore } from "#lib/store.svelte.js";
import ArticleSearch from "./ArticleSearch.svelte";
</script>

<div class="list-toolbar app-toolbar">
  <div class="toolbar-left">
    <button
      type="button"
      class={["tool-btn", { active: feedStore.selectedFeedId === FEED_ID_LATEST }]}
      onclick={() => feedStore.selectFeed(FEED_ID_LATEST)}
      {@attach tooltip("Latest")}
      aria-label="Latest"
    >
      <Clock size={18} />
    </button>
    <button
      type="button"
      class={["tool-btn", { active: feedStore.selectedFeedId === FEED_ID_TODAY }]}
      onclick={() => feedStore.selectFeed(FEED_ID_TODAY)}
      {@attach tooltip("Today")}
      aria-label="Today"
    >
      <CalendarDays size={18} />
    </button>
    <button
      type="button"
      class={["tool-btn", { active: feedStore.selectedFeedId === FEED_ID_SAVED }]}
      onclick={() => feedStore.selectFeed(FEED_ID_SAVED)}
      {@attach tooltip("Bookmarks")}
      aria-label="Bookmarks"
    >
      <Bookmark size={18} />
    </button>
    <ArticleSearch />
  </div>
  <div class="toolbar-right">
    <button
      type="button"
      class="tool-btn"
      onclick={() => settingsStore.setSortOrder(settingsStore.sortOrder === "desc" ? "asc" : "desc")}
      {@attach tooltip(settingsStore.sortOrder === "desc" ? "Sort: Newest First" : "Sort: Oldest First")}
      aria-label={settingsStore.sortOrder === "desc" ? "Sort Newest First" : "Sort Oldest First"}
    >
      <ArrowUpDown size={18} />
    </button>

    {#if feedStore.selectedFeedId !== FEED_ID_SAVED}
      <button
        type="button"
        class="tool-btn"
        onclick={() => feedStore.markAllRead()}
        {@attach tooltip("Mark All Read")}
        aria-label="Mark All Read"
      >
        <MailOpen size={18} />
      </button>
      <button
        type="button"
        class="tool-btn"
        onclick={() => feedStore.markAllUnread()}
        {@attach tooltip("Mark All Unread")}
        aria-label="Mark All Unread"
      >
        <Mail size={18} style="transform: translateY(2px)" />
      </button>
    {/if}
  </div>
</div>

<style>
.list-toolbar {
  justify-content: space-between;
}

.toolbar-left,
.toolbar-right {
  display: flex;
  align-items: center;
  gap: 4px;
}

.toolbar-left {
  flex: 1;
  min-width: 0;
}

.tool-btn.active {
  color: var(--accent-muted);
}
</style>
