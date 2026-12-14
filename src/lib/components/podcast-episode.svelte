<script lang="ts">
  import { Check, Copy, FileText, Sparkles, Trash2 } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import type { PodcastItem } from "#lib/types.js";

  let {
    episode,
    loading,
    onExtract,
    onDelete,
  }: {
    episode: PodcastItem;
    loading: boolean;
    onExtract: () => void;
    onDelete: (episode: PodcastItem) => void;
  } = $props();
  let playbackFailed = $state(false);
  let copied = $state(false);
  let audioEl = $state<HTMLAudioElement>();

  const hasTranscript = $derived(Boolean(episode.transcript?.length));
  const author = $derived(episode.author ?? episode.show.author);
  const cover = $derived(episode.cover_url ?? episode.show.cover_url);
  const transcriptWordCount = $derived(
    episode.transcript?.reduce((sum, seg) => sum + seg.text.length, 0) ?? 0,
  );

  function formatTimestamp(secs: number): string {
    const total = Math.max(0, Math.floor(secs));
    const hours = Math.floor(total / 3600);
    const minutes = Math.floor((total % 3600) / 60);
    const seconds = total % 60;
    const mm = String(minutes).padStart(2, "0");
    const ss = String(seconds).padStart(2, "0");
    return hours > 0 ? `${hours}:${mm}:${ss}` : `${mm}:${ss}`;
  }

  function seekTo(secs: number) {
    if (!audioEl || !episode.audio_url) return;
    audioEl.currentTime = secs;
    void audioEl.play().catch(() => {});
  }

  async function copyTranscript() {
    if (!episode.transcript?.length) return;
    const text = episode.transcript
      .map((seg) => `${formatTimestamp(seg.start_secs)} ${seg.text}`)
      .join("\n\n");
    try {
      await navigator.clipboard.writeText(text);
      copied = true;
      setTimeout(() => {
        copied = false;
      }, 2000);
    } catch {
      copied = false;
    }
  }
</script>

<div
  class={[
    "min-h-0 flex-1",
    hasTranscript
      ? "grid grid-cols-1 overflow-y-auto lg:grid-cols-[minmax(0,1fr)_minmax(0,1.25fr)] lg:overflow-hidden"
      : "flex flex-col overflow-hidden",
  ]}
>
  <section
    aria-labelledby="episode-title"
    class={[
      "min-w-0",
      hasTranscript
        ? "lg:min-h-0 lg:overflow-y-auto lg:overscroll-contain"
        : "min-h-0 flex-1 overflow-auto overscroll-contain",
    ]}
  >
    <div
      class={[
        "mx-auto flex flex-col gap-6 px-5 pt-7 pb-12 sm:px-8 sm:pt-9",
        hasTranscript ? "max-w-2xl" : "max-w-3xl sm:px-10 sm:pt-10",
      ]}
    >
      <header class="flex flex-col gap-3">
        <div class="flex flex-wrap items-start justify-between gap-3">
          {#if cover}
            <img src={cover} alt="" class="size-12 shrink-0 rounded-md object-cover sm:size-14" />
          {/if}
          <div class="min-w-0 flex-1">
            <h2 id="episode-title" class="text-2xl font-semibold tracking-tight wrap-anywhere sm:text-3xl">{episode.title}</h2>
            <p class="mt-2 text-sm wrap-anywhere text-muted-foreground">
              {episode.show.title}{author && author !== episode.show.title ? ` · ${author}` : ""}
            </p>
          </div>
          <div class="flex items-center gap-1">
            {#if !episode.analysis}
              <Button variant="outline" size="sm" disabled={loading} onclick={onExtract}>
                <Sparkles data-icon="inline-start" aria-hidden="true" />
                提取要点
              </Button>
            {/if}
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label="删除单集"
              title="删除单集"
              disabled={loading}
              onclick={() => onDelete(episode)}
            >
              <Trash2 aria-hidden="true" />
            </Button>
          </div>
        </div>
      </header>

      {#if episode.audio_url}
        <div class="flex flex-col gap-2">
          <audio
            bind:this={audioEl}
            src={episode.audio_url}
            controls
            preload="metadata"
            aria-label="播放本集播客"
            class="w-full"
            onerror={() => (playbackFailed = true)}
            onloadedmetadata={() => (playbackFailed = false)}
          ></audio>
          {#if playbackFailed}
            <p role="alert" class="text-sm text-destructive">无法播放音频，请检查网络连接。</p>
          {/if}
        </div>
      {:else if !loading}
        <p class="text-sm text-muted-foreground">音频暂不可播放。可从左侧重新打开这期播客。</p>
      {/if}

      {#if episode.analysis?.summary}
        <section aria-labelledby="episode-summary-title" class="flex flex-col gap-3 border-t pt-6">
          <h3 id="episode-summary-title" class="text-lg font-semibold">摘要</h3>
          <p class="wrap-anywhere whitespace-pre-line text-base/7">{episode.analysis.summary}</p>
        </section>
      {/if}

      {#if episode.analysis?.points.length}
        <aside
          aria-labelledby="episode-points-title"
          class="rounded-xl border bg-muted/40 px-4 py-4 sm:px-5"
        >
          <h3 id="episode-points-title" class="mb-2.5 flex items-center gap-2 text-sm font-semibold">
            <Sparkles size={15} class="text-muted-foreground" aria-hidden="true" />
            核心要点
          </h3>
          <ul class="flex list-disc flex-col gap-2 ps-5 text-sm leading-relaxed wrap-anywhere marker:text-muted-foreground">
            {#each episode.analysis.points as point, index (`${index}:${point}`)}
              <li>{point}</li>
            {/each}
          </ul>
        </aside>
      {/if}

      {#if episode.description}
        <section aria-labelledby="episode-description-title" class="flex flex-col gap-3 border-t pt-6">
          <h3 id="episode-description-title" class="text-lg font-semibold">本集介绍</h3>
          <p class="wrap-anywhere whitespace-pre-line text-base/7">{episode.description}</p>
        </section>
      {/if}
    </div>
  </section>

  {#if hasTranscript}
    <aside
      aria-labelledby="episode-transcript-title"
      class="flex min-w-0 flex-col border-t bg-muted/20 lg:min-h-0 lg:border-t-0 lg:border-l"
    >
      <div class="flex h-14 shrink-0 items-center justify-between gap-3 border-b bg-background/80 px-5">
        <div class="flex items-center gap-2">
          <FileText size={16} aria-hidden="true" class="text-muted-foreground" />
          <h3 id="episode-transcript-title" class="text-sm font-semibold">转录文本</h3>
          <span class="text-xs tabular-nums text-muted-foreground">
            约 {transcriptWordCount.toLocaleString("zh-CN")} 字
          </span>
        </div>
        <Button variant="ghost" size="sm" onclick={copyTranscript}>
          {#if copied}
            <Check data-icon="inline-start" aria-hidden="true" />
            已复制
          {:else}
            <Copy data-icon="inline-start" aria-hidden="true" />
            复制
          {/if}
        </Button>
      </div>
      <!-- svelte-ignore a11y_no_noninteractive_tabindex (The transcript pane must be keyboard-scrollable.) -->
      <div
        tabindex="0"
        class="min-h-0 flex-1 overflow-y-auto overscroll-contain outline-none focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring"
      >
        <ol class="mx-auto flex max-w-3xl flex-col gap-4 px-5 py-6 sm:px-8 sm:py-7">
          {#each episode.transcript ?? [] as segment, index (`${index}:${segment.start_secs}`)}
            <li class="flex items-baseline gap-3 sm:gap-4">
              {#if episode.audio_url}
                <button
                  type="button"
                  class="shrink-0 rounded px-1.5 py-0.5 font-mono text-xs tabular-nums text-muted-foreground transition-colors hover:bg-muted hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring"
                  title={`跳转到 ${formatTimestamp(segment.start_secs)}`}
                  onclick={() => seekTo(segment.start_secs)}
                >
                  {formatTimestamp(segment.start_secs)}
                </button>
              {:else}
                <span class="shrink-0 px-1.5 py-0.5 font-mono text-xs tabular-nums text-muted-foreground">
                  {formatTimestamp(segment.start_secs)}
                </span>
              {/if}
              <p class="min-w-0 flex-1 text-[0.9375rem]/7 wrap-anywhere sm:text-base/7">
                {segment.text}
              </p>
            </li>
          {/each}
        </ol>
      </div>
    </aside>
  {/if}
</div>
