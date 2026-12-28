import { createUniqueId, Show } from "solid-js";
import { cx } from "../../lib/cx";
import { FieldLabel } from "../field-label/FieldLabel";

export interface TextFieldProps {
  label: string;
  value: string;
  onChange: (value: string) => void;
  id?: string;
  name?: string;
  type?: "text" | "email" | "password" | "search" | "url";
  placeholder?: string;
  description?: string;
  error?: string;
  required?: boolean;
  disabled?: boolean;
  autoComplete?: string;
  class?: string;
  inputClass?: string;
}

const INPUT_CLASS =
  "min-h-11 w-full rounded-lg border border-border bg-background px-3 text-sm text-foreground placeholder:text-muted focus-visible:border-accent focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent disabled:cursor-not-allowed disabled:opacity-50 aria-[invalid=true]:border-danger";

export function TextField(props: TextFieldProps) {
  const inputId = props.id ?? createUniqueId();
  const errorId = `${inputId}-error`;

  return (
    <div class={cx("grid min-w-0 gap-2", props.class)}>
      <FieldLabel
        for={inputId}
        label={props.label}
        description={props.description}
        required={props.required}
      />
      <input
        id={inputId}
        name={props.name}
        type={props.type ?? "text"}
        value={props.value}
        placeholder={props.placeholder}
        autocomplete={props.autoComplete}
        required={props.required}
        disabled={props.disabled}
        aria-invalid={props.error ? "true" : undefined}
        aria-describedby={props.error ? errorId : undefined}
        onInput={(event) => props.onChange(event.currentTarget.value)}
        class={cx(INPUT_CLASS, props.inputClass)}
      />
      <Show when={props.error}>
        {(error) => (
          <p id={errorId} class="text-xs leading-5 text-danger">
            {error()}
          </p>
        )}
      </Show>
    </div>
  );
}
