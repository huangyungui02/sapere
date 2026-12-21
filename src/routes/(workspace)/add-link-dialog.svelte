<script lang="ts">
  import * as Dialog from "#lib/components/ui/dialog/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Input } from "#lib/components/ui/input/index.js";
  import { Spinner } from "#lib/components/ui/spinner/index.js";

  let {
    open = $bindable(false),
    source,
    busy,
    onSubmit,
  }: {
    open: boolean;
    source: "podcast" | "youtube";
    busy: boolean;
    onSubmit: (url: string) => Promise<boolean>;
  } = $props();

  let inputUrl = $state("");
  let submitting = $state(false);
  const youtube = $derived(source === "youtube");

  async function handleSubmit(event: SubmitEvent) {
    event.preventDefault();
    const url = inputUrl.trim();
    if (!url || busy || submitting) return;
    submitting = true;
    try {
      if (await onSubmit(url)) {
        open = false;
        inputUrl = "";
      }
    } finally {
      submitting = false;
    }
  }
</script>

<Dialog.Root bind:open>
  <Dialog.Content class="sm:max-w-md" showCloseButton={!submitting} escapeKeydownBehavior={submitting ? "ignore" : "close"} interactOutsideBehavior={submitting ? "ignore" : "close"}>
    <Dialog.Header>
      <Dialog.Title>{youtube ? "添加 YouTube 视频" : "添加小宇宙播客"}</Dialog.Title>
      <Dialog.Description>
        {youtube
          ? "粘贴 YouTube 视频链接，导入后即可在 Sapere 里在线播放。"
          : "粘贴公开单集链接，导入后可直接在线播放，需要时再点击转录生成逐字稿。"}
      </Dialog.Description>
    </Dialog.Header>

    <form onsubmit={handleSubmit} class="flex flex-col gap-4">
      <div class="flex flex-col gap-2">
        <label for="media-link" class="text-sm font-medium">{youtube ? "视频链接" : "单集链接"}</label>
        <Input
          id="media-link"
          type="url"
          placeholder={youtube ? "https://www.youtube.com/watch?v=…" : "https://www.xiaoyuzhoufm.com/episode/…"}
          bind:value={inputUrl}
          disabled={busy || submitting}
          required
        />
      </div>

      <Dialog.Footer>
        <Button type="button" variant="outline" disabled={submitting} onclick={() => (open = false)}>取消</Button>
        <Button type="submit" disabled={busy || submitting || !inputUrl.trim()}>
          {#if submitting}<Spinner data-icon="inline-start" /> 正在添加到资料库{:else}添加到资料库{/if}
        </Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>
