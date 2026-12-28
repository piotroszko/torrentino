import type { JSX } from "@solidjs/web";
import { createUniqueId, Show } from "solid-js";
import { cx } from "../../lib/cx";

export interface CardProps {
  title: JSX.Element;
  description?: JSX.Element;
  action?: JSX.Element;
  children?: JSX.Element;
  class?: string;
}

export function Card(props: CardProps) {
  const headingId = createUniqueId();

  return (
    <section
      aria-labelledby={headingId}
      class={cx("rounded-xl border border-border bg-surface p-5", props.class)}
    >
      <header class="flex flex-wrap items-start justify-between gap-4">
        <div class="min-w-0">
          <h2 id={headingId} class="text-sm font-semibold text-foreground">
            {props.title}
          </h2>
          <Show when={props.description}>
            {(description) => <div class="mt-1 text-sm leading-5 text-muted">{description()}</div>}
          </Show>
        </div>
        <Show when={props.action}>{(action) => <div class="shrink-0">{action()}</div>}</Show>
      </header>
      <Show when={props.children}>{(children) => <div class="mt-4">{children()}</div>}</Show>
    </section>
  );
}
