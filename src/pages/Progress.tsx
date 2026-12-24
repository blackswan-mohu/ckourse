import { useState, useEffect, useMemo, useCallback, useRef, type ReactNode } from "react";
import { Link } from "react-router-dom";
import { usePageVisible } from "@/hooks/usePageVisible";
import {
  ArrowRightIcon as ArrowRight,
  ChartBarIcon as ChartBar,
  FireIcon as Fire,
  TrophyIcon as Trophy,
  ClockIcon as Clock,
  CheckCircleIcon as CheckCircle,
  PlayIcon as Play,
} from "@phosphor-icons/react";
import { cn } from "@/lib/utils";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/empty-state";
import { ProgressBar } from "@/components/ui/ProgressBar";
import type { CourseProgress, Lesson, ProgressData } from "@/types";
import { getCourseDetail, getCourses, getProgressData } from "@/lib/store";
import {
  activityDate, canFinishSoon, dateKey, getLearningRhythm, getNextLesson,
  pickResumeCourse, progressCoursePath, progressMilestones,
} from "@/lib/learningProgress";
import {
  getProgressLanguage, progressCopy, progressDuration, saveProgressLanguage,
  type ProgressCopy,
} from "@/lib/progressCopy";
import { LevelSummary } from "@/components/progress/LevelSummary";
import { ActivityHeatmap } from "@/components/progress/ActivityHeatmap";
import { TopicBars } from "@/components/progress/TopicBars";
import { CourseProgressList } from "@/components/progress/CourseProgressList";
import { LearningMilestones } from "@/components/progress/LearningMilestones";

interface FigureProps {
  icon: ReactNode;
  label: string;
  value: ReactNode;
  unit?: string;
  detail?: string;
  children?: ReactNode;
}

/** A headline number: big, sans, tabular — the number is the content, the icon is a hint. */
function Figure({ icon, label, value, unit, detail, children }: FigureProps) {
  return (
    <div className="flex min-w-0 flex-col gap-2">
      <span className="flex items-center gap-1.5 font-sans text-xs font-medium text-muted-foreground">
        {icon}
        {label}
      </span>
      <span className="flex items-baseline gap-1.5">
        <span className="font-heading text-2xl leading-none font-semibold tabular-nums text-foreground sm:text-[28px]">{value}</span>
        {unit && <span className="font-sans text-sm text-muted-foreground">{unit}</span>}
      </span>
      <span className="flex min-h-4 items-center">
        {children ?? (detail && <span className="font-sans text-xs text-muted-foreground tabular-nums">{detail}</span>)}
      </span>
    </div>
  );
}

function SectionHeading({ id, title, detail }: { id?: string; title: string; detail?: ReactNode }) {
  return (
    <div className="mb-4 flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
      <h2 id={id} className="font-heading text-xl font-semibold text-foreground">{title}</h2>
      {detail && <span className="font-sans text-xs text-muted-foreground">{detail}</span>}
    </div>
  );
}

interface ProgressView {
  data: ProgressData;
  resume: CourseProgress | undefined;
  nextLessons: Map<number, Lesson>;
}

async function loadProgress(): Promise<ProgressView> {
  const [data, courses] = await Promise.all([getProgressData(), getCourses().catch(() => [])]);
  const unfinished = data.courses.filter((course) => course.completedLessons < course.totalLessons);
  const preferred = pickResumeCourse(courses);
  const resume = unfinished.find((course) => course.id === preferred?.id) ??
    unfinished.find((course) => course.completedLessons > 0) ?? unfinished[0];
  const targets = new Set(unfinished.filter(canFinishSoon).map((course) => course.id));
  if (resume) targets.add(resume.id);
  const nextLessons = new Map<number, Lesson>();
  await Promise.all([...targets].map(async (id) => {
    const detail = await getCourseDetail(id).catch(() => null);
    const lesson = getNextLesson(detail);
    if (lesson) nextLessons.set(id, lesson);
  }));
  return { data, resume, nextLessons };
}

function ResumeLearning({ view, copy }: { view: ProgressView; copy: ProgressCopy }) {
  const { resume, nextLessons, data } = view;
  const lesson = resume ? nextLessons.get(resume.id) : undefined;
  const started = Boolean(resume && (resume.completedLessons > 0 || lesson?.isLastWatched));
  return (
    <div className="flex flex-wrap items-center gap-x-4 gap-y-3 border-b border-border px-4 py-4 sm:flex-nowrap sm:px-7">
      <span aria-hidden="true" className="grid size-9 shrink-0 place-items-center rounded-xl bg-primary/15 text-primary">
        <Play size={16} weight="fill" />
      </span>
      <div className="min-w-0 flex-1">
        <p className="text-xs font-medium text-muted-foreground">{started ? copy.nextStep : resume ? copy.start : copy.courses}</p>
        <p className="mt-0.5 truncate text-sm font-semibold text-foreground" title={lesson?.title ?? resume?.title}>
          {lesson?.title ?? resume?.title ?? (data.stats.totalLessons > 0 ? copy.allComplete : copy.chooseCourse)}
        </p>
        {lesson && resume && <p className="truncate text-xs text-muted-foreground" title={resume.title}>{resume.title}</p>}
      </div>
      <Button asChild size="sm" className="ml-auto shrink-0">
        <Link to={resume ? progressCoursePath(resume.id, lesson?.id) : "/"} data-testid="progress__ResumeLearning__link">
          {resume ? (started ? copy.continue : copy.start) : copy.browse}
          <ArrowRight aria-hidden="true" className="size-3.5" />
        </Link>
      </Button>
    </div>
  );
}

interface ProgressProps {
  className?: string;
}

export function Progress({ className }: ProgressProps) {
  const [view, setView] = useState<ProgressView | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState(false);
  const [language, setLanguage] = useState(getProgressLanguage);
  const request = useRef(0);
  const copy = progressCopy[language];

  const reload = useCallback(() => {
    const id = ++request.current;
    loadProgress()
      .then((next) => {
        if (id !== request.current) return;
        setView(next);
        setLoadError(false);
      })
      .catch(() => { if (id === request.current) setLoadError(true); })
      .finally(() => { if (id === request.current) setLoading(false); });
  }, []);

  useEffect(() => {
    reload();
    return () => { request.current++; };
  }, [reload]);

  usePageVisible("/progress", reload);

  const activityDates = useMemo(() => new Set(view?.data.activityDays.map((d) => d.date) ?? []), [view]);
  const todayKey = dateKey(new Date());
  const container = "mx-auto flex w-full max-w-[1260px] flex-col gap-8 px-4 pt-6 pb-14 sm:px-6 lg:px-8";
  const changeLanguage = () => {
    const next = language === "en" ? "zh-CN" : "en";
    setLanguage(next);
    saveProgressLanguage(next);
  };

  const header = (
    <header className="flex flex-wrap items-center justify-between gap-x-3 gap-y-2">
      <h1 className="font-heading text-2xl leading-tight font-semibold text-foreground sm:text-[30px]">{copy.title}</h1>
      <Button variant="outline" size="sm" onClick={changeLanguage} aria-label={copy.switchLabel} data-testid="progress__Progress__switchLanguage">
        <span lang={language === "en" ? "zh-CN" : "en"}>{copy.switchLanguage}</span>
      </Button>
    </header>
  );

  if (loading || loadError || !view) return (
    <div lang={language} className={cn(container, className)}>
      {header}
      {loading ? <div className="min-h-[45vh]" aria-busy="true" /> : (
        <EmptyState icon={ChartBar} size="page" title={copy.errorTitle} description={copy.errorDetail}
          action={<Button variant="outline" size="sm" data-testid="progress__Progress__retry"
            onClick={() => { setLoading(true); reload(); }}>{copy.retry}</Button>}
        />
      )}
    </div>
  );

  const { data, nextLessons } = view;
  const { stats } = data;
  const overallPct = stats.totalLessons > 0 ? Math.round((stats.completedLessons / stats.totalLessons) * 100) : 0;
  const rhythm = getLearningRhythm(activityDates, activityDate(todayKey));
  const milestones = progressMilestones(data, rhythm.streak);

  return (
    <div lang={language} className={cn(container, className)}>
      {header}
      <section aria-label={copy.overview} className="min-w-0 rounded-3xl border border-border bg-card shadow-card">
        <ResumeLearning view={view} copy={copy} />
        <LevelSummary stats={stats} copy={copy} className="px-4 py-6 sm:px-7" />
        <LearningMilestones milestones={milestones} copy={copy} />
        <div className="grid grid-cols-2 gap-x-4 gap-y-5 border-t border-border px-4 py-5 sm:px-7 xl:grid-cols-4 xl:[&>*+*]:border-l xl:[&>*+*]:border-border xl:[&>*+*]:pl-4">
          <Figure
            icon={<Fire weight="fill" className="size-3.5 text-warning" />}
            label={copy.streak}
            value={rhythm.streak}
            unit={copy.dayUnit(rhythm.streak)}
            detail={rhythm.studiedToday ? copy.streakToday : rhythm.studiedYesterday ? copy.streakYesterday : copy.streakEmpty}
          />
          <Figure
            icon={<Trophy className="size-3.5" />}
            label={copy.longest}
            value={Math.max(data.longestStreak, rhythm.streak)}
            unit={copy.dayUnit(Math.max(data.longestStreak, rhythm.streak))}
          />
          <Figure
            icon={<Clock className="size-3.5" />}
            label={copy.watchTime}
            value={progressDuration(stats.totalWatchTimeMins, copy)}
          />
          <Figure
            icon={<CheckCircle className="size-3.5" />}
            label={copy.lessonsDone}
            value={copy.countOf(stats.completedLessons, stats.totalLessons)}
          >
            <ProgressBar value={overallPct} label={copy.lessonsDone} className="h-1 w-full" />
          </Figure>
        </div>
      </section>

      <section aria-labelledby="activity-title">
        <SectionHeading id="activity-title" title={copy.activity} />
        <ActivityHeatmap activityDates={activityDates} todayKey={todayKey} weekDays={rhythm.weekDays} copy={copy} />
      </section>

      {data.courses.length > 0 && (
        <div className="grid gap-8 xl:grid-cols-[minmax(0,1fr)_300px] xl:gap-12">
          <section aria-labelledby="courses-title" className="min-w-0">
            <SectionHeading
              id="courses-title"
              title={copy.courses}
              detail={copy.courseSummary(stats.inProgressCourses, stats.completedCourses)}
            />
            <CourseProgressList courses={data.courses} nextLessons={nextLessons} copy={copy} />
          </section>

          {data.categories.length > 0 && (
            <section aria-labelledby="topics-title">
              <SectionHeading id="topics-title" title={copy.topics} />
              <TopicBars categories={data.categories} copy={copy} className="pt-2" />
            </section>
          )}
        </div>
      )}
    </div>
  );
}
