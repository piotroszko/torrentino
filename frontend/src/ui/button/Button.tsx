import type { JSX } from "@solidjs/web";
import { cx } from "../../lib/cx";

export type ButtonVariant = "primary" | "secondary" | "quiet" | "danger";
export type ButtonSize = "sm" | "md";

export interface ButtonProps {
  children: JSX.Element;
  variant?: ButtonVariant;
  size?: ButtonSize;
  type?: "button" | "submit" | "reset";
  disabled?: boolean;
  ariaLabel?: string;
  class?: string;
  onClick?: JSX.EventHandler<HTMLButtonElement, MouseEvent>;
}

const VARIANT_CLASS: Record<ButtonVariant, string> = {
  primary: "border border-accent bg-accent text-accent-foreground hover:bg-accent/90",
  secondary:
    "border border-border bg-surface text-foreground hover:border-muted hover:bg-surface/80",
  quiet: "border border-transparent bg-transparent text-foreground hover:bg-surface",
  danger: "border border-danger/50 bg-danger/10 text-danger hover:bg-danger/20",
};

const SIZE_CLASS: Record<ButtonSize, string> = {
  sm: "min-h-9 gap-2 rounded-md px-3 text-xs",
  md: "min-h-11 gap-2 rounded-lg px-4 text-sm",
};

export function Button(props: ButtonProps) {
  return (
    <button
      type={props.type ?? "button"}
      disabled={props.disabled}
      aria-label={props.ariaLabel}
      onClick={props.onClick}
      class={cx(
        "inline-flex items-center justify-center whitespace-nowrap font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent disabled:cursor-not-allowed disabled:opacity-50",
        SIZE_CLASS[props.size ?? "md"],
        VARIANT_CLASS[props.variant ?? "primary"],
        props.class,
      )}
    >
      {props.children}
    </button>
  );
}
