import { act, cleanup, fireEvent, render, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { SyncSection } from './SyncSection';
const backend = vi.hoisted(() => ({ getAllSettings:vi.fn(),setSetting:vi.fn(),syncDefaultRepo:vi.fn(),syncExport:vi.fn(),syncImport:vi.fn(),syncRun:vi.fn() }));
vi.mock('@/lib/store',()=>backend);
afterEach(cleanup);
beforeEach(()=>{vi.resetAllMocks();backend.getAllSettings.mockResolvedValue({sync_repo_path:'D:/test/ckourse'});backend.setSetting.mockResolvedValue(undefined);});
it('push uses direct Git, disables duplicate actions and waits for the verified receipt',async()=>{
 let finish!:(s:string)=>void; backend.syncRun.mockImplementation(()=>new Promise<string>(r=>{finish=r})); const page=render(<SyncSection/>);
 const up=page.getByRole('button',{name:'上传到 GitHub'}) as HTMLButtonElement; await waitFor(()=>expect(up.disabled).toBe(false));fireEvent.click(up);fireEvent.click(up);
 await waitFor(()=>expect(backend.syncRun).toHaveBeenCalledWith('push','D:/test/ckourse'));expect(backend.syncRun).toHaveBeenCalledTimes(1);
 expect((page.getByRole('button',{name:'从 GitHub 拉取并合并'}) as HTMLButtonElement).disabled).toBe(true);
 const receipt='已上传到 GitHub 并回读核对';expect(page.queryByText(receipt)).toBeNull();await act(async()=>finish(receipt)); expect(page.getByRole('status').textContent).toBe(receipt);
});
it('pull stays inside the app, refreshes on completion, and never reports success on failure',async()=>{
 const listener=vi.fn();window.addEventListener('ckourse:progress-imported',listener);
 try{backend.syncRun.mockRejectedValueOnce('SSH 无法连接').mockResolvedValueOnce('已合并到本机');const page=render(<SyncSection/>);const pull=page.getByRole('button',{name:'从 GitHub 拉取并合并'}) as HTMLButtonElement;
 await waitFor(()=>expect(pull.disabled).toBe(false));fireEvent.click(pull);expect((await page.findByRole('alert')).textContent).toContain('SSH 无法连接');expect(listener).not.toHaveBeenCalled();fireEvent.click(pull); await page.findByText('已合并到本机');expect(listener).toHaveBeenCalledOnce();expect(backend.syncRun).toHaveBeenCalledWith('pull','D:/test/ckourse');expect(backend.syncImport).not.toHaveBeenCalled();}finally{window.removeEventListener('ckourse:progress-imported',listener)}
});
