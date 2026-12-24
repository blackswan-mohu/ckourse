import { useEffect, useState } from "react";
import {
  GitBranchIcon,
  CloudArrowUpIcon,
  ArrowDownIcon,
  FloppyDiskIcon,
  ArrowsClockwiseIcon,
  TerminalWindowIcon,
} from "@phosphor-icons/react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  getAllSettings,
  setSetting,
  syncDefaultRepo,
  syncExport,
  syncImport,
  syncOpenLauncher,
} from "@/lib/store";

type Busy = "export" | "import" | "push" | "pull" | null;

/**
 * Cross-device learning sync.
 * - Export/import run locally through learning_sync.py (no network/SSH).
 * - The actual git push/pull opens the Terminal .command launcher, where the
 *   user's normal SSH agent / keychain is available. The app itself does not
 *   perform git-over-SSH.
 */
export function SyncSection() {
  const [repoPath, setRepoPath] = useState("");
  const [loaded, setLoaded] = useState(false);
  const [busy, setBusy] = useState<Busy>(null);
  const [output, setOutput] = useState("");
  const [error, setError] = useState("");

  useEffect(() => {
    (async () => {
      try {
        const settings = await getAllSettings();
        const saved = settings?.sync_repo_path;
        setRepoPath(saved || (await syncDefaultRepo().catch(() => "")));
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

  const runLocal = async (kind: "export" | "import") => {
    const path = repoPath.trim();
    if (!path || busy) return;
    setBusy(kind);
    setError("");
    setOutput("");
    try {
      await setSetting("sync_repo_path", path);
      const text = kind === "export" ? await syncExport(path) : await syncImport(path);
      setOutput(text || "完成。");
    } catch (e) {
      setError(typeof e === "string" ? e : String(e));
    } finally {
      setBusy(null);
    }
  };

  const openGit = async (action: "push" | "pull") => {
    const path = repoPath.trim();
    if (!path || busy) return;
    setBusy(action);
    setError("");
    try {
      await setSetting("sync_repo_path", path);
      await syncOpenLauncher(action, path);
      setOutput(
        action === "push"
          ? "已在「终端」打开推送脚本，按提示完成即可。"
          : "已在「终端」打开拉取脚本；完成后回到 Ckourse。",
      );
    } catch (e) {
      setError(typeof e === "string" ? e : String(e));
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="flex flex-col gap-6">
      <section className="flex flex-col gap-4 rounded-3xl border border-border bg-card p-6 shadow-card">
        <div className="flex items-center gap-2.5">
          <span className="flex size-8 items-center justify-center rounded-lg bg-secondary">
            <GitBranchIcon className="size-4 text-foreground" />
          </span>
          <div>
            <h2 className="font-heading text-[17px] font-semibold text-foreground">代码库位置</h2>
            <p className="font-sans text-xs text-muted-foreground">
              指向你 clone 的 ckourse 仓库（包含 scripts 与 learning 目录）。
            </p>
          </div>
        </div>
        <Input
          value={repoPath}
          onChange={(e) => void persistPath(e.target.value)}
          placeholder="/path/to/ckourse"
          spellCheck={false}
          className="font-mono text-xs"
        />
      </section>

      <section className="flex flex-col gap-4 rounded-3xl border border-border bg-card p-6 shadow-card">
        <div>
          <h2 className="font-heading text-[17px] font-semibold text-foreground">学习数据（本机，不联网）</h2>
          <p className="mt-1 font-sans text-xs leading-relaxed text-muted-foreground">
            进度、完成状态、收藏、笔记与活跃天数按课程课时稳定 ID 导出到
            <code className="mx-1 rounded bg-secondary px-1 py-0.5 font-mono">learning/progress.json</code>
            ；导入时智能合并（取更远观看位置、完成态取或、并集去重），不会回退进度，并自动按 ID 重绑字幕。
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Button size="sm" onClick={() => void runLocal("export")} disabled={!loaded || !repoPath.trim() || busy !== null}>
            <FloppyDiskIcon className="size-4" weight="bold" />
            {busy === "export" ? "导出中…" : "导出到仓库"}
          </Button>
          <Button
            size="sm"
            variant="outline"
            onClick={() => void runLocal("import")}
            disabled={!loaded || !repoPath.trim() || busy !== null}
          >
            <ArrowsClockwiseIcon className="size-4" weight="bold" />
            {busy === "import" ? "合并中…" : "从仓库导入并合并"}
          </Button>
        </div>
      </section>

      <section className="flex flex-col gap-4 rounded-3xl border border-border bg-card p-6 shadow-card">
        <div className="flex items-start gap-2.5">
          <span className="flex size-8 shrink-0 items-center justify-center rounded-lg bg-secondary">
            <TerminalWindowIcon className="size-4 text-foreground" />
          </span>
          <div>
            <h2 className="font-heading text-[17px] font-semibold text-foreground">用 Git 在电脑间同步</h2>
            <p className="mt-1 font-sans text-xs leading-relaxed text-muted-foreground">
              App 内不直接走 SSH；点击后会在「终端」打开仓库自带的一键脚本，使用你本机已配置的
              SSH/钥匙串完成 commit &amp; push 或 pull。另一台电脑拉取后，再点上面的「从仓库导入并合并」。
            </p>
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Button size="sm" onClick={() => void openGit("push")} disabled={!loaded || !repoPath.trim() || busy !== null}>
            <CloudArrowUpIcon className="size-4" weight="bold" />
            {busy === "push" ? "打开中…" : "推送（终端）"}
          </Button>
          <Button
            size="sm"
            variant="outline"
            onClick={() => void openGit("pull")}
            disabled={!loaded || !repoPath.trim() || busy !== null}
          >
            <ArrowDownIcon className="size-4" weight="bold" />
            {busy === "pull" ? "打开中…" : "拉取（终端）"}
          </Button>
        </div>
      </section>

      {error && (
        <pre className="max-h-64 overflow-auto whitespace-pre-wrap rounded-xl bg-destructive/10 p-3 font-mono text-[11px] leading-relaxed text-destructive">
          {error}
        </pre>
      )}
      {output && !error && (
        <pre className="max-h-64 overflow-auto whitespace-pre-wrap rounded-xl bg-secondary/60 p-3 font-mono text-[11px] leading-relaxed text-foreground">
          {output}
        </pre>
      )}
    </div>
  );
}
