import type { CategoryBreakdown } from "@/types";
import { cn } from "@/lib/utils";
import { ProgressBar } from "@/components/ui/ProgressBar";
import type { ProgressCopy } from "@/lib/progressCopy";

/**
 * One bar per topic on a shared baseline and a shared 0–100% scale: how far through
 * each topic you are. Lengths on a common baseline are the most accurately compared
 * visual encoding — far better than the angles of a donut. Sizes are in the text.
 */
export function TopicBars({ categories, copy, className }: { categories: CategoryBreakdown[]; copy: ProgressCopy; className?: string }) {
  const sorted = [...categories].sort((a, b) => b.totalLessons - a.totalLessons);

  return (
    <ul className={cn("flex flex-col gap-5", className)} data-testid="progress__TopicBars__list">
      {sorted.map((c) => {
        const donePct = c.totalLessons ? (c.completedLessons / c.totalLessons) * 100 : 0;
        const name = copy.categories[c.category] ?? c.category;
        const lessons = copy.courseLessonCount(c.completedLessons, c.totalLessons);
        return (
          <li key={c.category} className="flex flex-col gap-2" data-testid={`progress__TopicBars__listItem__${c.category}`}>
            <div className="flex items-baseline justify-between gap-3">
              <span className="flex min-w-0 flex-col gap-0.5">
                <span className="truncate font-sans text-sm font-medium text-foreground">{name}</span>
                <span className="font-sans text-xs tabular-nums text-muted-foreground">
                  {copy.topicCourseCount(c.count)} · {lessons}
                </span>
              </span>
              <span className="shrink-0 font-sans text-sm font-medium tabular-nums text-foreground">
                {Math.round(donePct)}%
              </span>
            </div>
            <ProgressBar
              value={donePct}
              label={`${name}: ${lessons}`}
            />
          </li>
        );
      })}
    </ul>
  );
}
