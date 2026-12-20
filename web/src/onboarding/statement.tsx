import type { NewPlan } from "@wasm/scotfree.js";
import { FileUp } from "lucide-react";
import { useState } from "react";

import { Button } from "@/components/ui/button";
import { useFilePicker } from "@/files/picker";
import { cn, messageOf } from "@/lib/utils";

/** The statement a benefit is read from, picked and read into the answers. */
export function StatementUpload({
  answers,
  isPartner,
  changed,
}: {
  answers: NewPlan;
  isPartner: boolean;
  changed: () => void;
}) {
  const [outcome, setOutcome] = useState<{
    said: string;
    isRefused: boolean;
  } | null>(null);
  const picker = useFilePicker(
    ".xml",
    "Social Security statement",
    async (file) => {
      try {
        const said = answers.importStatement(isPartner, await file.text());
        changed();
        setOutcome({ said, isRefused: false });
      } catch (thrown) {
        setOutcome({ said: messageOf(thrown), isRefused: true });
      }
    },
  );
  return (
    <div className="flex flex-wrap items-center gap-3">
      <Button type="button" variant="outline" onClick={picker.open}>
        <FileUp aria-hidden />
        {isPartner
          ? "Upload your partner's statement"
          : "Upload your statement"}
      </Button>
      {picker.element}
      {outcome && (
        <p
          role={outcome.isRefused ? "alert" : "status"}
          className={cn(
            "w-full text-sm",
            outcome.isRefused ? "text-destructive" : "text-muted-foreground",
          )}
        >
          {outcome.said}
        </p>
      )}
    </div>
  );
}
