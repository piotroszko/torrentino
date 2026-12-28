import type { JSX } from "@solidjs/web";
import { cx } from "../../lib/cx";

export type AlertTone = "info" | "success" | "warning" | "error";

export interface AlertProps {
  children: JSX.Element;
  tone?: AlertTone;
  class?: string;
}

const TONE_CLASS: Record<AlertTone, string> = {
  info: "border-accent/30 bg-accent/5 text-foreground",
  success: "border-success/30 bg-success/5 text-foreground",
  warning: "border-warning/30 bg-warning/5 text-foreground",
  error: "border-danger/30 bg-danger/5 text-danger",
};

export function Alert(props: AlertProps) {
  const tone = props.tone ?? "error";
  return (
    <div
      role={tone === "error" ? "alert" : "status"}
      class={cx("rounded-lg border px-3 py-2 text-sm leading-5", TONE_CLASS[tone], props.class)}
    >
      {props.children}
    </div>
  );
}
