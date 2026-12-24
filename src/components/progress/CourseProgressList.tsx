import { Link } from "react-router-dom";
import { CheckIcon as Check } from "@phosphor-icons/react";
import type { CourseProgress, Lesson } from "@/types";
import { cn } from "@/lib/utils";
import { canFinishSoon, progressCoursePath, remainingLessons } from "@/lib/learningProgress";
import { progressDuration, type ProgressCopy } from "@/lib/progressCopy";
import { EASE_OUT } from "@/lib/constants";
import { ProgressBar } from "@/components/ui/ProgressBar";
import { CourseCover } from "@/components/dashboard/CourseCover";

function pct(c: CourseProgress): number {
  return c.totalLessons > 0 ? (c.completedLessons / c.totalLessons) * 100 : 0;
}

/** In-progress courses first (closest to done on top), then untouched, then finished. */
function rank(c: CourseProgress): number {
  const p = pct(c);
  if (p >= 100) return 2;
  if (p === 0) return 1;
  return 0;
}

function detail(c: CourseProgress, copy: ProgressCopy): string {
  const lessons = copy.courseLessonCount(c.completedLessons, c.totalLessons);
  const left = c.totalDurationMins - c.completedDurationMins;
  if (c.completedLessons === 0) return c.totalDurationMins > 0 ? `${lessons} · ${progressDuration(c.totalDurationMins, copy)}` : lessons;
  return left > 0 && remainingLessons(c) > 0 ? `${lessons} · ${copy.timeLeft(progressDuration(left, copy))}` : lessons;
}

export function CourseProgressList({ courses, nextLessons, copy, className }: {
  courses: CourseProgress[]; nextLessons: Map<number, Lesson>; copy: ProgressCopy; className?: string;
}) {
  const sorted = [...courses].sort((a, b) => rank(a) - rank(b) || pct(b) - pct(a));

  return (
    <ul className={cn("flex flex-col gap-1", className)} data-testid="progress__CourseProgressList__list">
      {sorted.map((c, i) => {
        const p = pct(c);
        const done = p >= 100;
        const soon = canFinishSoon(c);
        const lesson = soon ? nextLessons.get(c.id) : undefined;
        const lessonCount = copy.courseLessonCount(c.completedLessons, c.totalLessons);
        return (
          <li key={c.id} data-testid={`progress__CourseProgressList__listItem__${c.id}`}
            className="motion-reduce:[animation:none!important]"
            style={{ animation: `card-in 300ms ${EASE_OUT} ${Math.min(i, 10) * 30}ms both` }}>
            <Link
              to={progressCoursePath(c.id, lesson?.id)}
              data-testid={`progress__CourseProgressList__link__${c.id}`}
              className="-mx-2 flex items-center gap-3 rounded-xl px-2 py-3 transition-colors duration-150 hover:bg-secondary focus-visible:outline-2 focus-visible:outline-ring active:opacity-80 sm:gap-4"
            >
              <CourseCover
                title={c.title}
                accentColor={c.accentColor}
                showTitle={false}
                className="aspect-[16/10] w-12 shrink-0 rounded-lg sm:w-[72px]"
              />
              <span className="flex min-w-0 flex-1 flex-col gap-2.5">
                <span className="flex items-baseline justify-between gap-3">
                  <span className="flex min-w-0 flex-col gap-0.5">
                    <span className="truncate font-sans text-sm font-medium text-foreground" title={c.title}>
                      {c.title}
                    </span>
                    <span className="truncate font-sans text-xs tabular-nums text-muted-foreground">{detail(c, copy)}</span>
                  </span>
                  <span className="flex shrink-0 items-center gap-1 font-sans text-sm font-medium tabular-nums text-foreground">
                    {done ? (
                      <>
                        <Check aria-hidden="true" weight="bold" className="size-3.5 text-primary" /> {copy.completed}
                      </>
                    ) : soon ? (
                      <span className="rounded-md bg-primary/15 px-2 py-1 text-xs text-foreground">{copy.lessonsLeft(remainingLessons(c))}</span>
                    ) : (
                      `${Math.round(p)}%`
                    )}
                  </span>
                </span>
                <ProgressBar value={p} label={`${c.title} · ${lessonCount}`} className="h-1" />
              </span>
            </Link>
          </li>
        );
      })}
    </ul>
  );
}
