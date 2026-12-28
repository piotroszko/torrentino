import { createUniqueId } from "solid-js";
import { cx } from "../../lib/cx";
import { FieldLabel } from "../field-label/FieldLabel";

export interface CheckboxFieldProps {
  label: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  id?: string;
  description?: string;
  disabled?: boolean;
  class?: string;
}

export function CheckboxField(props: CheckboxFieldProps) {
  const generatedId = createUniqueId();
  const inputId = props.id ?? generatedId;

  return (
    <label
      for={inputId}
      class={cx(
        "flex min-h-11 items-center gap-3 rounded-lg border border-border bg-surface px-3 py-2 text-sm text-foreground has-[:disabled]:cursor-not-allowed has-[:disabled]:opacity-50",
        props.class,
      )}
    >
      <input
        id={inputId}
        type="checkbox"
        checked={props.checked}
        disabled={props.disabled}
        onChange={(event) => props.onChange(event.currentTarget.checked)}
        class="size-4 shrink-0 accent-accent focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent"
      />
      <FieldLabel as="span" variant="control" label={props.label} description={props.description} />
    </label>
  );
}
