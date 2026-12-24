import { cn } from "@/lib/utils";
import { SyncSection } from "@/components/settings/SyncSection";

interface SyncPageProps {
  className?: string;
}

export function SyncPage({ className }: SyncPageProps) {
  return (
    <div className={cn("mx-auto w-full max-w-3xl px-6 pt-12 pb-20 lg:px-10", className)}>
      <div className="flex flex-col gap-8">
        <header>
          <h1 className="font-heading text-[34px] leading-tight font-semibold text-foreground">
            跨终端同步
          </h1>
          <p className="mt-1 max-w-2xl font-sans text-[15px] text-muted-foreground">
            学习记录与字幕索引随 ckourse 仓库走 Git；视频留在各电脑本地。换机器时拉取仓库并合并即可继续。
          </p>
        </header>
        <SyncSection />
      </div>
    </div>
  );
}
