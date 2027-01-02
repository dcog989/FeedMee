<script lang="ts">
import { ExternalLink } from "@lucide/svelte";
import { openUrl } from "@tauri-apps/plugin-opener";
import { tooltip } from "#lib/actions/tooltip.svelte.js";
import { appState, articleStore } from "#lib/store.svelte.js";
import { bodyEmbedsImage, stripDuplicateTitle } from "#lib/utils/articleContent.js";
import { getFavicon, getFaviconFallback, handleFaviconError } from "#lib/utils/favicon.js";
import { findFeed } from "#lib/utils/feeds.js";
import logoUrl from "../../../assets/feedmee.svg?url";
import ArticleActions from "./article/ArticleActions.svelte";
import ArticleContent from "./article/ArticleContent.svelte";
import ReadingContextMenu from "./article/ReadingContextMenu.svelte";

let paneEl: HTMLElement | undefined = $state();
let readingMenu: ReadingContextMenu;
let fullContent = $state<string | null>(null);
let isLoadingFull = $state(false);
let loadError = $state(false);
// Plain, not $state: the reset effect bumps it, and an effect that reads state
// it also writes re-triggers itself forever.
let loadGen = 0;

let rawHtml = $derived(fullContent ?? articleStore.selectedArticle?.summary ?? "");
let heroImage = $derived(articleStore.selectedArticle?.image_url ?? "");
// Avoid duplicating an image the article body already embeds.
let showHero = $derived(Boolean(heroImage) && !bodyEmbedsImage(rawHtml, heroImage));
// One text node, so markup whitespace cannot add a second space after the comma.
let byline = $derived.by(() => {
  const article = articleStore.selectedArticle;
  if (!article) return "";
  return [getFeedDomain(article.feed_id), article.author].filter(Boolean).join(", ");
});

let faviconFeed = $derived.by(() => {
  const article = articleStore.selectedArticle;
  return article ? findFeed(appState.folders, article.feed_id) : undefined;
});
let faviconUrl = $derived(faviconFeed?.display_url || articleStore.selectedArticle?.url || "");
let faviconSrc = $derived(faviconFeed?.icon_url || getFavicon(faviconUrl));

$effect(() => {
  if (articleStore.selectedArticle) {
    fullContent = null;
    isLoadingFull = false;
    loadError = false;
    // Invalidate an extraction started for the article we just left.
    loadGen += 1;
    paneEl?.scrollTo(0, 0);
  }
});

async function loadFullContent() {
  const article = articleStore.selectedArticle;
  if (!article) return;
  const gen = ++loadGen;
  isLoadingFull = true;
  loadError = false;
  const content = await articleStore.fetchFullContent(article);
  if (gen !== loadGen) return;
  if (content) {
    fullContent = stripDuplicateTitle(content, article.title);
  } else {
    loadError = true;
  }
  isLoadingFull = false;
}

function onArticleContextMenu(e: MouseEvent) {
  const article = articleStore.selectedArticle;
  if (article) readingMenu.show(e, article.url);
}

function formatDate(ts: number) {
  const d = new Date(ts * 1000);
  const datePart = d.toLocaleDateString(undefined, {
    day: "numeric",
    month: "long",
    year: "numeric",
  });
  const timePart = d.toLocaleTimeString(undefined, {
    hour: "2-digit",
    minute: "2-digit",
  });
  return `${datePart}, ${timePart}`;
}

function getFeedDomain(feedId: number): string {
  const feed = findFeed(appState.folders, feedId);
  if (!feed) return "";
  try {
    return new URL(feed.display_url).hostname.replace(/^www\./, "");
  } catch {
    return feed.name;
  }
}
</script>

<main class="pane" bind:this={paneEl} oncontextmenu={onArticleContextMenu} onscroll={() => readingMenu?.close()}>
  {#if articleStore.selectedArticle}
    <article class="article-content">
      <header>
        <span class="article-actions">
          <ArticleActions
            article={articleStore.selectedArticle}
            {isLoadingFull}
            hasFullContent={!!fullContent}
            onLoadFullContent={loadFullContent}
          />
        </span>
        <h1>
          <a
            href={articleStore.selectedArticle.url}
            onclick={(e) => {
              e.preventDefault();
              if (articleStore.selectedArticle) openUrl(articleStore.selectedArticle.url);
            }}
            rel="noopener noreferrer"
            class="title-link"
            {@attach tooltip(articleStore.selectedArticle.url)}
          >
            {articleStore.selectedArticle.title}
          </a>
        </h1>
        <div class="meta-row">
          <div class="meta-left">
            {#if faviconUrl}
              <img
                class="article-favicon"
                src={faviconSrc}
                data-fallback={getFaviconFallback(faviconUrl)}
                alt=""
                loading="lazy"
                onerror={handleFaviconError}
              >
            {/if}
            <span>{byline}</span>
          </div>
          <span class="date">{formatDate(articleStore.selectedArticle.timestamp)}</span>
        </div>
      </header>

      {#if showHero}
        <p>
          <img
            class="article-hero"
            src={heroImage}
            alt=""
            loading="lazy"
            onerror={(e) => {
              const img = e.currentTarget as HTMLImageElement;
              img.style.display = "none";
            }}
          >
        </p>
      {/if}

      <ArticleContent {rawHtml} {loadError} articleUrl={articleStore.selectedArticle.url} />

      <footer class="article-footer">
        <a
          href={articleStore.selectedArticle.url}
          target="_blank"
          rel="noopener noreferrer"
          class="original-link"
          {@attach tooltip(articleStore.selectedArticle.url)}
          onclick={(e) => {
            e.preventDefault();
            if (articleStore.selectedArticle) openUrl(articleStore.selectedArticle.url);
          }}
        >
          Read original article
          <ExternalLink size={12} />
        </a>
      </footer>
    </article>
  {:else}
    <div class="empty-state">
      <p class="empty-hint">Select an article to start reading</p>
      <img src={logoUrl} alt="" class="empty-logo">
    </div>
  {/if}
</main>

<ReadingContextMenu bind:this={readingMenu} />

<style>
.pane {
  container-type: inline-size;
  background-color: var(--bg-article, var(--bg-reading));
  /* WebKitGTK reserves nothing for scrollbar-gutter here (custom scrollbar
     styles), so keep the track visible: its width is then always reserved and
     loading longer content cannot narrow the pane and shift the centered
     article column sideways. */
  overflow-y: scroll;
  height: 100%;
  padding: 2rem 3rem;
  box-sizing: border-box;
}

.article-content {
  position: relative;
  max-width: 700px;
  margin: 0 auto;
}

/* Icons live in the gutter right of the text column; when the pane is too
   narrow for a gutter they float back inside the column. */
.article-actions {
  position: absolute;
  top: 0;
  left: calc(100% + 1rem);
}

@container (max-width: 810px) {
  .article-actions {
    position: static;
    float: right;
  }
}

h1 {
  font-family: var(--font-title, var(--font-serif));
  font-weight: 700;
  font-size: var(--font-size-article-title);
  margin-bottom: 0.8rem;
  line-height: 1.2;
}

.title-link {
  color: var(--color-title, var(--accent-muted));
  text-decoration: none;
}

.title-link:hover {
  text-decoration: underline;
  text-decoration-color: var(--accent-muted);
}

.meta-row {
  display: flex;
  justify-content: space-between;
  align-items: center;
  border-bottom: 1px solid var(--border-color);
  padding-bottom: 1rem;
  margin-bottom: 2rem;
  color: var(--text-secondary);
  font-size: var(--font-size-base);
}

.article-hero {
  display: block;
  width: 100%;
  max-width: 100%;
  height: auto;
  border-radius: 6px;
  margin-bottom: 2rem;
}

.meta-left {
  display: flex;
  align-items: center;
  gap: 6px;
}

.article-favicon {
  width: 20px;
  height: 20px;
  border-radius: 2px;
  flex: none;
}

:global(.favicon-failed) .article-favicon {
  display: none;
}

.article-footer {
  margin-top: 3rem;
  padding-top: 1.5rem;
  border-top: 1px solid var(--border-color);
}

.original-link {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: var(--text-secondary);
  text-decoration: none;
  font-size: var(--font-size-base);
  padding: 8px 12px;
  border: 1px solid var(--border-color);
  border-radius: 4px;
  transition: background-color 0.2s;
}

.original-link:hover {
  background-color: var(--bg-hover);
  color: var(--text-primary);
}

.empty-state {
  display: flex;
  flex-direction: column;
  justify-content: center;
  align-items: center;
  height: 100%;
  gap: 2rem;
}

.empty-hint {
  color: var(--text-secondary);
  font-size: var(--font-size-md);
  margin: 0;
  opacity: 0.6;
}

.empty-logo {
  width: min(60%, 320px);
  opacity: 0.3;
  user-select: none;
  pointer-events: none;
}
</style>
