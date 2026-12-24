import { useEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { cn } from "@/lib/utils";
import { activityDate, dateKey, WEEK_GOAL } from "@/lib/learningProgress";
import type { ProgressCopy } from "@/lib/progressCopy";

const CELL = 13;
const GAP = 3;
const LABEL_WIDTH = 32;
const MIN_WEEKS = 1;
const MAX_WEEKS = 104;

// activity_log dates are UTC (the backend stamps them from the system clock), so
// the grid works in UTC days too: every Date here is a UTC midnight.
function relativeDay(date: Date, today: Date, copy: ProgressCopy): string {
  const days = Math.round((today.getTime() - date.getTime()) / 86_400_000);
  if (days === 0) return copy.today;
  if (days === 1) return copy.yesterday;
  if (days < 7) return copy.daysAgo(days);
  return date.toLocaleDateString(copy.locale, { month: "short", day: "numeric", timeZone: "UTC" });
}

/** As many whole weeks as fit the width: the grid always fills its card at a constant cell size. */
function useWeeksThatFit() {
  const ref = useRef<HTMLDivElement>(null);
  const [weeks, setWeeks] = useState(53);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const observer = new ResizeObserver(([entry]) => {
      const fit = Math.floor((entry.contentRect.width - LABEL_WIDTH + GAP) / (CELL + GAP));
      setWeeks(Math.min(MAX_WEEKS, Math.max(MIN_WEEKS, fit)));
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, []);
  return [ref, weeks] as const;
}

function Fact({ value, label }: { value: ReactNode; label: string }) {
  return (
    <span className="flex items-baseline gap-1.5">
      <span className="font-heading text-xl leading-none font-semibold tabular-nums text-foreground">{value}</span>
      <span className="font-sans text-xs text-muted-foreground">{label}</span>
    </span>
  );
}

/**
 * Learning days, as far back as the card is wide. One hue, two states: active
 * days in lime (your effort), the rest a quiet track. Weeks run left→right, days
 * top→bottom, with month labels at the first week of each month.
 */
export function ActivityHeatmap({ activityDates, todayKey, weekDays, copy }: {
  activityDates: Set<string>; todayKey: string; weekDays: number; copy: ProgressCopy;
}) {
  const [gridRef, weekCount] = useWeeksThatFit();

  const { weeks, months, monthCount, lastActive, total, today } = useMemo(() => {
    const today = activityDate(todayKey);
    const start = new Date(today);
    start.setUTCDate(start.getUTCDate() - ((today.getUTCDay() + 6) % 7) - (weekCount - 1) * 7);
    const monthLabel = new Intl.DateTimeFormat(copy.locale, { month: "short", timeZone: "UTC" });
    const dayLabel = new Intl.DateTimeFormat(copy.locale, { weekday: "short", month: "short", day: "numeric", timeZone: "UTC" });

    const weeks: { key: string; active: boolean; future: boolean; label: string }[][] = [];
    const months: { col: number; label: string }[] = [];
    for (let w = 0; w < weekCount; w++) {
      const col: (typeof weeks)[number] = [];
      for (let d = 0; d < 7; d++) {
        const date = new Date(start);
        date.setUTCDate(start.getUTCDate() + w * 7 + d);
        const key = dateKey(date);
        const future = date > today;
        const active = !future && activityDates.has(key);
        if (date.getUTCDate() === 1 || (w === 0 && d === 0)) {
          const label = monthLabel.format(date);
          // A month that starts mid-way through the first column replaces the partial one
          const existing = months.find((m) => m.col === w);
          if (existing) existing.label = label;
          else months.push({ col: w, label });
        }
        col.push({
          key,
          active,
          future,
          label: dayLabel.format(date),
        });
      }
      weeks.push(col);
    }
    // Drop a first-column label that would collide with the next month's
    if (months.length > 1 && months[1].col - months[0].col < 3) months.shift();

    const sorted = [...activityDates].filter((key) => key <= todayKey).sort();
    const monthCount = sorted.filter((key) => key.startsWith(todayKey.slice(0, 7))).length;
    const last = sorted[sorted.length - 1];
    return { weeks, months, monthCount, lastActive: last ? activityDate(last) : null, total: sorted.length, today };
  }, [activityDates, copy.locale, todayKey, weekCount]);
  const remaining = Math.max(0, WEEK_GOAL - weekDays);

  return (
    <div className="flex min-w-0 flex-col gap-4 rounded-2xl border border-border bg-card px-4 py-5 shadow-card sm:px-6">
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2 border-b border-border pb-4">
        <span className="text-sm font-semibold text-foreground">{copy.weekGoal}</span>
        <span role="progressbar" aria-label={copy.weekGoal} aria-valuemin={0} aria-valuemax={WEEK_GOAL}
          aria-valuenow={Math.min(weekDays, WEEK_GOAL)} aria-valuetext={copy.weekProgress(weekDays, WEEK_GOAL)}
          className="flex gap-1.5">
          {Array.from({ length: WEEK_GOAL }, (_, i) => (
            <span key={i} className={cn("h-2 w-6 rounded-full sm:w-8", i < weekDays ? "bg-primary" : "bg-accent")} />
          ))}
        </span>
        <span className={cn("text-xs", remaining ? "text-muted-foreground" : "font-medium text-foreground")}>
          {remaining ? copy.weekRemaining(remaining) : copy.weekReached}
        </span>
      </div>
      <div className="flex flex-wrap items-center gap-x-5 gap-y-3 sm:gap-x-7">
        <Fact value={total} label={copy.daysLearned(total)} />
        <Fact value={monthCount} label={copy.thisMonth} />
        <Fact value={lastActive ? relativeDay(lastActive, today, copy) : copy.noActivity} label={copy.lastSession} />
        <span className="ml-auto flex items-center gap-1.5 font-sans text-xs text-muted-foreground">
          <span className="size-2.5 rounded-[3px] bg-accent" /> {copy.noLessons}
          <span className="ml-2 size-2.5 rounded-[3px] bg-primary" /> {copy.learned}
        </span>
      </div>

      <div ref={gridRef} className="overflow-hidden">
        <div
          role="img"
          aria-label={copy.activityLabel(total, monthCount)}
          className="grid w-fit gap-(--gap)"
          style={
            {
              "--cell": `${CELL}px`,
              "--gap": `${GAP}px`,
              gridTemplateColumns: `${LABEL_WIDTH - GAP}px repeat(${weekCount}, var(--cell))`,
              gridTemplateRows: "auto repeat(7, var(--cell))",
            } as CSSProperties
          }
        >
          {months.map((m) => (
            <span
              key={m.col}
              className="mb-1 font-sans text-[11px] whitespace-nowrap text-muted-foreground"
              style={{ gridRow: 1, gridColumn: m.col + 2 }}
            >
              {m.label}
            </span>
          ))}

          {copy.dayLabels.map((l, i) => (
            <span
              key={i}
              className="flex items-center font-sans text-[10px] leading-none text-muted-foreground"
              style={{ gridRow: i + 2, gridColumn: 1 }}
            >
              {l}
            </span>
          ))}

          {weeks.map((week, wi) =>
            week.map((day, di) => (
              <span
                key={day.key}
                title={day.future ? undefined : `${day.label}${day.active ? ` · ${copy.learned}` : ""}`}
                className={cn("rounded-[3px]", day.future ? "bg-transparent" : day.active ? "bg-primary" : "bg-accent")}
                style={{ gridRow: di + 2, gridColumn: wi + 2 }}
              />
            )),
          )}
        </div>
      </div>
    </div>
  );
}
