import * as Tooltip from "@kobalte/core/tooltip";
import type { JSX } from "@solidjs/web";
import { Show } from "solid-js";
import { cx } from "../../lib/cx";

export type FieldLabelVariant = "default" | "compact" | "control";
export type FieldLabelElement = "label" | "div" | "span";

export interface FieldLabelProps {
  label: JSX.Element;
  description?: JSX.Element;
  required?: boolean;
  for?: string;
  id?: string;
  as?: FieldLabelElement;
  variant?: FieldLabelVariant;
  class?: string;
  labelClass?: string;
}

const VARIANT_CLASS: Record<FieldLabelVariant, string> = {
  default: "text-sm font-medium text-foreground",
  compact: "text-xs font-medium text-muted",
  control: "text-sm text-foreground",
};

function LabelText(props: FieldLabelProps) {
  return (
    <span id={props.id} class={cx(VARIANT_CLASS[props.variant ?? "default"], props.labelClass)}>
      <Show when={props.description} fallback={props.label}>
        <Tooltip.Root openDelay={350} closeDelay={100}>
          <Tooltip.Trigger
            as="span"
            tabindex={0}
            class="cursor-help rounded-sm underline decoration-dotted underline-offset-4 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent"
          >
            {props.label}
            <span
              aria-hidden="true"
              class="ml-1 inline-flex size-4 items-center justify-center rounded-full border border-border text-[10px] no-underline"
            >
              ?
            </span>
          </Tooltip.Trigger>
          <Tooltip.Portal>
            <Tooltip.Content class="z-50 max-w-xs rounded-lg border border-border bg-surface px-3 py-2 text-sm leading-5 text-foreground shadow-xl">
              {props.description}
            </Tooltip.Content>
          </Tooltip.Portal>
        </Tooltip.Root>
      </Show>
      <Show when={props.required}>
        <span aria-hidden="true" class="ml-1 text-danger">
          *
        </span>
      </Show>
    </span>
  );
}

export function FieldLabel(props: FieldLabelProps) {
  const label = <LabelText {...props} />;
  if (props.as === "span") return <span class={props.class}>{label}</span>;
  if (props.as === "div") return <div class={props.class}>{label}</div>;
  return (
    <label for={props.for} class={props.class}>
      {label}
    </label>
  );
}
