import type { Attachment } from "svelte/attachments";

// Global state for the tooltip
export const tooltipState = $state({
  visible: false,
  text: "",
  x: 0,
  y: 0,
});

export type TooltipText = string | (() => string);

const CURSOR_OFFSET_X = 10;
const CURSOR_OFFSET_Y = 15;
// Long enough to not flash over content the pointer merely crosses.
const SHOW_DELAY_MS = 750;

let showTimer: ReturnType<typeof setTimeout> | null = null;

function cancelShow() {
  if (showTimer) clearTimeout(showTimer);
  showTimer = null;
}

export function moveTooltip(e: MouseEvent) {
  tooltipState.x = e.clientX + CURSOR_OFFSET_X;
  tooltipState.y = e.clientY + CURSOR_OFFSET_Y;
}

export function scheduleTooltip(e: MouseEvent, text: string) {
  cancelShow();
  if (!text) return;
  // Track the pointer now; the hint appears at wherever it stopped.
  moveTooltip(e);
  showTimer = setTimeout(() => {
    showTimer = null;
    tooltipState.text = text;
    tooltipState.visible = true;
  }, SHOW_DELAY_MS);
}

export function hideTooltip() {
  cancelShow();
  tooltipState.visible = false;
}

export function tooltip(text: TooltipText): Attachment<HTMLElement> {
  return (node) => {
    const read = () => (typeof text === "function" ? text() : text);

    function onMouseEnter(e: MouseEvent) {
      scheduleTooltip(e, read());
    }

    function onMouseMove(e: MouseEvent) {
      moveTooltip(e);
    }

    function onMouseLeave() {
      hideTooltip();
    }

    node.addEventListener("mouseenter", onMouseEnter);
    node.addEventListener("mousemove", onMouseMove);
    node.addEventListener("mouseleave", onMouseLeave);

    return () => {
      node.removeEventListener("mouseenter", onMouseEnter);
      node.removeEventListener("mousemove", onMouseMove);
      node.removeEventListener("mouseleave", onMouseLeave);
      hideTooltip();
    };
  };
}
