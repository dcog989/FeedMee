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

export function showTooltip(e: MouseEvent, text: string) {
  if (!text) return;
  tooltipState.text = text;
  tooltipState.visible = true;
  moveTooltip(e);
}

export function moveTooltip(e: MouseEvent) {
  tooltipState.x = e.clientX + CURSOR_OFFSET_X;
  tooltipState.y = e.clientY + CURSOR_OFFSET_Y;
}

export function hideTooltip() {
  tooltipState.visible = false;
}

export function tooltip(node: HTMLElement, text: TooltipText) {
  const read = () => (typeof text === "function" ? text() : text);

  function onMouseEnter(e: MouseEvent) {
    showTooltip(e, read());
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

  return {
    update(newText: TooltipText) {
      text = newText;
    },
    destroy() {
      node.removeEventListener("mouseenter", onMouseEnter);
      node.removeEventListener("mousemove", onMouseMove);
      node.removeEventListener("mouseleave", onMouseLeave);
      hideTooltip();
    },
  };
}
