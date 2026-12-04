<script lang="ts">
import { resolveHttpUrl } from "#lib/utils/articleContent.js";
import { copyText } from "#lib/utils/clipboard.js";
import ContextMenu from "../ContextMenu.svelte";

let menuVisible = $state(false);
let menuX = $state(0);
let menuY = $state(0);
let selectedText = $state("");
let linkUrl = $state<string | null>(null);

export function show(event: MouseEvent, articleUrl: string) {
  event.preventDefault();
  event.stopPropagation();
  const target = event.target instanceof Element ? event.target : null;
  const anchor = target?.closest("a");
  linkUrl = anchor ? resolveHttpUrl(anchor.getAttribute("href") ?? "", articleUrl) : null;
  selectedText = window.getSelection()?.toString().trim() ?? "";
  // Nothing to copy from plain text: keep the menu closed rather than empty.
  if (!linkUrl && !selectedText) return;
  menuX = event.clientX;
  menuY = event.clientY;
  menuVisible = true;
}

export function close() {
  menuVisible = false;
}

function copySelection() {
  void copyText(selectedText);
  close();
}

function copyLink() {
  if (linkUrl) void copyText(linkUrl);
  close();
}
</script>

<ContextMenu x={menuX} y={menuY} visible={menuVisible} onClose={close}>
  {#if selectedText}
    <button type="button" onclick={copySelection}>Copy</button>
  {/if}
  {#if linkUrl}
    <button type="button" onclick={copyLink}>Copy Link</button>
  {/if}
</ContextMenu>
