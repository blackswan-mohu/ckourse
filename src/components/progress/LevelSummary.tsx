import { cn } from "@/lib/utils";
import type { DashboardStats } from "@/types";
import { MAX_LEVEL, getLevelFraction } from "@/lib/levels";
import { ProgressRing } from "@/components/ui/progress-ring";
import { reachableLevels } from "@/lib/learningProgress";
import type { ProgressCopy } from "@/lib/progressCopy";

interface LevelSummaryProps {
  stats: DashboardStats;
  copy: ProgressCopy;
  className?: string;
}

/**
 * Where you are and what's next, in one glance: a ring for progress within the
 * current level beside the four-step journey showing the whole climb.
 */
export function LevelSummary({ stats, copy, className }: LevelSummaryProps) {
  const steps = reachableLevels(stats.totalLessons, stats.completedLessons);
  const level = Math.max(1, Math.min(stats.userLevel, steps.length));
  const name = copy.levelNames[level - 1];
  const next = steps[level];
  const pct = next ? getLevelFraction(level, stats.lessonsToNextLevel) * 100 : steps.length > 1 ? 100 : 0;
  const detail = next
    ? copy.toLevel(stats.lessonsToNextLevel, copy.levelNames[level])
    : level === MAX_LEVEL ? copy.levelAtMax
      : level > 1 ? copy.levelAtLibraryMax : copy.courseLessonCount(stats.completedLessons, stats.totalLessons);
  const fill = (level - 1 + (next ? pct / 100 : 0)) / Math.max(1, steps.length - 1);
  const trackWidth = (steps.length - 1) * 100;

  return (
    <div className={cn("flex flex-col gap-6 lg:flex-row lg:items-center lg:gap-10", className)}>
      <div className="flex min-w-0 items-center gap-4 lg:max-w-[52%]">
        <ProgressRing value={pct} size={84} stroke={8} label={detail} className="shrink-0">
          <span className="flex flex-col items-center leading-none">
            <span className="font-sans text-[11px] font-medium text-muted-foreground">{copy.level}</span>
            <span className="mt-1 font-heading text-3xl font-semibold tabular-nums text-foreground">{level}</span>
          </span>
        </ProgressRing>
        <div className="min-w-0">
          <h2 className="font-heading text-2xl leading-tight font-semibold text-foreground">{name}</h2>
          <p className="mt-1 font-sans text-sm text-muted-foreground">{detail}</p>
        </div>
      </div>

      {steps.length > 1 && <ol
        className="relative grid min-w-0 flex-1"
        style={{ gridTemplateColumns: `repeat(${steps.length}, minmax(0, 1fr))` }}
        aria-label={copy.journey}
        data-testid="progress__LevelSummary__list"
      >
        {steps.map((l, i) => {
          const reached = l.level <= level;
          const current = l.level === level;
          return (
            <li
              key={l.level}
              data-testid={`progress__LevelSummary__listItem__${l.level}`}
              aria-current={current ? "step" : undefined}
              className="relative flex flex-col items-center gap-2 text-center"
            >
              {i === 0 && <>
                <span aria-hidden="true" className="pointer-events-none absolute top-[5px] left-1/2 h-0.5 rounded-full bg-accent" style={{ width: `${trackWidth}%` }} />
                <span aria-hidden="true" className="pointer-events-none absolute top-[5px] left-1/2 h-0.5 rounded-full bg-primary"
                  style={{ width: `${Math.min(1, Math.max(0, fill)) * trackWidth}%` }} />
              </>}
              <span
                className={cn(
                  "relative size-3 rounded-full",
                  reached ? "bg-primary" : "bg-card ring-2 ring-accent ring-inset",
                  current && "ring-4 ring-primary/25",
                )}
              />
              <span className="flex flex-col">
                <span
                  className={cn(
                    "font-sans text-xs",
                    current ? "font-semibold text-foreground" : "text-muted-foreground",
                  )}
                >
                  {copy.levelNames[l.level - 1]}
                </span>
                <span className="font-sans text-[11px] tabular-nums text-muted-foreground">
                  {l.threshold === 0 ? copy.levelStart : copy.lessonCount(l.threshold)}
                </span>
              </span>
            </li>
          );
        })}
      </ol>}
    </div>
  );
}
