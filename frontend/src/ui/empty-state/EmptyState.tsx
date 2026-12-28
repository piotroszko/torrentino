import type { JSX } from "@solidjs/web";
import { createUniqueId, Show } from "solid-js";
import { cx } from "../../lib/cx";

export interface EmptyStateProps {
  title: string;
  description: JSX.Element;
  action?: JSX.Element;
  class?: string;
}

export function EmptyState(props: EmptyStateProps) {
  const headingId = createUniqueId();

  return (
    <section
      aria-labelledby={headingId}
      class={cx(
        "grid justify-items-center gap-3 rounded-xl border border-dashed border-border bg-surface px-6 py-10 text-center",
        props.class,
      )}
    >
      <span
        aria-hidden="true"
        class="grid size-9 place-items-center rounded-full border border-border text-lg text-muted"
      >
        —
      </span>
      <div class="grid max-w-md gap-1.5">
        <h2 id={headingId} class="font-semibold text-foreground">
          {props.title}
        </h2>
        <p class="text-sm leading-6 text-muted">{props.description}</p>
      </div>
      <Show when={props.action}>{(action) => action()}</Show>
    </section>
  );
}
