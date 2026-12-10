const gutter = 10;
const triggerGap = 6;

export function battleMenuPosition(
  trigger: Pick<DOMRect, "left" | "right" | "top" | "bottom">,
  menu: Pick<DOMRect, "width" | "height">,
  viewport: { width: number; height: number },
  preferAbove = false,
) {
  const below = viewport.height - gutter - trigger.bottom - triggerGap;
  const above = trigger.top - triggerGap - gutter;
  const heightLimit = viewport.height * 0.6;
  const opensAbove =
    preferAbove ||
    (Math.min(menu.height, heightLimit) > below && above > below);
  const rightLimit = viewport.width - gutter - menu.width;
  const alignedLeft =
    trigger.left <= rightLimit ? trigger.left : trigger.right - menu.width;

  return {
    left: Math.max(gutter, Math.min(alignedLeft, rightLimit)),
    top: opensAbove ? undefined : trigger.bottom + triggerGap,
    bottom: opensAbove ? viewport.height - trigger.top + triggerGap : undefined,
    maxHeight: Math.max(0, Math.min(heightLimit, opensAbove ? above : below)),
  };
}
