import type { JSX } from "@solidjs/web";
import { cx } from "../../lib/cx";

export type StatusTone = "success" | "neutral" | "warning" | "danger";

export interface StatusBadgeProps {
  children: JSX.Element;
  tone: StatusTone;
  class?: string;
}

const DOT_CLASS: Record<StatusTone, string> = {
  success: "bg-success",
  neutral: "bg-muted",
  warning: "bg-warning",
  danger: "bg-danger",
};

export function StatusBadge(props: StatusBadgeProps) {
  return (
    <span
      class={cx("inline-flex items-center gap-2 text-xs font-medium text-foreground", props.class)}
    >
      <span class={cx("size-2 shrink-0 rounded-full", DOT_CLASS[props.tone])} aria-hidden="true" />
      {props.children}
    </span>
  );
}
