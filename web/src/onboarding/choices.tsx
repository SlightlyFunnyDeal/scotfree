import { useId } from "react";

import { cn } from "@/lib/utils";
import type { FieldProps } from "@/plan/fields";
import { fieldId } from "@/plan/search";

/** A pick of a few offers as a column of cards, the one held checked. */
export function Choices({ view, editor, changed }: FieldProps) {
  const id = useId();
  return (
    <fieldset
      className="grid gap-2"
      aria-describedby={view.help ? `${id}-help` : undefined}
    >
      <legend className="mb-1.5 text-sm font-medium">{view.label}</legend>
      {view.help && (
        <p id={`${id}-help`} className="text-muted-foreground mb-1 text-xs">
          {view.help}
        </p>
      )}
      {view.offers.map((offer, index) => {
        const isHeld = offer.value === view.text;
        return (
          <label
            key={offer.value}
            className={cn(
              "bg-card flex cursor-pointer items-center gap-3 rounded-md border px-4 py-3 text-sm",
              isHeld && "border-primary ring-primary ring-1",
            )}
          >
            <input
              id={`${fieldId(view)}-${String(index)}`}
              type="radio"
              name={id}
              className="accent-primary size-4"
              checked={isHeld}
              onChange={() => {
                editor.set(view.key, undefined, offer.value);
                changed();
              }}
            />
            {offer.label}
          </label>
        );
      })}
    </fieldset>
  );
}
