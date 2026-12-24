import { useId, useState } from "react";
import { CaretDownIcon as CaretDown, CheckCircleIcon as CheckCircle, MedalIcon as Medal } from "@phosphor-icons/react";
import { ProgressBar } from "@/components/ui/ProgressBar";
import type { progressMilestones } from "@/lib/learningProgress";
import { milestoneHint, milestoneName, type ProgressCopy } from "@/lib/progressCopy";
import { cn } from "@/lib/utils";

type Milestones = ReturnType<typeof progressMilestones>;

export function LearningMilestones({ milestones, copy }: { milestones: Milestones; copy: ProgressCopy }) {
  const [open, setOpen] = useState(false);
  const listId = useId();
  const { next, earned, upcoming } = milestones;
  if (earned.length + upcoming.length === 0) return null;

  return (
    <div className="border-t border-border px-4 sm:px-7">
      <button
        type="button"
        aria-expanded={open}
        aria-controls={listId}
        data-testid="progress__LearningMilestones__toggle"
        className="-mx-2 flex w-[calc(100%+1rem)] items-center gap-3 rounded-xl px-2 py-3 text-left transition-colors hover:bg-accent/60 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
        onClick={() => setOpen(!open)}
      >
        <Medal aria-hidden="true" className="size-5 shrink-0 text-primary" />
        <span className="min-w-0 flex-1">
          <span className="block text-xs font-medium text-muted-foreground">{next ? copy.closestMilestone : copy.milestones}</span>
          <span className="block text-sm font-semibold text-foreground">{next ? milestoneName(next, copy) : copy.milestonesDone}</span>
        </span>
        {next && <span className="max-w-[42%] text-right text-xs text-muted-foreground">{milestoneHint(next, copy)}</span>}
        <CaretDown aria-hidden="true" className={cn("size-3.5 shrink-0 text-muted-foreground transition-transform motion-reduce:transition-none", open && "rotate-180")} />
      </button>
      <div
        id={listId}
        aria-hidden={!open}
        className={cn("grid transition-[grid-template-rows,opacity] duration-250 ease-out motion-reduce:transition-none", open ? "grid-rows-[1fr] opacity-100" : "grid-rows-[0fr] opacity-0")}
      >
        <div className="overflow-hidden">
          <ul className="grid gap-x-6 gap-y-3 pt-2 pb-4 md:grid-cols-2" aria-label={copy.milestones} data-testid="progress__LearningMilestones__list">
            {[...earned, ...upcoming].map((item) => {
              const done = item.value >= item.target;
              const name = milestoneName(item, copy);
              return (
                <li key={item.id} className="flex min-w-0 flex-col gap-2" data-testid={`progress__LearningMilestones__listItem__${item.id}`}>
                  <div className="flex items-center justify-between gap-3 text-xs">
                    <span className="flex min-w-0 items-center gap-1.5 text-foreground">
                      {done && <CheckCircle aria-hidden="true" weight="fill" className="size-3.5 shrink-0 text-primary" />}
                      {name}
                    </span>
                    <span className="max-w-[46%] text-right text-muted-foreground">{done ? copy.unlocked : milestoneHint(item, copy)}</span>
                  </div>
                  {!done && <ProgressBar value={(item.value / item.target) * 100} label={name} className="h-1" />}
                </li>
              );
            })}
          </ul>
        </div>
      </div>
    </div>
  );
}
