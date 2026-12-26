import { createRef } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, waitFor } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { VideoPlayer } from "./VideoPlayer";
import type { Lesson, Subtitle, VideoPlayerHandle } from "@/types";
import { getSubtitleVtt } from "@/lib/store";
const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke, convertFileSrc: (path: string, scheme: string) => `${scheme}://localhost/${encodeURIComponent(path)}` }));
vi.mock("@/lib/posthog", () => ({ reportError: vi.fn() }));
vi.mock("@/lib/store", () => ({ getSubtitleVtt: vi.fn() }));
vi.mock("@/lib/drive", () => ({ driveAuthStatus: vi.fn(), driveConnect: vi.fn(), driveCredentialsStatus: vi.fn() }));
const lesson = (id: number): Lesson => ({ id, title: "TS", videoPath: `/Users/test/Desktop/Cours été #1/lesson ${id}.TS`, duration: 4, completed: false, isLastWatched: false, lastPosition: 2.25, favorited: true });
function deferred() {
  let resolve!: (value: string) => void;
  let reject!: (reason: string) => void;
  const promise = new Promise<string>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}
afterEach(cleanup);
beforeEach(() => { invoke.mockReset(); vi.spyOn(HTMLMediaElement.prototype, "play").mockResolvedValue(); });
describe("local TS preparation", () => {
  it("waits for the cache then restores position and retains timestamp controls", async () => {
    const pending = deferred(); invoke.mockReturnValue(pending.promise);
    const onTimeUpdate = vi.fn(); const ref = createRef<VideoPlayerHandle>();
    const view = render(<MemoryRouter><VideoPlayer ref={ref} lesson={lesson(1)} subtitles={[]} hasNext={false} initialTime={2.25} autoPlay onTimeUpdate={onTimeUpdate} /></MemoryRouter>);
    const video = view.container.querySelector("video")!;
    expect(video.getAttribute("src")).toBeNull();
    expect(invoke).toHaveBeenCalledWith("prepare_local_video", { path: lesson(1).videoPath, requestId: expect.any(String) });
    await act(async () => pending.resolve("/cache/compatible.mp4"));
    expect(video.src).toContain("compatible.mp4");
    Object.defineProperty(video, "duration", { configurable: true, value: 4 });
    fireEvent.loadedMetadata(video);
    expect(video.currentTime).toBe(2.25);
    expect(video.play).toHaveBeenCalled();
    Object.defineProperty(video, "readyState", { configurable: true, value: 1 });
    act(() => ref.current!.seekTo(3));
    expect(video.currentTime).toBe(3);
    expect(onTimeUpdate).toHaveBeenCalledWith(3);
  });
  it("keeps a timestamp clicked while the video is being prepared", async () => {
    const pending = deferred(); invoke.mockReturnValue(pending.promise);
    const ref = createRef<VideoPlayerHandle>();
    const view = render(<MemoryRouter><VideoPlayer ref={ref} lesson={lesson(1)} subtitles={[]} hasNext={false} initialTime={1} /></MemoryRouter>);
    act(() => ref.current!.seekTo(3));
    await act(async () => pending.resolve("/cache/ready.mp4"));
    const video = view.container.querySelector("video")!;
    Object.defineProperty(video, "duration", { configurable: true, value: 4 });
    fireEvent.loadedMetadata(video);
    expect(video.currentTime).toBe(3);
  });
  it("keeps ordinary MP4 playback on its existing path", () => {
    const mp4 = { ...lesson(1), videoPath: "/Users/test/Desktop/lesson.mp4" };
    const view = render(<MemoryRouter><VideoPlayer lesson={mp4} subtitles={[]} hasNext={false} initialTime={2.25} /></MemoryRouter>);
    expect(invoke).not.toHaveBeenCalled();
    const video = view.container.querySelector("video")!;
    expect(video.src).toContain("lesson.mp4");
    Object.defineProperty(video, "duration", { configurable: true, value: 4 });
    fireEvent.loadedMetadata(video);
    expect(video.currentTime).toBe(2.25);
  });
  it("ignores a stale preparation after changing lessons", async () => {
    const first = deferred(), second = deferred();
    const queue = [first.promise, second.promise];
    invoke.mockImplementation((command: string) => command === "prepare_local_video" ? queue.shift() : Promise.resolve());
    const player = (id: number) => <MemoryRouter><VideoPlayer lesson={lesson(id)} subtitles={[]} hasNext={false} /></MemoryRouter>;
    const view = render(player(1)); view.rerender(player(2));
    const firstRequest = invoke.mock.calls[0][1].requestId;
    expect(invoke).toHaveBeenCalledWith("cancel_local_video_preparation", { requestId: firstRequest });
    await act(async () => first.resolve("/cache/first.mp4"));
    expect(view.container.querySelector("video")!.getAttribute("src")).toBeNull();
    await act(async () => second.resolve("/cache/second.mp4"));
    expect(view.container.querySelector("video")!.src).toContain("second.mp4");
  });
  it("allows preparation to be retried after an error", async () => {
    invoke.mockRejectedValueOnce("Not enough free disk space").mockResolvedValueOnce("/cache/retried.mp4");
    const view = render(<MemoryRouter><VideoPlayer lesson={lesson(1)} subtitles={[]} hasNext={false} /></MemoryRouter>);
    await waitFor(() => expect(view.getByText("Not enough free disk space")).toBeTruthy());
    fireEvent.click(view.getByText("Try again"));
    await waitFor(() => expect(view.container.querySelector("video")!.src).toContain("retried.mp4"));
    expect(invoke).toHaveBeenCalledTimes(2);
  });
});

it("hides the paused play overlay with the controls and reveals both on mouse movement", () => {
  vi.useFakeTimers();
  try {
    const view = render(<MemoryRouter><VideoPlayer lesson={{ ...lesson(1), videoPath: "/lesson.mp4" }} subtitles={[]} hasNext={false} /></MemoryRouter>);
    const video = view.container.querySelector("video")!;
    Object.defineProperty(video, "duration", { value: 10 });
    fireEvent.durationChange(video);
    fireEvent.play(video);
    fireEvent.pause(video);
    const overlay = view.getByTestId("course-detail__VideoPlayer__playOverlayBtn");
    const controls = view.getByTestId("course-detail__VideoPlayer__controls");
    const player = view.getByRole("region", { name: "Video player" });
    const hidden = () => [overlay, controls].map(el => el.hasAttribute("inert"));
    expect(hidden()).toEqual([false, false]);
    act(() => vi.advanceTimersByTime(1500));
    expect(hidden()).toEqual([true, true]);
    fireEvent.mouseMove(player);
    expect(hidden()).toEqual([false, false]);
    fireEvent.mouseLeave(player);
    act(() => vi.advanceTimersByTime(300));
    expect(hidden()).toEqual([true, true]);
  } finally {
    vi.useRealTimers();
  }
});

describe("subtitle button", () => {
  const singleSub: Subtitle[] = [
    { id: 1, lessonId: 1, path: "/tmp/lesson.srt", language: "中文（本地生成）" },
  ];
  const mp4Lesson: Lesson = { ...lesson(1), videoPath: "/Users/test/Desktop/lesson.mp4" };

  beforeEach(() => {
    vi.mocked(getSubtitleVtt).mockResolvedValue(
      "WEBVTT\n\n00:00:00.000 --> 00:00:05.000\n字幕内容\n",
    );
  });

  it("toggles the lesson subtitle in one click without opening a track list", async () => {
    const view = render(
      <MemoryRouter>
        <VideoPlayer lesson={mp4Lesson} subtitles={singleSub} hasNext={false} />
      </MemoryRouter>,
    );
    const toggle = view.getByTestId("course-detail__VideoPlayer__subtitleMenuBtn");

    expect(toggle.getAttribute("aria-pressed")).toBe("false");
    expect(view.queryByTestId("course-detail__VideoPlayer__subtitleMenu")).toBeNull();

    fireEvent.click(toggle);

    expect(toggle.getAttribute("aria-pressed")).toBe("true");
    await waitFor(() =>
      expect(view.getByTestId("course-detail__VideoPlayer__subtitle").textContent).toContain("字幕内容"),
    );
    // No "choose a track" step: the single track is applied directly.
    expect(view.queryByTestId("course-detail__VideoPlayer__subtitlesOffBtn")).toBeNull();
    expect(view.queryByText("中文（本地生成）")).toBeNull();

    fireEvent.click(toggle);
    expect(toggle.getAttribute("aria-pressed")).toBe("false");
    await waitFor(() =>
      expect(view.queryByTestId("course-detail__VideoPlayer__subtitle")).toBeNull(),
    );
  });

  it("opens the style settings from the gear button", () => {
    const view = render(
      <MemoryRouter>
        <VideoPlayer lesson={mp4Lesson} subtitles={singleSub} hasNext={false} />
      </MemoryRouter>,
    );
    fireEvent.click(view.getByTestId("course-detail__VideoPlayer__subtitleStyleBtn"));
    expect(view.getByTestId("course-detail__VideoPlayer__subtitleMenu")).toBeTruthy();
    expect(
      view.getByTestId("course-detail__VideoPlayer__subtitleSizeOption__14"),
    ).toBeTruthy();
  });
});
