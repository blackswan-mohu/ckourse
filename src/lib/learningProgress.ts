import type { Course, CourseDetail, CourseProgress, ProgressData } from "@/types";
import { LEVELS } from "@/lib/levels";
import { byLastWatched } from "@/lib/store";

const DAY = 86_400_000;
export const WEEK_GOAL = 3;

// Activity is stored as UTC calendar dates, without individual session timestamps.
export const dateKey = (date: Date) => date.toISOString().slice(0, 10);
export const activityDate = (key: string) => new Date(`${key}T00:00:00Z`);

export function getLearningRhythm(dates: Set<string>, today: Date) {
  const midnight = activityDate(dateKey(today));
  const start = new Date(midnight.getTime() - ((midnight.getUTCDay() + 6) % 7) * DAY);
  const todayKey = dateKey(midnight);
  const studiedToday = dates.has(todayKey);
  const studiedYesterday = dates.has(dateKey(new Date(midnight.getTime() - DAY)));
  let weekDays = 0;
  for (let day = start.getTime(); day <= midnight.getTime(); day += DAY) {
    if (dates.has(dateKey(new Date(day)))) weekDays++;
  }
  // Yesterday's run is still alive until the end of today.
  let streak = 0;
  for (let day = midnight.getTime() - (studiedToday ? 0 : DAY);
    dates.has(dateKey(new Date(day))); day -= DAY) {
    streak++;
  }
  return { weekDays, streak, studiedToday, studiedYesterday };
}

export function reachableLevels(total: number, completed: number) {
  return LEVELS.filter((level) => level.threshold <= Math.max(total, completed));
}

export function pickResumeCourse(courses: Course[]) {
  const unfinished = courses.filter((course) =>
    course.totalLessons > 0 && course.completedLessons < course.totalLessons);
  return byLastWatched(unfinished)[0] ??
    unfinished.find((course) => course.completedLessons > 0) ??
    unfinished[0] ?? null;
}

export function getNextLesson(detail?: CourseDetail | null) {
  const lessons = detail?.sections.flatMap((section) => section.lessons) ?? [];
  const last = lessons.findIndex((lesson) => lesson.isLastWatched);
  return (last >= 0 ? lessons.slice(last).find((lesson) => !lesson.completed) : undefined) ??
    lessons.find((lesson) => !lesson.completed);
}

export function remainingLessons(course: CourseProgress) {
  return Math.max(0, course.totalLessons - course.completedLessons);
}

export function canFinishSoon(course: CourseProgress) {
  const remaining = remainingLessons(course);
  return course.completedLessons > 0 && remaining > 0 && remaining <= 2;
}

export function progressCoursePath(courseId: number, lessonId?: number) {
  const query = new URLSearchParams({ from: "/progress" });
  if (lessonId !== undefined) query.set("lesson", String(lessonId));
  return `/course/${courseId}?${query}`;
}

export interface Milestone {
  id: string;
  kind: "lessons" | "course" | "note" | "streak";
  value: number;
  target: number;
}

export function progressMilestones({ stats, longestStreak, courses }: ProgressData, streak: number) {
  const milestones: Milestone[] = [1, 5, 10, 25, 50, 100]
    .filter((target) => target <= stats.totalLessons)
    .map((target) => ({ id: `lessons-${target}`, kind: "lessons", value: stats.completedLessons, target }));
  if (courses.some((course) => course.totalLessons > 0)) {
    milestones.push({ id: "first-course", kind: "course", value: stats.completedCourses, target: 1 });
    milestones.push({ id: "first-note", kind: "note", value: stats.totalNotes, target: 1 });
    milestones.push({ id: "five-day-streak", kind: "streak", value: Math.max(longestStreak, streak), target: 5 });
  }
  const earned = milestones.filter((item) => item.value >= item.target);
  const upcoming = milestones
    .filter((item) => item.value < item.target)
    .sort((a, b) => b.value / b.target - a.value / a.target);
  return { earned, upcoming, next: upcoming[0] };
}
