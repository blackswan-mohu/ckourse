import { useEffect, useRef, useState } from "react";
import { ArrowDownIcon, CloudArrowUpIcon } from "@phosphor-icons/react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { getAllSettings, setSetting, syncDefaultRepo, syncExport, syncImport, syncRun } from "@/lib/store";

type Action = "push" | "pull" | "export" | "import";
const runningText: Record<Action, string> = {
  push: "正在核对远端并上传学习进度…", pull: "正在拉取进度、备份并合并到本机…",
  export: "正在导出本地文件…", import: "正在从本地文件合并…",
};
export function SyncSection() {
  const [repo, setRepo] = useState("");
  const [busy, setBusy] = useState<Action | null>(null);
  const [output, setOutput] = useState("");
  const [error, setError] = useState("");
  const locked = useRef(false);
  useEffect(() => {
    let live = true;
    (async () => {
      try { const s = await getAllSettings(); const p = s?.sync_repo_path || await syncDefaultRepo(); if (live) setRepo(p); }
      catch (e) { if (live) setError(`无法读取仓库位置：${String(e)}`); }
    })();
    return () => { live = false; };
  }, []);
  async function run(action: Action) {
    const path = repo.trim(); if (locked.current || !path) return;
    locked.current = true; setBusy(action); setError(""); setOutput("");
    try {
      await setSetting("sync_repo_path", path);
      const result = action === "push" || action === "pull" ? await syncRun(action, path)
        : action === "export" ? await syncExport(path) : await syncImport(path);
      if (!result.trim()) throw new Error("没有收到同步结果，请核对后再试。");
      setOutput(result);
      if (action === 'pull' || action === 'import') window.dispatchEvent(new Event('ckourse:progress-imported'));
    } catch (e) { setError(String(e)); }
    finally { setBusy(null); locked.current = false; }
  }
  const disabled = !!busy || !repo.trim();
  return <div className="flex flex-col gap-5">
    <section className="flex flex-col gap-4 rounded-3xl border border-border bg-card p-6 shadow-card" aria-busy={!!busy}>
      <div><h2 className="font-heading text-lg font-semibold">GitHub 学习进度</h2>
        <p className="mt-1 text-sm text-muted-foreground">学完后上传；换到这台电脑时，拉取并合并，再继续看课。不用退出播放器。</p></div>
      <div className="flex flex-wrap gap-2">
        <Button disabled={disabled} onClick={() => void run("push")}><CloudArrowUpIcon className="size-4" />上传到 GitHub</Button>
        <Button variant="outline" disabled={disabled} onClick={() => void run("pull")}><ArrowDownIcon className="size-4" />从 GitHub 拉取并合并</Button>
      </div>
      <p className="text-xs text-muted-foreground">只同步学习进度包，包含播放位置、完成状态、收藏、笔记和活跃天数；不上传视频、数据库或代码。两端都看过时保留更远的播放位置。</p>
      {(busy || output) && <p role="status" className="whitespace-pre-wrap rounded-xl bg-secondary/60 p-3 text-sm">{busy ? runningText[busy] : output}</p>}
      {error && <p role="alert" className="whitespace-pre-wrap rounded-xl bg-destructive/10 p-3 text-sm text-destructive">同步未完成：{error}</p>}
    </section>
    <section className="rounded-3xl border border-border bg-card p-6">
      <label htmlFor="progress-repo" className="text-sm font-semibold">本机仓库位置</label>
      <Input id="progress-repo" className="mt-2 font-mono text-xs" value={repo} disabled={!!busy} spellCheck={false} onChange={e => setRepo(e.target.value)} />
    </section>
    <details className="rounded-2xl border border-border p-4"><summary className="cursor-pointer text-sm">高级：仅操作本地进度文件，不联网</summary>
      <p className="my-3 text-xs text-muted-foreground">日常换电脑请使用上面的 GitHub 按钮，无需先在这里导出。</p>
      <div className="flex flex-wrap gap-2"><Button size="sm" variant="outline" disabled={disabled} onClick={() => void run("export")}>导出到本地仓库</Button>
      <Button size="sm" variant="outline" disabled={disabled} onClick={() => void run("import")}>从本地仓库导入</Button></div>
    </details>
  </div>;
}
