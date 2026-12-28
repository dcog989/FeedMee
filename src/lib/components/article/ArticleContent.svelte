<script module lang="ts">
import DOMPurify from "dompurify";

DOMPurify.addHook("afterSanitizeAttributes", (node: Element) => {
  if (node.tagName === "A" && node.hasAttribute("href")) {
    node.setAttribute("target", "_blank");
    node.setAttribute("rel", "noopener noreferrer");
  }
  if (node.tagName === "IMG") {
    const dataOriginal = node.getAttribute("data-original");
    const dataSrc = node.getAttribute("data-src");
    if (dataOriginal) {
      node.setAttribute("src", dataOriginal);
      node.removeAttribute("data-original");
    } else if (dataSrc) {
      node.setAttribute("src", dataSrc);
      node.removeAttribute("data-src");
    }
    const dataSrcset = node.getAttribute("data-srcset");
    if (dataSrcset) {
      node.setAttribute("srcset", dataSrcset);
      node.removeAttribute("data-srcset");
    }
    node.setAttribute("loading", "lazy");
  }
});
</script>

<script lang="ts">
import { CircleAlert } from "@lucide/svelte";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { Attachment } from "svelte/attachments";
import { hideTooltip, moveTooltip, scheduleTooltip } from "#lib/actions/tooltip.svelte.js";
import { resolveHttpUrl } from "#lib/utils/articleContent.js";

let {
  rawHtml = "",
  loadError = false,
  articleUrl = "",
}: {
  rawHtml?: string;
  loadError?: boolean;
  articleUrl?: string;
} = $props();

let displayHtml = $derived(rawHtml ? DOMPurify.sanitize(rawHtml) : "");

function handleContentClick(e: MouseEvent) {
  const anchor = (e.target as HTMLElement | null)?.closest("a");
  if (!anchor) return;
  e.preventDefault();
  const target = resolveHttpUrl(anchor.getAttribute("href") ?? "", articleUrl);
  if (target) openUrl(target).catch((error) => console.error("openUrl failed:", error));
}

// Attachment rather than onclick: keyboard activation of the sanitized links also
// fires click, so the handler stays a plain listener and the div stays static.
const contentClicks: Attachment<HTMLElement> = (node) => {
  // The links come from sanitized feed HTML, so no Svelte attachment can be put on
  // them: show the shared tooltip from one delegated listener instead.
  let hoveredUrl: string | null = null;

  function onOver(e: MouseEvent) {
    const anchor = (e.target as HTMLElement | null)?.closest("a[href]");
    hoveredUrl = anchor?.getAttribute("href") ?? null;
    if (hoveredUrl) scheduleTooltip(e, hoveredUrl);
    else hideTooltip();
  }

  function onMove(e: MouseEvent) {
    if (hoveredUrl) moveTooltip(e);
  }

  function onOut(e: MouseEvent) {
    // Moving to another link fires its mouseover first.
    if ((e.relatedTarget as HTMLElement | null)?.closest?.("a[href]")) return;
    hoveredUrl = null;
    hideTooltip();
  }

  node.addEventListener("click", handleContentClick);
  node.addEventListener("mouseover", onOver);
  node.addEventListener("mousemove", onMove);
  node.addEventListener("mouseout", onOut);
  return () => {
    node.removeEventListener("click", handleContentClick);
    node.removeEventListener("mouseover", onOver);
    node.removeEventListener("mousemove", onMove);
    node.removeEventListener("mouseout", onOut);
    hideTooltip();
  };
};
</script>

{#if loadError}
  <div class="error-banner">
    <CircleAlert size={16} />
    <span>Could not extract full content. Showing summary instead.</span>
  </div>
{/if}

<div class="summary" {@attach contentClicks}>
  {@html displayHtml}
</div>

<style>
.error-banner {
  background-color: var(--color-danger-bg);
  color: var(--color-danger);
  padding: 12px;
  border-radius: 6px;
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 1.5rem;
  font-size: var(--font-size-base);
}

.summary {
  line-height: 1.8;
  font-size: var(--font-size-article-body);
  font-family: var(--font-body-override, var(--font-body));
  color: var(--color-body, var(--text-primary));
}

.summary :global(p) {
  margin-bottom: 1.5rem;
}

.summary :global(*) {
  /* biome-ignore lint/complexity/noImportantStyles: override RSS feed styles */
  color: inherit !important;
  /* biome-ignore lint/complexity/noImportantStyles: override RSS feed styles */
  background-color: transparent !important;
  /* biome-ignore lint/complexity/noImportantStyles: override RSS feed styles */
  max-width: 100% !important;
}

.summary :global(a) {
  /* biome-ignore lint/complexity/noImportantStyles: override RSS feed link styles */
  color: var(--accent-muted) !important;
  text-decoration: none;
  /* biome-ignore lint/complexity/noImportantStyles: override RSS feed pointer */
  cursor: pointer !important;
}

.summary :global(a:hover) {
  text-decoration: underline;
}

.summary :global(img) {
  max-width: 100%;
  height: auto;
  border-radius: 4px;
  /* biome-ignore lint/complexity/noImportantStyles: override RSS feed img bg */
  background-color: initial !important;
}
</style>
