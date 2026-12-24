import { useEffect, useState } from "react";
import { GitBranchIcon, CloudArrowUpIcon, ArrowDownIcon } from "@phosphor-icons/react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { getAllSettings, setSetting, syncDefaultRepo, syncRun } from "@/lib/store";

/**
 * Git-backed cross-device learning sync.
 * The actual export/merge lives in scripts/learning_sync.py inside the checkout;
 * this panel just points at the repo and runs the wrapper.
 */
export function SyncSection() {
  const [repoPath, setRepoPath] = useState("");
  const [loaded, setLoaded] = useState(false);
  const [busy, setBusy] = useState<"push" | "pull" | null>(null);
  const [output, setOutput] = useState("");
  const [error, setError] = useState("");

  useEffect(() => {
    (async () => {
      try {
        const settings = await getAllSettings();
        const saved = settings?.sync_repo_path;
        if (saved) {
          setRepoPath(saved);
        } else {
          const detected = await syncDefaultRepo().catch(() => "");
          setRepoPath(detected);
        }
      } finally {
        setLoaded(true);
      }
    })();
  }, []);

  const persistPath = async (p: string) => {
    setRepoPath(p);
    try {
      await setSetting("sync_repo_path", p.trim());
    } catch {
      /* non-fatal */
    }
  };

  const run = async (action: "push" | "pull") => {
    const path = repoPath.trim();
    if (!path || busy) return;
    setBusy(action);
    setError("");
    setOutput("");
    try {
      await setSetting("sync_repo_path", path);
      const text = await syncRun(action, path);
      setOutput(text || "完成。");
    } catch (e) {
      setError(typeof e === "string" ? e : String(e));
    } finally {
      setBusy(null);
    }
  };

  return (
    <section className="flex flex-col gap-4 rounded-3xl border border-border bg-card p-6 shadow-card">
      <div className="flex items-center gap-2.5">
        <span className="flex size-8 items-center justify-center rounded-lg bg-secondary">
          <GitBranchIcon className="size-4 text-foreground" />
        </span>
        <div>
          <h2 className="font-heading text-[17px] font-semibold text-foreground">跨终端同步（Git）</h2>
          <p className="font-sans text-xs text-muted-foreground">
            学习进度写入仓库 learning/progress.json，随 Git 在电脑间合并；字幕由 subtitles/index.json 自动重绑。
          </p>
        </div>
      </div>

      <label className="flex flex-col gap-1.5">
        <span className="font-sans text-xs font-medium text-muted-foreground">Ckourse 代码库路径</span>
        <Input
          value={repoPath}
          onChange={(e) => persistPath(e.target.value)}
          placeholder="/path/to/ckourse"
          spellCheck={false}
          className="font-mono text-xs"
        />
      </label>

      <div className="flex flex-wrap items-center gap-2">
        <Button size="sm" onClick={() => run("push")} disabled={!loaded || !repoPath.trim() || busy !== null}>
          <CloudArrowUpIcon className="size-4" weight="bold" />
          {busy === "push" ? "推送中…" : "推送学习记录"}
        </Button>
        <Button
          size="sm"
          variant="outline"
          onClick={() => run("pull")}
          disabled={!loaded || !repoPath.trim() || busy !== null}
        >
          <ArrowDownIcon className="size-4" weight="bold" />
          {busy === "pull" ? "拉取合并中…" : "拉取并合并"}
        </Button>
        <span className="font-sans text-[11px] text-muted-foreground">
          拉取前建议先退出播放；脚本会自动备份并智能合并，不会回退进度。
        </span>
      </div>

      {error && (
        <pre className="max-h-56 overflow-auto whitespace-pre-wrap rounded-xl bg-destructive/10 p-3 font-mono text-[11px] leading-relaxed text-destructive">
          {error}
        </pre>
      )}
      {output && !error && (
        <pre className="max-h-56 overflow-auto whitespace-pre-wrap rounded-xl bg-secondary/60 p-3 font-mono text-[11px] leading-relaxed text-foreground">
          {output}
        </pre>
      )}
    </section>
  );
}
