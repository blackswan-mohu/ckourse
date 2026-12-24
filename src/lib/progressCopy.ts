import type { Milestone } from "@/lib/learningProgress";
import { formatDuration } from "@/lib/format";

export type ProgressLanguage = "en" | "zh-CN";
const LANG_KEY = "ckourse.progress.language";

export function getProgressLanguage(): ProgressLanguage {
  const saved = localStorage.getItem(LANG_KEY);
  if (saved === "en" || saved === "zh-CN") return saved;
  return /^zh\b/i.test(navigator.language) ? "zh-CN" : "en";
}

export function saveProgressLanguage(language: ProgressLanguage) {
  localStorage.setItem(LANG_KEY, language);
}

const en = {
  locale: "en",
  title: "Progress",
  switchLanguage: "简体中文",
  switchLabel: "Switch progress to Simplified Chinese",
  errorTitle: "Progress didn't load",
  errorDetail: "Your records are still there. Try loading them again.",
  retry: "Try again",
  overview: "Learning overview",
  nextStep: "Up next",
  continue: "Keep learning",
  start: "Start learning",
  browse: "Browse courses",
  chooseCourse: "Pick a course to start learning.",
  allComplete: "You’ve finished every course in your library.",
  level: "Level",
  journey: "Level journey",
  levelNames: ["Beginner", "Novice", "Explorer", "Achiever", "Proficient", "Expert", "Specialist", "Master"],
  levelStart: "Start",
  levelAtMax: "You’ve reached the top level.",
  levelAtLibraryMax: "Highest level in your current library",
  toLevel: (remaining: number, name: string) => `${remaining} ${remaining === 1 ? "lesson" : "lessons"} to ${name}`,
  lessonCount: (n: number) => `${n} ${n === 1 ? "lesson" : "lessons"}`,
  streak: "Current streak",
  streakToday: "Learned today",
  streakYesterday: "Today is still open",
  streakEmpty: "A new run starts here",
  longest: "Best streak",
  watchTime: "Completed lesson time",
  lessonsDone: "Lessons completed",
  countOf: (done: number, total: number) => `${done} of ${total}`,
  dayUnit: (n: number): string => n === 1 ? "day" : "days",
  activity: "Activity",
  weekGoal: "This week",
  weekRemaining: (n: number) => `${n} more ${n === 1 ? "day" : "days"} to go`,
  weekReached: "Weekly goal reached",
  weekProgress: (done: number, total: number) => `${done} of ${total} learning days this week`,
  activityLabel: (total: number, month: number) => `${total} learning days; ${month} this month`,
  daysLearned: (n: number): string => n === 1 ? "day learned" : "days learned",
  thisMonth: "this month",
  lastSession: "last session",
  today: "Today",
  yesterday: "Yesterday",
  daysAgo: (n: number) => `${n} days ago`,
  noActivity: "Not yet",
  noLessons: "No activity",
  learned: "Learned",
  dayLabels: ["Mon", "", "Wed", "", "Fri", "", ""],
  courses: "Courses",
  courseSummary: (active: number, complete: number) => `${active} in progress · ${complete} completed`,
  courseLessonCount: (done: number, total: number) => `${done} of ${total} lessons`,
  timeLeft: (time: string) => `${time} left`,
  lessonsLeft: (n: number) => `${n} ${n === 1 ? "lesson" : "lessons"} left`,
  completed: "Completed",
  topics: "Topics",
  topicCourseCount: (n: number) => `${n} ${n === 1 ? "course" : "courses"}`,
  categories: { frontend: "Frontend", backend: "Backend", devops: "DevOps", database: "Database", design: "Design", other: "Other" } as Record<string, string>,
  closestMilestone: "Next milestone",
  milestones: "Milestones",
  milestonesDone: "All milestones reached",
  unlocked: "Unlocked",
  firstCourse: "First course finished",
  firstNote: "First lesson note",
  fiveDayStreak: "Five days in a row",
  lessonAward: (n: number) => n === 1 ? "First lesson finished" : `${n} lessons finished`,
  oneMoreCourse: "Finish your first course",
  oneMoreNote: "Save your first note in the player",
};

const zh: typeof en = {
  locale: "zh-CN",
  title: "学习进度",
  switchLanguage: "English",
  switchLabel: "将进度页切换为英文",
  errorTitle: "进度暂时没加载出来",
  errorDetail: "学习记录还在，重新加载即可。",
  retry: "重新加载",
  overview: "学习概览",
  nextStep: "接着学",
  continue: "继续学习",
  start: "开始学习",
  browse: "查看课程",
  chooseCourse: "选一门课，开始学习。",
  allComplete: "课程库里的课都学完了。",
  level: "等级",
  journey: "等级路线",
  levelNames: ["入门", "初学", "探索者", "进阶者", "熟练者", "行家", "专家", "大师"],
  levelStart: "起点",
  levelAtMax: "已达到最高等级",
  levelAtLibraryMax: "已达到当前课程库的最高等级",
  toLevel: (remaining, name) => `再学 ${remaining} 节，升为「${name}」`,
  lessonCount: (n) => `${n} 节课`,
  streak: "连续学习",
  streakToday: "今天已学习",
  streakYesterday: "昨天学过 · 今天待续",
  streakEmpty: "从今天开始",
  longest: "最长连学",
  watchTime: "完课时长",
  lessonsDone: "已完成课时",
  countOf: (done, total) => `${done}/${total}`,
  dayUnit: () => "天",
  activity: "学习记录",
  weekGoal: "本周目标",
  weekRemaining: (n) => `再学 ${n} 天`,
  weekReached: "本周已达成",
  weekProgress: (done, total) => `本周已学 ${done} 天，目标 ${total} 天`,
  activityLabel: (total, month) => `累计学习 ${total} 天，本月 ${month} 天`,
  daysLearned: () => "累计天数",
  thisMonth: "本月天数",
  lastSession: "最近学习",
  today: "今天",
  yesterday: "昨天",
  daysAgo: (n) => `${n} 天前`,
  noActivity: "还未开始",
  noLessons: "未学习",
  learned: "已学习",
  dayLabels: ["周一", "", "周三", "", "周五", "", ""],
  courses: "课程进度",
  courseSummary: (active, complete) => `${active} 门在学 · ${complete} 门已学完`,
  courseLessonCount: (done, total) => `已学 ${done}/${total} 节`,
  timeLeft: (time) => `剩余 ${time}`,
  lessonsLeft: (n) => `还差 ${n} 节`,
  completed: "已学完",
  topics: "主题进度",
  topicCourseCount: (n) => `${n} 门课`,
  categories: { frontend: "前端", backend: "后端", devops: "开发运维", database: "数据库", design: "设计", other: "其他" },
  closestMilestone: "最近里程碑",
  milestones: "里程碑",
  milestonesDone: "所有里程碑均已达成",
  unlocked: "已点亮",
  firstCourse: "首门完课",
  firstNote: "第一篇笔记",
  fiveDayStreak: "连续学习五天",
  lessonAward: (n) => n === 1 ? "完成第一节课" : `完成 ${n} 节课`,
  oneMoreCourse: "学完第一门课",
  oneMoreNote: "在课时里记下第一篇笔记",
};

export type ProgressCopy = typeof en;
export const progressCopy = { en, "zh-CN": zh };

export function progressDuration(minutes: number, copy: ProgressCopy) {
  if (copy.locale === "en") return formatDuration(minutes);
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  return hours > 0 ? `${hours} 小时${rest > 0 ? ` ${rest} 分钟` : ""}` : `${rest} 分钟`;
}

export function milestoneName(milestone: Milestone, copy: ProgressCopy) {
  switch (milestone.kind) {
    case "lessons": return copy.lessonAward(milestone.target);
    case "course": return copy.firstCourse;
    case "note": return copy.firstNote;
    case "streak": return copy.fiveDayStreak;
  }
}

export function milestoneHint(milestone: Milestone, copy: ProgressCopy) {
  const left = milestone.target - milestone.value;
  if (milestone.kind === "lessons") return copy.lessonsLeft(left);
  if (milestone.kind === "course") return copy.oneMoreCourse;
  if (milestone.kind === "note") return copy.oneMoreNote;
  return copy.countOf(milestone.value, milestone.target) + " " + copy.dayUnit(milestone.target);
}
